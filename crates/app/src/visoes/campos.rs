//! Lista de chaves do Documento, para escolher quais o Diagrama mostra.

use super::{BOTOES, Visao, Visoes};
use crate::documento::DiagramaTrocado;
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        input::{Escape, Input, InputEvent, InputState, MoveDown, MoveUp},
        live_region::LiveRegion,
        scroll::Scrollbar,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    chaves::{Chave, filtrar, listar},
    conteudo::Conteudo,
    layout::{ALTURA_DO_CABECALHO, Retangulo},
};
use rust_i18n::t;
use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// Espaço do botão no canto do Diagrama.
pub(super) const LARGURA_DO_BOTAO: Pixels = px(130.);
const LARGURA: Pixels = px(270.);
const ALTURA_DA_CHAVE: Pixels = px(28.);
/// Quanto de um nome é mostrado, em caracteres.
const NOME_MOSTRADO: usize = 200;

/// Procura das chaves em segundo plano.
struct Listagem {
    cancelar: Arc<AtomicBool>,
    _tarefa: Task<()>,
}

impl Drop for Listagem {
    fn drop(&mut self) {
        self.cancelar.store(true, Ordering::Relaxed);
    }
}

pub(super) struct PainelDeCampos {
    caixa: Entity<InputState>,
    /// Versão do Documento a que as chaves pertencem. Ausente até a primeira listagem terminar.
    conteudo: Option<Arc<Conteudo>>,
    chaves: Vec<Chave>,
    /// As que têm o trecho buscado, como posições em `chaves`.
    achadas: Vec<usize>,
    /// Linha da lista que `Enter` marca ou desmarca.
    atual: Option<usize>,
    listagem: Option<Listagem>,
    rolagem: UniformListScrollHandle,
    _eventos: Subscription,
}

impl PainelDeCampos {
    fn achada(&self, linha: usize) -> Option<&Chave> {
        self.chaves.get(*self.achadas.get(linha)?)
    }

    fn filtrar(&mut self, cx: &App) {
        let trecho = self.caixa.read(cx).value();
        self.achadas = filtrar(&self.chaves, &trecho);
        self.atual = self.atual.filter(|&atual| atual < self.achadas.len());
    }
}

impl Visoes {
    /// Abre a lista de chaves, com o foco na busca dela.
    pub(super) fn abrir_campos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ja_aberto = self.campos.is_some();
        let painel = self.campos.get_or_insert_with(|| {
            let caixa = cx.new(|cx| InputState::new(window, cx).placeholder(t!("campos.buscar")));
            let eventos = cx.subscribe_in(&caixa, window, |visao, _, evento, _, cx| match evento {
                InputEvent::Change => visao.buscar_chave(cx),
                InputEvent::PressEnter { .. } => visao.alternar_a_atual(cx),
                _ => {}
            });
            PainelDeCampos {
                caixa,
                conteudo: None,
                chaves: Vec::new(),
                achadas: Vec::new(),
                atual: None,
                listagem: None,
                rolagem: UniformListScrollHandle::new(),
                _eventos: eventos,
            }
        });
        painel.caixa.update(cx, |caixa, cx| caixa.focus(window, cx));
        if !ja_aberto {
            self.listar_chaves(cx);
        }
        cx.notify();
    }

    fn fechar_campos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.campos = None;
        self.focar_visao(Visao::Diagrama, window, cx);
        cx.notify();
    }

    /// O foco está na busca da lista.
    pub(super) fn escolhendo_campos(&self, window: &Window, cx: &App) -> bool {
        let painel = self.campos.as_ref();
        painel.is_some_and(|painel| painel.caixa.read(cx).focus_handle(cx).is_focused(window))
    }

    /// Lista as chaves em segundo plano. As de antes continuam à vista até ela terminar.
    fn listar_chaves(&mut self, cx: &mut Context<Self>) {
        let documento = self.documento.read(cx);
        let Some(diagrama) = documento.diagrama() else { return };
        let conteudo = diagrama.projecao().conteudo().clone();
        let ocultas = documento.ocultas().clone();
        let Some(painel) = &mut self.campos else { return };
        let cancelar = Arc::new(AtomicBool::new(false));
        let chaves = cx.background_spawn({
            let (conteudo, cancelar) = (conteudo.clone(), cancelar.clone());
            async move { listar(&conteudo, &ocultas, &cancelar) }
        });
        let tarefa = cx.spawn(async move |visao, cx| {
            let Some(chaves) = chaves.await else { return };
            // Falha só se a aba já foi fechada.
            let _ = visao.update(cx, |visao, cx| {
                let Some(painel) = &mut visao.campos else { return };
                painel.listagem = None;
                painel.conteudo = Some(conteudo);
                painel.chaves = chaves;
                painel.filtrar(cx);
                cx.notify();
            });
        });
        painel.listagem = Some(Listagem { cancelar, _tarefa: tarefa });
    }

    /// Lista de novo se o Diagrama mostra outra versão do Documento.
    pub(super) fn acompanhar_campos(&mut self, cx: &mut Context<Self>) {
        let Some(painel) = &self.campos else { return };
        let atual = self.documento.read(cx).diagrama().is_some_and(|diagrama| {
            let conteudo = diagrama.projecao().conteudo();
            painel.conteudo.as_ref().is_some_and(|listado| Arc::ptr_eq(listado, conteudo))
        });
        if !atual {
            self.listar_chaves(cx);
        }
    }

    fn buscar_chave(&mut self, cx: &mut Context<Self>) {
        let Some(painel) = &mut self.campos else { return };
        painel.filtrar(cx);
        // Com um trecho digitado, `Enter` vale para a primeira que o tem.
        let com_trecho = !painel.caixa.read(cx).value().is_empty();
        painel.atual = (com_trecho && !painel.achadas.is_empty()).then_some(0);
        painel.rolagem.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn mudar_a_atual(&mut self, adiante: bool, cx: &mut Context<Self>) {
        let Some(painel) = &mut self.campos else { return };
        let Some(ultima) = painel.achadas.len().checked_sub(1) else { return };
        let atual = match (painel.atual, adiante) {
            (None, _) => 0,
            (Some(atual), true) => (atual + 1).min(ultima),
            (Some(atual), false) => atual.saturating_sub(1),
        };
        painel.atual = Some(atual);
        painel.rolagem.scroll_to_item(atual, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn alternar_a_atual(&mut self, cx: &mut Context<Self>) {
        let Some(painel) = &self.campos else { return };
        let Some(chave) = painel.atual.and_then(|atual| painel.achada(atual)) else { return };
        let nome = chave.nome.clone();
        let mostrar = self.documento.read(cx).ocultas().contains(&nome);
        self.marcar([nome], mostrar, cx);
    }

    /// Marca ou desmarca todas as chaves da lista, só as achadas se há uma busca.
    fn marcar_as_achadas(&mut self, mostrar: bool, cx: &mut Context<Self>) {
        let Some(painel) = &self.campos else { return };
        let nomes = painel.achadas.iter().map(|&posicao| painel.chaves[posicao].nome.clone());
        let nomes: Vec<String> = nomes.collect();
        self.marcar(nomes, mostrar, cx);
    }

    /// Mostra ou oculta as chaves.
    fn marcar(
        &mut self,
        nomes: impl IntoIterator<Item = String>,
        mostrar: bool,
        cx: &mut Context<Self>,
    ) {
        let documento = self.documento.read(cx);
        let mut ocultas = (**documento.ocultas()).clone();
        for nome in nomes {
            if mostrar {
                ocultas.remove(&nome);
            } else {
                ocultas.insert(nome);
            }
        }
        if let (Some(diagrama), Some(vista)) = (documento.diagrama(), self.vista) {
            let a_vista = diagrama.nos_em(vista.visivel(self.area)).next();
            self.ancora = a_vista.and_then(|no| diagrama.projecao().nos()[no].item);
        }
        self.documento.update(cx, |documento, cx| documento.ocultar(ocultas.into(), cx));
        cx.notify();
    }

    /// Depois de ocultar ou mostrar chaves, deixa no mesmo lugar da tela o Nó que estava nela ou, se
    /// ele sumiu, o mais próximo que o contém.
    pub(super) fn manter_ancora(&mut self, troca: &DiagramaTrocado, cx: &mut Context<Self>) {
        let Some(item) = self.ancora.take() else { return };
        let documento = self.documento.read(cx);
        let (Some(antes), Some(agora)) = (&troca.anterior, documento.diagrama().cloned()) else {
            return;
        };
        let conteudo = agora.projecao().conteudo();
        // O Texto também mudou, e a vista já acompanhou a edição.
        if !Arc::ptr_eq(antes.projecao().conteudo(), conteudo) {
            return;
        }
        let nos = std::iter::successors(Some(item), |&item| conteudo.estrutura().pai(item));
        let caixas = nos.filter_map(|item| {
            let (no, novo) =
                (antes.projecao().no_do_item(item)?, agora.projecao().no_do_item(item)?);
            Some((antes.caixa(no), agora.caixa(novo)))
        });
        let (Some((de, para)), Some(vista)) = ({ caixas }.next(), &mut self.vista) else { return };
        vista.x += para.x - de.x;
        vista.y += para.y - de.y;
        if agora.nos_em(vista.visivel(self.area)).next().is_none() {
            self.mostrar(Retangulo { altura: ALTURA_DO_CABECALHO, ..para }, cx);
        }
    }

    /// Abre e fecha a lista, e diz quantas chaves estão ocultas.
    pub(super) fn botao_dos_campos(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let documento = self.documento.read(cx);
        documento.diagrama()?;
        let quantas = documento.ocultas().len();
        let (nome, dica): (SharedString, SharedString) = if quantas == 0 {
            (t!("campos.nome").into(), t!("campos.escolher").into())
        } else {
            (
                t!("campos.com_ocultas", quantas = quantas).into(),
                t!("campos.escolher_com_ocultas", quantas = quantas).into(),
            )
        };
        let aberto = self.campos.is_some();
        let icone = if quantas == 0 { IconName::Eye } else { IconName::EyeOff };
        let botao = Button::new("campos")
            .small()
            .icon(Icon::new(icone))
            .label(nome)
            .accessibility_label(dica.clone())
            .tooltip(dica)
            .selected(aberto)
            .on_click(cx.listener(move |visao, _, window, cx| {
                if aberto {
                    visao.fechar_campos(window, cx);
                } else {
                    visao.abrir_campos(window, cx);
                }
            }));
        Some(
            div()
                .key_context(BOTOES)
                .absolute()
                .bottom_2()
                .right_2()
                .occlude()
                // O fundo do botão é translúcido, e o Diagrama apareceria por trás do nome.
                .rounded_md()
                .bg(cx.theme().background)
                // Um clique no botão não é um clique no Diagrama.
                .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                .child(botao),
        )
    }

    pub(super) fn painel_dos_campos(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let painel = self.campos.as_ref()?;
        let tema = cx.theme();
        let ocultas = self.documento.read(cx).ocultas();
        let quantas = painel.achadas.len();
        let achadas = || painel.achadas.iter().map(|&posicao| &painel.chaves[posicao].nome);
        let ha_oculta = achadas().any(|nome| ocultas.contains(nome));
        let ha_mostrada = achadas().any(|nome| !ocultas.contains(nome));

        let nome_de_fechar: SharedString = t!("campos.fechar").into();
        let fechar = Button::new("fechar-campos")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::Close))
            .accessibility_label(nome_de_fechar.clone())
            .tooltip(nome_de_fechar)
            .on_click(cx.listener(|visao, _, window, cx| visao.fechar_campos(window, cx)));
        let titulo = div()
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("campos.nome").to_string()),
            )
            .child(fechar);
        let todas =
            |id: &'static str, nome: SharedString, mostrar: bool, ha: bool| {
                Button::new(id).small().label(nome).disabled(!ha).on_click(
                    cx.listener(move |visao, _, _, cx| visao.marcar_as_achadas(mostrar, cx)),
                )
            };
        let botoes = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(todas("marcar-tudo", t!("campos.marcar_tudo").into(), true, ha_oculta))
            .child(todas("desmarcar-tudo", t!("campos.desmarcar_tudo").into(), false, ha_mostrada));
        let contagem = t!("campos.contagem", total = painel.chaves.len(), ocultas = ocultas.len());
        let contagem = LiveRegion::new("contagem-dos-campos", contagem)
            .text_xs()
            .text_color(tema.muted_foreground);

        let vazia =
            if painel.chaves.is_empty() { t!("campos.sem_chaves") } else { t!("campos.nenhuma") };
        let lista = if quantas > 0 {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list(
                        "chaves",
                        quantas,
                        cx.processor(|visao, visiveis: Range<usize>, _, cx| {
                            let linhas =
                                visiveis.filter_map(|linha| visao.linha_da_chave(linha, cx));
                            linhas.collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&painel.rolagem)
                    .size_full(),
                )
                .child(Scrollbar::vertical(&painel.rolagem))
        } else {
            div()
                .flex_1()
                .p_3()
                .text_sm()
                .text_color(tema.muted_foreground)
                .when(painel.listagem.is_none(), |lista| lista.child(vazia.to_string()))
        };
        Some(
            div()
                .id("painel-dos-campos")
                .role(Role::Group)
                .aria_label(t!("campos.nome"))
                .flex_none()
                .w(LARGURA)
                .max_w(relative(0.6))
                .h_full()
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(tema.border)
                .bg(tema.background)
                .on_action(cx.listener(|visao, _: &Escape, window, cx| {
                    visao.fechar_campos(window, cx);
                }))
                .on_key_down(cx.listener(|visao, tecla: &KeyDownEvent, window, cx| {
                    // Fora da busca, em que a tecla já é a ação acima.
                    if tecla.keystroke.key == "escape" {
                        cx.stop_propagation();
                        visao.fechar_campos(window, cx);
                    }
                }))
                // Antes da busca, em que estas teclas levam ao começo e ao fim do trecho.
                .capture_action(cx.listener(|visao, _: &MoveDown, _, cx| {
                    cx.stop_propagation();
                    visao.mudar_a_atual(true, cx);
                }))
                .capture_action(cx.listener(|visao, _: &MoveUp, _, cx| {
                    cx.stop_propagation();
                    visao.mudar_a_atual(false, cx);
                }))
                .child(
                    div()
                        .flex_none()
                        .p_2()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .border_b_1()
                        .border_color(tema.border)
                        .child(titulo)
                        .child(
                            Input::new(&painel.caixa)
                                .small()
                                .prefix(Icon::new(IconName::Search).small())
                                .aria_label(t!("campos.buscar")),
                        )
                        .child(botoes)
                        .child(contagem),
                )
                .child(lista),
        )
    }

    fn linha_da_chave(&self, linha: usize, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let painel = self.campos.as_ref()?;
        let chave = painel.achada(linha)?;
        let mostrada = !self.documento.read(cx).ocultas().contains(&chave.nome);
        let nome = nome_mostrado(&chave.nome);
        let tema = cx.theme();
        let atual = painel.atual == Some(linha);
        let marca = Checkbox::new(("chave", linha))
            .checked(mostrada)
            .accessibility_label(t!("campos.chave", nome = nome, quantos = chave.quantos))
            .child(div().min_w_0().truncate().child(nome))
            .w_full()
            .on_change(cx.listener({
                let nome = chave.nome.clone();
                move |visao, &mostrar: &bool, _, cx| {
                    if let Some(painel) = &mut visao.campos {
                        painel.atual = Some(linha);
                    }
                    visao.marcar([nome.clone()], mostrar, cx);
                }
            }));
        Some(
            div()
                .id(("linha-da-chave", linha))
                .h(ALTURA_DA_CHAVE)
                .w_full()
                .pl_3()
                .pr_4()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .hover(|linha| linha.bg(tema.accent))
                .when(atual, |linha| linha.bg(tema.selection))
                .child(div().flex_1().min_w_0().overflow_hidden().child(marca))
                .child(
                    div()
                        .flex_none()
                        .text_color(tema.muted_foreground)
                        .child(chave.quantos.to_string()),
                ),
        )
    }
}

/// O nome em uma linha só. O vazio aparece com as aspas.
fn nome_mostrado(nome: &str) -> SharedString {
    if nome.is_empty() {
        return "\"\"".into();
    }
    let em_linha = |letra: char| if letra.is_control() { ' ' } else { letra };
    nome.chars().take(NOME_MOSTRADO).map(em_linha).collect::<String>().into()
}
