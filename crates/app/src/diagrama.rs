//! Visão do Diagrama: vista, zoom e interação. O desenho está em `desenho`.

mod acoes;
mod busca;
mod campos;
mod desenho;
mod edicao;
mod selecao;

use crate::{
    contorno::com_contorno,
    documento::{DiagramaTrocado, Documento},
    preferencias::em_uso,
    tema::CoresDoDiagrama,
};
use acoes::{Menu, OQue, Sentido};
use busca::Busca;
use campos::PainelDeCampos;
use desenho::{Desenho, ZOOM_DO_TEXTO};
use edicao::Edicao;
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::{Redo, Undo},
        live_region::LiveRegion,
        menu::ShowContextMenu,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    layout::{Diagrama, Retangulo},
    projecao::{Limite, Linha},
    selecao::Direcao,
};
use rust_i18n::t;
use std::sync::Arc;

actions!(
    diagrama,
    [
        AumentarZoom,
        DiminuirZoom,
        ZoomPadrao,
        EnquadrarTudo,
        MoverParaCima,
        MoverParaBaixo,
        MoverParaEsquerda,
        MoverParaDireita,
        Alternar,
        Entrar,
        EditarChave,
        Inserir,
        SubirCampo,
        DescerCampo,
        Copiar,
        Apagar,
        Subir
    ]
);

const CONTEXTO: &str = "Diagrama";
/// Contexto dos botões que aparecem sobre o Diagrama.
const BOTOES: &str = "BotoesDoDiagrama";
/// Menu aberto sobre o Diagrama, de contexto ou da barra.
const MENU: &str = "Diagrama > PopupMenu";

const ZOOM_MINIMO: f64 = 0.02;
const ZOOM_MAXIMO: f64 = 4.;
/// Limites do zoom escolhido ao abrir.
const ZOOM_AO_ABRIR: (f64, f64) = (0.75, 1.);
/// Quanto cada linha da roda do mouse ou cada toque de tecla muda o zoom.
const PASSO_DA_RODA: f64 = 0.06;
const PASSO_DA_TECLA: f64 = 1.25;
/// Pixels da tela por linha da roda do mouse e por toque de seta.
const LINHA_DA_RODA: Pixels = px(20.);
const PASSO_DA_SETA: f64 = 60.;
/// Espaço em volta do Diagrama ao enquadrar, em pixels da tela.
const BORDA: f64 = 30.;
/// Até quantos pixels o mouse pode andar em um clique.
const TOLERANCIA_DO_CLIQUE: f64 = 4.;

/// Teclas do Diagrama, válidas quando ele tem o foco.
pub fn instalar_teclas(cx: &mut App) {
    let contexto = Some(CONTEXTO);
    cx.bind_keys([
        KeyBinding::new("ctrl-+", AumentarZoom, contexto),
        KeyBinding::new("ctrl-shift-+", AumentarZoom, contexto),
        KeyBinding::new("ctrl-=", AumentarZoom, contexto),
        KeyBinding::new("ctrl--", DiminuirZoom, contexto),
        KeyBinding::new("ctrl-0", ZoomPadrao, contexto),
        KeyBinding::new("ctrl-9", EnquadrarTudo, contexto),
        KeyBinding::new("up", MoverParaCima, contexto),
        KeyBinding::new("down", MoverParaBaixo, contexto),
        KeyBinding::new("left", MoverParaEsquerda, contexto),
        KeyBinding::new("right", MoverParaDireita, contexto),
        KeyBinding::new("space", Alternar, contexto),
        KeyBinding::new("enter", Entrar, contexto),
        KeyBinding::new("f2", EditarChave, contexto),
        KeyBinding::new("insert", Inserir, contexto),
        KeyBinding::new("alt-up", SubirCampo, contexto),
        KeyBinding::new("alt-down", DescerCampo, contexto),
        KeyBinding::new("ctrl-c", Copiar, contexto),
        // O menu mostra a última tecla de cada ação.
        KeyBinding::new("backspace", Apagar, contexto),
        KeyBinding::new("delete", Apagar, contexto),
        KeyBinding::new("escape", Subir, contexto),
        KeyBinding::new("ctrl-z", Undo, contexto),
        KeyBinding::new("ctrl-y", Redo, contexto),
        // Em um botão com foco, estas teclas são dele.
        KeyBinding::new("enter", NoAction, Some(BOTOES)),
        KeyBinding::new("space", NoAction, Some(BOTOES)),
    ]);
    // Com um menu aberto, as teclas que ele não usa não podem agir no Diagrama, por trás dele.
    let caladas = [
        "ctrl-+",
        "ctrl-shift-+",
        "ctrl-=",
        "ctrl--",
        "ctrl-0",
        "ctrl-9",
        "space",
        "f2",
        "insert",
        "alt-up",
        "alt-down",
        "ctrl-c",
        "backspace",
        "delete",
        "ctrl-z",
        "ctrl-y",
        "ctrl-shift-z",
    ];
    cx.bind_keys(caladas.map(|tecla| KeyBinding::new(tecla, NoAction, Some(MENU))));
}

/// O menu do GPUI Kit repassa `←` e `→` quando o item não tem submenu.
fn com_menu_aberto(window: &Window) -> bool {
    window.context_stack().iter().any(|contexto| contexto.contains("PopupMenu"))
}

/// Parte do Diagrama que aparece na tela.
#[derive(Clone, Copy)]
struct Vista {
    /// Ponto do Diagrama no canto superior esquerdo.
    x: f64,
    y: f64,
    zoom: f64,
}

impl Vista {
    /// Enquadra a partir do Nó raiz, com o zoom entre os limites.
    fn enquadrada(diagrama: &Diagrama, area: Bounds<Pixels>, (minimo, maximo): (f64, f64)) -> Self {
        let cabe = |tela: Pixels, total: f64| (tela.to_f64() - 2. * BORDA) / total;
        let zoom = cabe(area.size.width, diagrama.largura())
            .min(cabe(area.size.height, diagrama.altura()))
            .clamp(minimo, maximo);
        Self { x: -BORDA / zoom, y: -BORDA / zoom, zoom }
    }

    fn ponto(self, na_tela: Point<Pixels>, area: Bounds<Pixels>) -> (f64, f64) {
        let relativo = na_tela - area.origin;
        (self.x + relativo.x.to_f64() / self.zoom, self.y + relativo.y.to_f64() / self.zoom)
    }

    /// Multiplica o zoom e mantém parado o ponto dado da tela.
    fn com_zoom(self, fator: f64, fixo: Point<Pixels>, area: Bounds<Pixels>) -> Self {
        let (x, y) = self.ponto(fixo, area);
        let zoom = (self.zoom * fator).clamp(ZOOM_MINIMO, ZOOM_MAXIMO);
        let escala = self.zoom / zoom;
        Self { x: x - (x - self.x) * escala, y: y - (y - self.y) * escala, zoom }
    }

    /// Move a vista, em pixels da tela.
    fn mover(&mut self, x: f64, y: f64) {
        self.x += x / self.zoom;
        self.y += y / self.zoom;
    }

    fn visivel(self, area: Bounds<Pixels>) -> Retangulo {
        Retangulo {
            x: self.x,
            y: self.y,
            largura: area.size.width.to_f64() / self.zoom,
            altura: area.size.height.to_f64() / self.zoom,
        }
    }
}

struct Arraste {
    inicio: Point<Pixels>,
    ultimo: Point<Pixels>,
    /// Passou da tolerância: não é mais um clique.
    moveu: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Revelar {
    Selecao,
    Cursor,
}

/// O que um clique faz em um ponto do Diagrama, além de selecionar.
enum Acao {
    /// Abrir o próximo Lote do objeto ou array.
    Lote(usize),
    /// Recolher ou expandir o Campo do item.
    Recolher(usize),
    /// Abrir a lista de chaves.
    Campos,
}

pub struct VisaoDoDiagrama {
    documento: Entity<Documento>,
    /// Ausente até o primeiro Diagrama aparecer.
    vista: Option<Vista>,
    /// A vista veio da última sessão, e o primeiro Diagrama não pode movê-la.
    vista_restaurada: bool,
    /// Onde o Diagrama foi desenhado na janela.
    area: Bounds<Pixels>,
    arraste: Option<Arraste>,
    foco: FocusHandle,
    /// Do painel inteiro, que além do Diagrama tem a busca.
    foco_do_painel: FocusHandle,
    busca: Option<Busca>,
    /// Lista de chaves aberta.
    campos: Option<PainelDeCampos>,
    /// Item do Nó que fica parado na tela ao ocultar chaves.
    ancora: Option<usize>,
    /// Chave ou valor em edição no próprio Diagrama.
    edicao: Option<Edicao>,
    menu: Option<Menu>,
    /// Sentido de um mover pedido antes de o Diagrama acompanhar o anterior.
    a_mover: Option<Sentido>,
    /// Versão do Texto deixada pela edição cujo aviso oferece "Desfazer".
    aviso_de_perda: Option<u64>,
    /// Item do Nó com o cursor do Texto. A vista só o segue quando ele muda.
    no_do_cursor: Option<usize>,
    /// Campo com o cursor do Texto.
    marca: Option<usize>,
    /// O que levar para a vista no próximo Diagrama.
    a_revelar: Option<Revelar>,
    _assinaturas: [Subscription; 3],
}

impl VisaoDoDiagrama {
    /// `vista` é a que outra sessão deixou, no formato de [`Self::vista`].
    pub fn nova(
        documento: Entity<Documento>,
        vista: Option<[f64; 3]>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mudancas = cx.observe(&documento, |_, _, cx| cx.notify());
        let trocas =
            cx.subscribe_in(&documento, window, |visao, _, troca: &DiagramaTrocado, window, cx| {
                visao.acompanhar_edicao(troca, cx);
                visao.acompanhar_busca(cx);
                visao.acompanhar_campos(cx);
                visao.conferir_aviso(window, cx);
                // O Nó que está sendo editado continua no mesmo lugar da tela.
                if let Some(vista) = &mut visao.vista {
                    vista.x += troca.deslocamento.0;
                    vista.y += troca.deslocamento.1;
                }
                visao.manter_ancora(troca, cx);
                visao.acompanhar_cursor(troca, window, cx);
                if let Some(sentido) = visao.a_mover.take() {
                    visao.mover_campo(sentido, window, cx);
                }
                cx.notify();
            });
        let texto = documento.read(cx).texto().clone();
        let cursor = cx.observe_in(&texto, window, |visao, texto, window, cx| {
            // Só o que o usuário faz no Texto. Selecionar no Diagrama também move o cursor.
            if texto.focus_handle(cx).is_focused(window) {
                visao.seguir_cursor(em_uso(cx).seguir_cursor, cx);
            }
        });
        Self {
            documento,
            vista: vista.map(|[x, y, zoom]| Vista {
                x,
                y,
                zoom: zoom.clamp(ZOOM_MINIMO, ZOOM_MAXIMO),
            }),
            vista_restaurada: vista.is_some(),
            area: Bounds::default(),
            arraste: None,
            foco: cx.focus_handle().tab_stop(true),
            foco_do_painel: cx.focus_handle(),
            busca: None,
            campos: None,
            ancora: None,
            edicao: None,
            menu: None,
            a_mover: None,
            aviso_de_perda: None,
            no_do_cursor: None,
            marca: None,
            a_revelar: None,
            _assinaturas: [mudancas, trocas, cursor],
        }
    }

    /// Contém o foco do Diagrama e o de tudo o que aparece sobre ele.
    pub fn foco_do_painel(&self) -> &FocusHandle {
        &self.foco_do_painel
    }

    /// O do próprio Diagrama. Fora da tela quando ele está desligado.
    pub fn foco(&self) -> &FocusHandle {
        &self.foco
    }

    /// Canto superior esquerdo e zoom. Ausente se o Diagrama ainda não apareceu.
    pub fn vista(&self) -> Option<[f64; 3]> {
        self.vista.map(|vista| [vista.x, vista.y, vista.zoom])
    }

    /// Guarda a área do desenho e, na primeira vez, enquadra o Diagrama.
    fn preparar(&mut self, area: Bounds<Pixels>, diagrama: &Diagrama) -> Vista {
        self.area = area;
        *self.vista.get_or_insert_with(|| Vista::enquadrada(diagrama, area, ZOOM_AO_ABRIR))
    }

    fn acao_em(&self, diagrama: &Diagrama, na_tela: Point<Pixels>) -> Option<Acao> {
        let vista = self.vista?;
        let (x, y) = vista.ponto(na_tela, self.area);
        let (no, campo) = diagrama.em(x, y)?;
        let campo = campo?;
        match diagrama.projecao().campos()[campo].linha {
            Linha::Mais { .. } => diagrama.projecao().nos()[no].item.map(Acao::Lote),
            Linha::Valor { item, .. } => {
                // O botão some junto com o texto.
                let botao = diagrama.botao(no, campo).filter(|_| vista.zoom >= ZOOM_DO_TEXTO)?;
                botao.contem(x, y).then_some(Acao::Recolher(item))
            }
            Linha::Ocultos { .. } => Some(Acao::Campos),
            Linha::DocumentoVazio => None,
        }
    }

    /// Faz no Texto uma ação do desfazer. Durante uma edição, ela é do valor em edição.
    fn no_texto(&mut self, acao: &dyn Action, window: &mut Window, cx: &mut App) {
        if self.edicao.is_none() {
            let foco = self.documento.read(cx).texto().focus_handle(cx);
            foco.dispatch_action(acao, window, cx);
            self.a_revelar = Some(Revelar::Cursor);
        }
    }

    fn mudar_zoom(&mut self, fator: f64, fixo: Point<Pixels>, cx: &mut Context<Self>) {
        self.vista = self.vista.map(|vista| vista.com_zoom(fator, fixo, self.area));
        cx.notify();
    }

    fn mover(&mut self, x: f64, y: f64, cx: &mut Context<Self>) {
        if let Some(vista) = &mut self.vista {
            vista.mover(x, y);
            cx.notify();
        }
    }

    fn enquadrar_tudo(&mut self, cx: &mut Context<Self>) {
        if let Some(diagrama) = self.documento.read(cx).diagrama() {
            self.vista = Some(Vista::enquadrada(diagrama, self.area, (ZOOM_MINIMO, 1.)));
            cx.notify();
        }
    }

    fn rolar(&mut self, evento: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = evento.delta.pixel_delta(LINHA_DA_RODA);
        if evento.modifiers.control {
            let linhas = delta.y.to_f64() / LINHA_DA_RODA.to_f64();
            self.mudar_zoom((linhas * PASSO_DA_RODA).exp(), evento.position, cx);
        } else {
            self.mover(-delta.x.to_f64(), -delta.y.to_f64(), cx);
        }
    }

    fn arrastar(&mut self, evento: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(arraste) = &mut self.arraste else { return };
        if !matches!(evento.pressed_button, Some(MouseButton::Left | MouseButton::Middle)) {
            self.arraste = None;
            return;
        }
        let total = evento.position - arraste.inicio;
        arraste.moveu |= total.x.to_f64().hypot(total.y.to_f64()) > TOLERANCIA_DO_CLIQUE;
        if arraste.moveu {
            let delta = evento.position - arraste.ultimo;
            arraste.ultimo = evento.position;
            self.mover(-delta.x.to_f64(), -delta.y.to_f64(), cx);
        }
    }

    fn soltar(&mut self, evento: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(arraste) = self.arraste.take() else { return };
        cx.notify();
        if arraste.moveu || evento.button != MouseButton::Left {
            return;
        }
        let Some(diagrama) = self.documento.read(cx).diagrama().cloned() else { return };
        if let Some(acao) = self.acao_em(&diagrama, evento.position) {
            let documento = self.documento.clone();
            return match acao {
                Acao::Lote(item) => {
                    documento.update(cx, |documento, cx| documento.abrir_lote(&diagrama, item, cx))
                }
                Acao::Recolher(item) => {
                    documento.update(cx, |documento, cx| documento.recolher(&diagrama, item, cx));
                }
                Acao::Campos => self.abrir_campos(window, cx),
            };
        }
        self.selecionar_em(&diagrama, evento.position, evento.modifiers.shift, cx);
        if evento.click_count == 2 {
            self.editar_em(&diagrama, evento.position, window, cx);
        }
    }

    /// Seleciona o que está sob o botão direito e abre o menu.
    fn clicar_com_o_direito(
        &mut self,
        evento: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.foco, cx);
        self.arraste = None;
        let posicao = evento.position;
        if let Some(diagrama) = self.documento.read(cx).diagrama().cloned() {
            // Sobre uma Seleção múltipla, o menu é o dela.
            if !self.selecionado_em(&diagrama, posicao, cx) {
                self.selecionar_em(&diagrama, posicao, false, cx);
            }
        }
        // O clique ainda leva o foco ao Diagrama, e o menu precisa ficar com ele.
        cx.defer_in(window, move |visao, window, cx| visao.abrir_menu(posicao, window, cx));
    }

    fn tela(&self, diagrama: Arc<Diagrama>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let desatualizado = self.documento.read(cx).erro().is_some();
        let cores = CoresDoDiagrama::do_tema(cx);
        let visao = cx.entity();
        let destaques = self.destaques(&diagrama, cx);
        let arrastando = self.arraste.as_ref().is_some_and(|arraste| arraste.moveu);
        let para_preparar = (visao.clone(), diagrama.clone());
        canvas(
            move |area, window, cx| {
                let (visao, diagrama) = para_preparar;
                let vista = visao.update(cx, |visao, _| visao.preparar(area, &diagrama));
                (vista, window.insert_hitbox(area, HitboxBehavior::Normal))
            },
            move |area, (vista, hitbox), window, cx| {
                Desenho { diagrama: &diagrama, vista, area, cores, destaques: &destaques }
                    .pintar(window, cx);
                if desatualizado {
                    window.paint_quad(fill(area, cores.fundo.opacity(0.55)));
                }

                let sobre_acao =
                    visao.read(cx).acao_em(&diagrama, window.mouse_position()).is_some();
                if arrastando {
                    window.set_cursor_style(CursorStyle::ClosedHand, &hitbox);
                } else if sobre_acao {
                    window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                }
                // Na janela toda, porque o arraste pode sair do Diagrama.
                window.on_mouse_event({
                    let visao = visao.clone();
                    move |evento: &MouseMoveEvent, fase, window, cx| {
                        if !fase.bubble() {
                            return;
                        }
                        visao.update(cx, |visao, cx| {
                            visao.arrastar(evento, cx);
                            // Só para trocar o cursor do mouse.
                            let agora = hitbox.is_hovered(window)
                                && visao.acao_em(&diagrama, evento.position).is_some();
                            if agora != sobre_acao {
                                cx.notify();
                            }
                        });
                    }
                });
                window.on_mouse_event(move |evento: &MouseUpEvent, fase, window, cx| {
                    if fase.bubble() {
                        visao.update(cx, |visao, cx| visao.soltar(evento, window, cx));
                    }
                });
            },
        )
        .size_full()
    }

    fn faixa(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let tema = cx.theme();
        let faixa = div()
            .key_context(BOTOES)
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .bg(tema.background)
            .border_b_1()
            .border_color(tema.border);
        let documento = self.documento.read(cx);
        let Some(erro) = documento.erro() else {
            let limite = documento.limite_ultrapassado()?;
            let aviso = t!("diagrama.pode_ficar_lento", motivo = motivo_do_limite(limite));
            return Some(faixa.p_1().text_sm().child(LiveRegion::new("lento", aviso)));
        };
        let linha = documento.linha(erro.trecho, cx);
        let documento = self.documento.clone();
        Some(
            faixa.child(
                Button::new("desatualizado")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::CircleX).text_color(tema.danger))
                    .label(t!("diagrama.desatualizado", linha = linha))
                    .tooltip(t!("estado.ir_ate_erro"))
                    .on_click(move |_, window, cx| {
                        documento.update(cx, |documento, cx| {
                            documento.ir_ate(erro.trecho, window, cx);
                        });
                    }),
            ),
        )
    }

    /// Explica por que o Diagrama está desligado e, se for possível, oferece gerá-lo.
    fn desligado(&self, limite: Limite) -> impl IntoElement + use<> {
        let documento = self.documento.clone();
        let motivo = t!("diagrama.desligado", motivo = motivo_do_limite(limite));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_4()
            .text_center()
            .child(LiveRegion::new("desligado", motivo))
            .when(limite != Limite::Profundidade, |aviso| {
                aviso.child(Button::new("gerar").label(t!("diagrama.gerar_mesmo_assim")).on_click(
                    move |_, _, cx| {
                        documento.update(cx, |documento, cx| documento.gerar_mesmo_assim(cx));
                    },
                ))
            })
    }
}

fn motivo_do_limite(limite: Limite) -> SharedString {
    match limite {
        Limite::Profundidade => t!("limite.profundidade"),
        Limite::Tamanho => t!("limite.tamanho"),
        Limite::Nos => t!("limite.nos"),
    }
    .into()
}

impl Render for VisaoDoDiagrama {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(limite) = self.documento.read(cx).diagrama_desligado() {
            let desligado = div().size_full().child(self.desligado(limite));
            return com_contorno(
                "painel-do-diagrama".into(),
                desligado,
                &self.foco_do_painel,
                window,
                cx,
            )
            .into_any_element();
        }
        let projetado = self.documento.read(cx).diagrama().cloned();
        let comecar_arraste =
            cx.listener(|visao: &mut Self, evento: &MouseDownEvent, window, cx| {
                window.focus(&visao.foco, cx);
                visao.arraste = Some(Arraste {
                    inicio: evento.position,
                    ultimo: evento.position,
                    moveu: false,
                });
            });
        let comecar_arraste = std::rc::Rc::new(comecar_arraste);
        let com_o_do_meio = comecar_arraste.clone();
        let diagrama = div()
            .id("diagrama")
            .role(Role::Canvas)
            .aria_label(t!("diagrama.nome"))
            // Na caixa de edição, as teclas são dela.
            .when(self.edicao.is_none(), |tela| tela.key_context(CONTEXTO))
            .track_focus(&self.foco)
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)
            .on_scroll(cx.listener(|visao, evento, _, cx| visao.rolar(evento, cx)))
            .on_mouse_down(MouseButton::Left, move |evento, window, cx| {
                comecar_arraste(evento, window, cx);
            })
            .on_mouse_down(MouseButton::Middle, move |evento, window, cx| {
                com_o_do_meio(evento, window, cx);
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|visao, evento, window, cx| {
                    visao.clicar_com_o_direito(evento, window, cx);
                }),
            )
            .on_action(cx.listener(|visao, _: &ShowContextMenu, window, cx| {
                visao.abrir_menu_da_selecao(window, cx);
            }))
            // O histórico é um só, o do Texto.
            .on_action(cx.listener(|visao, acao: &Undo, window, cx| {
                visao.no_texto(acao, window, cx);
            }))
            .on_action(cx.listener(|visao, acao: &Redo, window, cx| {
                visao.no_texto(acao, window, cx);
            }))
            .on_action(cx.listener(|visao, _: &AumentarZoom, _, cx| {
                visao.mudar_zoom(PASSO_DA_TECLA, visao.area.center(), cx);
            }))
            .on_action(cx.listener(|visao, _: &DiminuirZoom, _, cx| {
                visao.mudar_zoom(1. / PASSO_DA_TECLA, visao.area.center(), cx);
            }))
            .on_action(cx.listener(|visao, _: &ZoomPadrao, _, cx| {
                let atual = visao.vista.map_or(1., |vista| vista.zoom);
                visao.mudar_zoom(1. / atual, visao.area.center(), cx);
            }))
            .on_action(cx.listener(|visao, _: &EnquadrarTudo, _, cx| visao.enquadrar_tudo(cx)))
            .on_action(cx.listener(|visao, _: &MoverParaCima, window, cx| {
                visao.seta(Direcao::Acima, window, cx);
            }))
            .on_action(cx.listener(|visao, _: &MoverParaBaixo, window, cx| {
                visao.seta(Direcao::Abaixo, window, cx);
            }))
            .on_action(cx.listener(|visao, _: &MoverParaEsquerda, window, cx| {
                if !com_menu_aberto(window) {
                    visao.seta(Direcao::Fora, window, cx);
                }
            }))
            .on_action(cx.listener(|visao, _: &MoverParaDireita, window, cx| {
                if !com_menu_aberto(window) {
                    visao.seta(Direcao::Dentro, window, cx);
                }
            }))
            .on_action(cx.listener(|visao, _: &Alternar, window, cx| visao.alternar(window, cx)))
            .on_action(cx.listener(|visao, _: &Entrar, window, cx| visao.entrar(window, cx)))
            .on_action(cx.listener(|visao, _: &EditarChave, window, cx| {
                visao.editar_chave(window, cx);
            }))
            .on_action(cx.listener(|visao, _: &Inserir, window, cx| {
                visao.inserir_pela_tecla(window, cx);
            }))
            .on_action(cx.listener(|visao, _: &SubirCampo, window, cx| {
                visao.mover_campo(Sentido::Cima, window, cx);
            }))
            .on_action(cx.listener(|visao, _: &DescerCampo, window, cx| {
                visao.mover_campo(Sentido::Baixo, window, cx);
            }))
            .on_action(cx.listener(|visao, _: &Copiar, _, cx| visao.copiar(OQue::Json, cx)))
            .on_action(cx.listener(|visao, _: &Apagar, window, cx| visao.apagar(window, cx)))
            .on_action(cx.listener(|visao, _: &Subir, window, cx| visao.subir(window, cx)))
            .children(projetado.map(|diagrama| self.tela(diagrama, cx)))
            .children(self.para_o_leitor(cx))
            .children(self.valor_inteiro(cx))
            .child(self.dicas(window, cx))
            .children(self.botao_dos_campos(cx))
            .children(self.barra(cx))
            .children(self.para_comecar(cx))
            .children(self.linha_provisoria(cx))
            .children(self.campo_em_edicao(cx))
            .children(self.faixa(cx))
            .children(self.menu_aberto());
        // Fora do Diagrama, para as teclas dele não valerem enquanto se digita.
        let com_a_busca = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(diagrama)
            .children(self.painel_da_busca(cx));
        let painel =
            div().size_full().flex().child(com_a_busca).children(self.painel_dos_campos(cx));
        com_contorno("painel-do-diagrama".into(), painel, &self.foco_do_painel, window, cx)
            .into_any_element()
    }
}
