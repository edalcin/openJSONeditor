//! Ações sobre a Seleção: a barra junto dela, o menu do botão direito e a troca de tipo.

use super::{
    Alternar, CONTEXTO, EditarChave, EnquadrarTudo, Entrar, Revelar, VisaoDoDiagrama, ZoomPadrao,
    edicao::motivo,
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::Undo,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        notification::Notification,
    },
    *,
};
use openjsoneditor_core::{
    analise::Tipo,
    edicao::{self, Perda},
    layout::{ALTURA_DO_CABECALHO, Retangulo},
    selecao::Alvo,
};
use rust_i18n::t;

const TIPOS: [Tipo; 6] =
    [Tipo::Texto, Tipo::Numero, Tipo::Booleano, Tipo::Nulo, Tipo::Objeto, Tipo::Array];

/// Maior largura da barra só com o tipo e "Mais ações", e a de cada botão além deles, em pixels da
/// tela. Só decidem onde ela cabe.
const LARGURA_DA_BARRA: f64 = 145.;
const LARGURA_DE_BOTAO: f64 = 52.;
const ALTURA_DA_BARRA: f64 = 34.;
const FOLGA_DA_BARRA: f64 = 6.;
/// Quanto de um valor perdido aparece no aviso, em caracteres.
const PERDIDO_MOSTRADO: usize = 40;

/// Identifica o aviso de uma troca de tipo. Só o último fica na tela.
struct AvisoDePerda;

/// O menu aberto e o ponto da janela em que ele aparece.
pub(super) struct Menu {
    visao: Entity<PopupMenu>,
    posicao: Point<Pixels>,
    _fechado: Subscription,
}

/// O que se pode fazer com a Seleção, sem contar o bloqueio por Erro.
#[derive(Default)]
struct Possiveis {
    chave: bool,
    valor: bool,
    /// Tipo atual do item, que pode ser trocado.
    tipo: Option<Tipo>,
    /// Se o Campo está recolhido. Ausente se nada parte dele.
    recolhido: Option<bool>,
    lote: bool,
}

impl VisaoDoDiagrama {
    fn possiveis(&self, cx: &App) -> Possiveis {
        let Some((diagrama, alvo)) = self.alvo(cx) else { return Possiveis::default() };
        let (item, projecao) = (alvo.item(), diagrama.projecao());
        let conteudo = projecao.conteudo();
        let tipo = Some(conteudo.item(item).tipo);
        match alvo {
            Alvo::Mais(_) => Possiveis { lote: true, ..Possiveis::default() },
            Alvo::No(_) => Possiveis { tipo, ..Possiveis::default() },
            Alvo::Campo(_) => Possiveis {
                chave: conteudo.chave_editavel(item).is_some(),
                valor: conteudo.valor_editavel(item).is_some(),
                tipo,
                recolhido: projecao.campo_do_item(item).and_then(|(no, campo)| {
                    diagrama.botao(no, campo)?;
                    Some(projecao.campos()[campo].recolhido)
                }),
                lote: false,
            },
        }
    }

    /// Por que nada pode ser editado agora.
    pub(super) fn bloqueio(&self, cx: &App) -> Option<SharedString> {
        let documento = self.documento.read(cx);
        let linha = documento.linha(documento.erro()?.trecho, cx);
        Some(t!("edicao.corrija", linha = linha).into())
    }

    fn trocar_tipo(&mut self, novo: Tipo, window: &mut Window, cx: &mut Context<Self>) {
        let Some((diagrama, Alvo::No(item) | Alvo::Campo(item))) = self.alvo(cx) else { return };
        if diagrama.projecao().conteudo().item(item).tipo == novo {
            return;
        }
        let mut perdido = None;
        let resultado = self.documento.update(cx, |documento, cx| {
            let calcular = |conteudo: &_| {
                let conversao = edicao::trocar_tipo(conteudo, item, novo)?;
                perdido = conversao.perda.map(|perda| descrever(perda, conteudo.valor(item)));
                Ok(conversao.troca)
            };
            documento.editar(calcular, window, cx)
        });
        match resultado {
            Ok(()) => {
                self.a_revelar = Some(Revelar::Selecao);
                if let Some(perdido) = perdido {
                    self.avisar_perda(perdido, window, cx);
                }
            }
            Err(falha) => window.push_notification(Notification::warning(motivo(falha)), cx),
        }
    }

    /// Diz o que se perdeu na edição que acabou de ser feita, e oferece desfazê-la.
    fn avisar_perda(&self, perdido: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        // A versão do Texto só muda quando o Documento recebe o aviso do editor.
        cx.defer_in(window, move |visao, window, cx| {
            let versao = visao.documento.read(cx).versao();
            let desta = cx.weak_entity();
            let aviso =
                Notification::warning(perdido).id::<AvisoDePerda>().action(move |_, _, cx| {
                    let visao = desta.clone();
                    Button::new("desfazer").small().label(t!("edicao.desfazer")).on_click(
                        cx.listener(move |aviso, _, window, cx| {
                            aviso.dismiss(window, cx);
                            let _ = visao.update(cx, |visao, cx| {
                                // Depois de outra mudança, o desfazer seria o dela.
                                if visao.documento.read(cx).versao() == versao {
                                    visao.no_texto(&Undo, window, cx);
                                }
                            });
                        }),
                    )
                });
            visao.aviso_de_perda = Some(versao);
            window.push_notification(aviso.autohide(true), cx);
        });
    }

    /// Tira o aviso de uma perda que já não é a última mudança.
    pub(super) fn conferir_aviso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let versao = self.documento.read(cx).versao();
        if self.aviso_de_perda.is_some_and(|do_aviso| do_aviso != versao) {
            self.tirar_aviso(window, cx);
        }
    }

    /// Tira o aviso que oferece "Desfazer", que só vale com o Documento na tela.
    pub fn tirar_aviso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.aviso_de_perda.take().is_some() {
            window.remove_notification::<AvisoDePerda>(cx);
        }
    }

    /// Leva a Seleção para a vista, se ela não está inteira nela.
    pub(super) fn revelar_se_preciso(&mut self, cx: &mut Context<Self>) {
        let inteira = self.lugar_da_selecao(cx).is_some_and(|lugar| {
            let (largura, altura) = (self.area.size.width.to_f64(), self.area.size.height.to_f64());
            lugar.x >= 0. && lugar.y >= 0. && lugar.direita() <= largura && lugar.baixo() <= altura
        });
        if !inteira {
            self.revelar(Revelar::Selecao, cx);
        }
    }

    /// Lugar da Seleção no Diagrama. Ausente se ela não é uma só, ou se está fora da vista.
    fn lugar_da_selecao(&self, cx: &App) -> Option<Retangulo> {
        let (diagrama, alvo) = self.alvo(cx)?;
        let (no, campo) = alvo.posicao(diagrama.projecao())?;
        let caixa = diagrama.caixa(no);
        let lugar = match campo {
            Some(campo) => diagrama.linha_do_campo(no, campo),
            None => Retangulo { altura: ALTURA_DO_CABECALHO.min(caixa.altura), ..caixa },
        };
        let vista = self.vista?;
        // Em pixels da tela, a partir do canto do Diagrama.
        let lugar = Retangulo {
            x: (lugar.x - vista.x) * vista.zoom,
            y: (lugar.y - vista.y) * vista.zoom,
            largura: lugar.largura * vista.zoom,
            altura: lugar.altura * vista.zoom,
        };
        let area = Retangulo {
            x: 0.,
            y: 0.,
            largura: self.area.size.width.to_f64(),
            altura: self.area.size.height.to_f64(),
        };
        lugar.encosta(area).then_some(lugar)
    }

    /// Abre o menu junto à Seleção ou, sem ela, no meio do Diagrama.
    pub(super) fn abrir_menu_da_selecao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let posicao = match self.lugar_da_selecao(cx) {
            Some(lugar) => {
                let (largura, altura) = (self.area.size.width, self.area.size.height);
                let x = px(lugar.x as f32).clamp(px(0.), largura);
                let y = px(lugar.baixo() as f32).clamp(px(0.), altura);
                self.area.origin + point(x, y)
            }
            None => self.area.center(),
        };
        self.abrir_menu(posicao, window, cx);
    }

    /// Abre o menu com tudo o que se pode fazer com a Seleção e com a vista.
    pub(super) fn abrir_menu(
        &mut self,
        posicao: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let possiveis = self.possiveis(cx);
        let bloqueio = self.bloqueio(cx);
        let livre = bloqueio.is_none();
        let visao = cx.weak_entity();
        let foco = self.foco.clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            let Possiveis { chave, valor, tipo, recolhido, lote } = possiveis;
            let mut menu = menu.action_context(foco).accessibility_label(t!("diagrama.menu"));
            if let Some(bloqueio) = bloqueio {
                menu = menu.label(bloqueio).separator();
            }
            if let Some(tipo) = tipo {
                let da_chave = livre && chave;
                let do_valor = livre && valor;
                menu = menu
                    .menu_with_disabled(t!("edicao.editar_chave"), Box::new(EditarChave), !da_chave)
                    .menu_with_disabled(t!("edicao.editar_valor"), Box::new(Entrar), !do_valor);
                menu = if livre {
                    menu.submenu(t!("edicao.trocar_tipo"), window, cx, move |menu, _, _| {
                        com_tipos(menu, &visao, tipo)
                    })
                } else {
                    menu.item(PopupMenuItem::new(t!("edicao.trocar_tipo")).disabled(true))
                };
                menu = menu.separator();
            }
            if let Some(recolhido) = recolhido {
                let nome =
                    if recolhido { t!("diagrama.expandir") } else { t!("diagrama.recolher") };
                menu = menu.menu(nome, Box::new(Alternar));
            }
            if lote {
                menu = menu.menu(t!("diagrama.mostrar_mais"), Box::new(Alternar));
            }
            menu.menu(t!("diagrama.enquadrar"), Box::new(EnquadrarTudo))
                .menu(t!("diagrama.zoom_padrao"), Box::new(ZoomPadrao))
        });
        let fechado = cx.subscribe(&menu, |visao, _, _: &DismissEvent, cx| {
            visao.menu = None;
            cx.notify();
        });
        menu.focus_handle(cx).focus(window, cx);
        self.menu = Some(Menu { visao: menu, posicao, _fechado: fechado });
        cx.notify();
    }

    pub(super) fn menu_aberto(&self) -> Option<impl IntoElement + use<>> {
        let menu = self.menu.as_ref()?;
        let na_janela = anchored()
            .position(menu.posicao)
            .snap_to_window_with_margin(px(8.))
            .child(div().occlude().child(menu.visao.clone()));
        Some(deferred(na_janela).with_priority(1))
    }

    /// As ações mais usadas, ao lado da Seleção. O tamanho não depende do zoom.
    pub(super) fn barra(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.edicao.is_some() {
            return None;
        }
        let Possiveis { chave, valor, tipo, .. } = self.possiveis(cx);
        let tipo = tipo?;
        let lugar = self.lugar_da_selecao(cx)?;
        let bloqueio = self.bloqueio(cx);
        let livre = bloqueio.is_none();

        let botao = |id: &'static str, nome: SharedString| {
            Button::new(id).ghost().small().label(nome).disabled(!livre)
        };
        let de_acao = |id, nome: SharedString, dica: SharedString, acao: &dyn Action| {
            let botao = botao(id, nome);
            match &bloqueio {
                Some(bloqueio) => botao.tooltip(bloqueio.clone()),
                None => botao.tooltip_with_action(dica, acao, Some(CONTEXTO)),
            }
        };
        let editar_chave = chave.then(|| {
            let (nome, dica) = (t!("edicao.chave").into(), t!("edicao.editar_chave").into());
            de_acao("editar-chave", nome, dica, &EditarChave)
                .on_click(cx.listener(|visao, _, window, cx| visao.editar_chave(window, cx)))
        });
        let editar_valor = valor.then(|| {
            let (nome, dica) = (t!("edicao.valor").into(), t!("edicao.editar_valor").into());
            de_acao("editar-valor", nome, dica, &Entrar)
                .on_click(cx.listener(|visao, _, window, cx| visao.entrar(window, cx)))
        });
        let dica_do_tipo = bloqueio.clone().unwrap_or_else(|| t!("edicao.trocar_tipo").into());
        let trocar_tipo =
            botao("trocar-tipo", nome_do_tipo(tipo)).dropdown_caret(true).tooltip(dica_do_tipo);
        let trocar_tipo = if livre {
            let visao = cx.weak_entity();
            trocar_tipo
                .dropdown_menu(move |menu, _, _| com_tipos(menu, &visao, tipo))
                .into_any_element()
        } else {
            trocar_tipo.into_any_element()
        };
        let mais = Button::new("mais-acoes")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Ellipsis))
            .accessibility_label(t!("edicao.mais"))
            .tooltip(t!("edicao.mais"))
            .on_click(cx.listener(|visao, evento: &ClickEvent, window, cx| {
                visao.abrir_menu(evento.position(), window, cx);
            }));

        let area = self.area.size;
        let ao_lado = lugar.direita() + FOLGA_DA_BARRA;
        let botoes = f64::from(u8::from(chave) + u8::from(valor));
        let na_borda = (area.width.to_f64() - LARGURA_DA_BARRA - botoes * LARGURA_DE_BOTAO).max(0.);
        let cabe_ao_lado = ao_lado <= na_borda;
        let esquerda = ao_lado.min(na_borda);
        let topo = if cabe_ao_lado {
            lugar.y + (lugar.altura.min(ALTURA_DA_BARRA) - ALTURA_DA_BARRA) / 2.
        } else if lugar.y >= ALTURA_DA_BARRA + FOLGA_DA_BARRA {
            lugar.y - ALTURA_DA_BARRA - FOLGA_DA_BARRA
        } else {
            lugar.baixo() + FOLGA_DA_BARRA
        };
        let topo = topo.min(area.height.to_f64() - ALTURA_DA_BARRA).max(0.);
        let tema = cx.theme();
        Some(
            div()
                .id("barra-da-selecao")
                .role(Role::Toolbar)
                .aria_label(t!("diagrama.acoes"))
                .absolute()
                .top(px(topo as f32))
                .left(px(esquerda as f32))
                // Um clique na barra não é um clique no Diagrama.
                .occlude()
                .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                .flex()
                .items_center()
                .h(px(ALTURA_DA_BARRA as f32))
                .px_1()
                .rounded_md()
                .border_1()
                .border_color(tema.border)
                .bg(tema.popover)
                .text_color(tema.popover_foreground)
                .shadow_md()
                .children(editar_chave)
                .children(editar_valor)
                .child(trocar_tipo)
                .child(mais),
        )
    }
}

/// Um item por tipo, com o atual marcado.
fn com_tipos(menu: PopupMenu, visao: &WeakEntity<VisaoDoDiagrama>, atual: Tipo) -> PopupMenu {
    TIPOS.into_iter().fold(menu, |menu, tipo| {
        let visao = visao.clone();
        menu.item(PopupMenuItem::new(nome_do_tipo(tipo)).checked(tipo == atual).on_click(
            move |_, window, cx| {
                let _ = visao.update(cx, |visao, cx| visao.trocar_tipo(tipo, window, cx));
            },
        ))
    })
}

/// Nome do tipo como rótulo, com inicial maiúscula.
fn nome_do_tipo(tipo: Tipo) -> SharedString {
    let nome = super::selecao::nome_do_tipo(tipo);
    let mut letras = nome.chars();
    let inicial = letras.next().into_iter().flat_map(char::to_uppercase);
    inicial.chain(letras).collect::<String>().into()
}

fn descrever(perda: Perda, escrito: &str) -> SharedString {
    match perda {
        Perda::Valor => {
            let mut valor: String = escrito.chars().take(PERDIDO_MOSTRADO).collect();
            if valor.len() < escrito.len() {
                valor.push('…');
            }
            t!("edicao.perdeu_valor", valor = valor)
        }
        Perda::Chaves(1) => t!("edicao.perdeu_chave"),
        Perda::Chaves(quantas) => t!("edicao.perdeu_chaves", quantas = quantas),
        Perda::Itens(1) => t!("edicao.perdeu_item"),
        Perda::Itens(quantos) => t!("edicao.perdeu_itens", quantos = quantos),
    }
    .into()
}
