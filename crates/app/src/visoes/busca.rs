//! Busca de Campos das Visões: a caixa, a lista de resultados e ir de um a outro.

use super::{Visao, Visoes};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::{Escape, Input, InputEvent, InputState, MoveDown, MoveUp},
        live_region::LiveRegion,
        scroll::Scrollbar,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    busca::{Falha, Resultados, procurar},
    conteudo::Conteudo,
};
use rust_i18n::t;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const LARGURA: f64 = 460.;
const ALTURA_DA_CAIXA: f64 = 44.;
const ALTURA_DO_RESULTADO: f64 = 26.;
/// Resultados à vista na lista, que rola.
const RESULTADOS_A_VISTA: usize = 6;
const RESULTADOS_NA_TABELA: usize = 2;
/// Espaço entre o painel e o alto do Diagrama, sem e com a faixa de aviso.
pub(super) const TOPO: f64 = 8.;
const TOPO_COM_FAIXA: f64 = 40.;
/// Cortes do que a lista mostra, em caracteres. O fim do caminho diz mais que o começo.
const CAMINHO_MOSTRADO: usize = 40;
const VALOR_MOSTRADO: usize = 120;

#[derive(Clone, Copy)]
pub(super) enum Passo {
    Proximo,
    Anterior,
}

/// O que a última procura terminada achou, e em qual versão do Documento.
struct Achados {
    conteudo: Arc<Conteudo>,
    resultados: Result<Arc<Resultados>, Falha>,
}

struct Procura {
    cancelar: Arc<AtomicBool>,
    /// Passo pedido antes de ela terminar.
    depois: Option<Passo>,
    _tarefa: Task<()>,
}

impl Drop for Procura {
    fn drop(&mut self) {
        self.cancelar.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone)]
struct LinhaDaLista {
    caminho: SharedString,
    valor: SharedString,
    oculto: bool,
}

/// Fica na aba depois de fechada, para guardar o termo.
pub(super) struct Busca {
    aberta: bool,
    /// A Visão em que foi aberta.
    visao: Visao,
    caixa: Entity<InputState>,
    achados: Option<Achados>,
    procura: Option<Procura>,
    rolagem: UniformListScrollHandle,
    /// Resultados que já foram mostrados na lista.
    linhas: HashMap<usize, LinhaDaLista>,
    _eventos: Subscription,
}

impl Visoes {
    /// Abre a busca com o último termo selecionado. Informa se há um Diagrama em que buscar.
    pub fn abrir_busca(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let documento = self.documento.read(cx);
        if documento.diagrama_desligado().is_some() || documento.diagrama().is_none() {
            return false;
        }
        let visao = self.em_uso();
        let busca = self.busca.get_or_insert_with(|| {
            let caixa = cx.new(|cx| InputState::new(window, cx));
            let eventos = cx.subscribe_in(&caixa, window, |visao, _, evento, _, cx| match evento {
                InputEvent::Change => visao.procurar(cx),
                InputEvent::PressEnter { shift, .. } => {
                    let passo = if *shift { Passo::Anterior } else { Passo::Proximo };
                    visao.ir_ao_resultado(passo, cx);
                }
                _ => {}
            });
            Busca {
                aberta: false,
                visao,
                caixa,
                achados: None,
                procura: None,
                rolagem: UniformListScrollHandle::new(),
                linhas: HashMap::new(),
                _eventos: eventos,
            }
        });
        let ja_aberta = std::mem::replace(&mut busca.aberta, true);
        busca.visao = visao;
        busca.caixa.update(cx, |caixa, cx| {
            caixa.focus(window, cx);
            caixa.select_all(window, cx);
        });
        if !ja_aberta {
            self.procurar(cx);
        }
        cx.notify();
        true
    }

    /// Fecha a busca, se ela está aberta, e leva o foco à Visão dela. Informa se a fechou.
    pub(super) fn fechar_busca(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(busca) = self.busca.as_mut().filter(|busca| busca.aberta) else { return false };
        busca.aberta = false;
        busca.achados = None;
        busca.procura = None;
        busca.linhas.clear();
        self.focar(window, cx);
        cx.notify();
        true
    }

    fn busca_aberta(&self) -> Option<&Busca> {
        self.busca.as_ref().filter(|busca| busca.aberta)
    }

    /// A Visão que mostra a busca. Se ela foi desligada, vale a primeira ligada.
    pub(super) fn lugar_da_busca(&self) -> Visao {
        let visao = self.busca.as_ref().map_or(Visao::Diagrama, |busca| busca.visao);
        if self.ligada(visao) { visao } else { self.primeira_ligada() }
    }

    pub(super) fn buscando(&self) -> bool {
        self.busca_aberta().is_some()
    }

    pub(super) fn digitando_a_busca(&self, window: &Window, cx: &App) -> bool {
        self.busca_aberta()
            .is_some_and(|busca| busca.caixa.read(cx).focus_handle(cx).is_focused(window))
    }

    /// Procura de novo, em segundo plano. O que já foi achado continua à vista até ela terminar.
    fn procurar(&mut self, cx: &mut Context<Self>) {
        let conteudo = self
            .documento
            .read(cx)
            .diagrama()
            .map(|diagrama| diagrama.projecao().conteudo().clone());
        let Some(busca) = self.busca.as_mut().filter(|busca| busca.aberta) else { return };
        let depois = busca.procura.take().and_then(|procura| procura.depois);
        let termo = busca.caixa.read(cx).value();
        let Some(conteudo) = conteudo.filter(|_| !termo.is_empty()) else {
            busca.achados = None;
            busca.linhas.clear();
            return cx.notify();
        };
        let cancelar = Arc::new(AtomicBool::new(false));
        let resultado = cx.background_spawn({
            let (conteudo, cancelar) = (conteudo.clone(), cancelar.clone());
            async move { procurar(&conteudo, &termo, &cancelar) }
        });
        let tarefa = cx.spawn(async move |visao, cx| {
            let resultados = resultado.await.map(Arc::new);
            // Falha só se a aba já foi fechada.
            let _ = visao.update(cx, |visao, cx| visao.terminar(conteudo, resultados, cx));
        });
        busca.procura = Some(Procura { cancelar, depois, _tarefa: tarefa });
    }

    fn terminar(
        &mut self,
        conteudo: Arc<Conteudo>,
        resultados: Result<Arc<Resultados>, Falha>,
        cx: &mut Context<Self>,
    ) {
        let Some(busca) = &mut self.busca else { return };
        let depois = busca.procura.take().and_then(|procura| procura.depois);
        busca.linhas.clear();
        busca.achados = Some(Achados { conteudo, resultados });
        self.rolar_a_lista(cx);
        if let Some(passo) = depois {
            self.ir_ao_resultado(passo, cx);
        }
        cx.notify();
    }

    /// Refaz a busca se o Diagrama mostra outra versão do Documento.
    pub(super) fn acompanhar_busca(&mut self, cx: &mut Context<Self>) {
        // O idioma dos resumos também pode ter mudado.
        if let Some(busca) = &mut self.busca {
            busca.linhas.clear();
        }
        let desatualizada = self.busca_aberta().is_some_and(|busca| {
            busca.procura.is_some()
                || busca.achados.as_ref().is_some_and(|achados| !self.e_atual(achados, cx))
        });
        if desatualizada {
            self.procurar(cx);
        }
    }

    fn e_atual(&self, achados: &Achados, cx: &App) -> bool {
        self.documento
            .read(cx)
            .diagrama()
            .is_some_and(|diagrama| Arc::ptr_eq(diagrama.projecao().conteudo(), &achados.conteudo))
    }

    /// Resultados na versão mostrada no Diagrama.
    pub(super) fn resultados(&self, cx: &App) -> Option<Arc<Resultados>> {
        let achados = self.busca_aberta()?.achados.as_ref()?;
        self.e_atual(achados, cx).then(|| achados.resultados.clone().ok())?
    }

    /// Posição do resultado selecionado.
    fn resultado_atual(&self, cx: &App) -> Option<usize> {
        let &[alvo] = self.documento.read(cx).selecao() else { return None };
        self.resultados(cx)?.posicao(alvo.item())
    }

    pub(super) fn rolar_a_lista(&self, cx: &App) {
        if let Some(busca) = &self.busca {
            let (posicao, onde) = match self.resultado_atual(cx) {
                Some(atual) => (atual, ScrollStrategy::Nearest),
                None => (0, ScrollStrategy::Top),
            };
            busca.rolagem.scroll_to_item(posicao, onde);
        }
    }

    /// Passa ao resultado seguinte ou anterior à Seleção, com volta.
    pub(super) fn ir_ao_resultado(&mut self, passo: Passo, cx: &mut Context<Self>) {
        if let Some(procura) = self.busca.as_mut().and_then(|busca| busca.procura.as_mut()) {
            procura.depois = Some(passo);
            return;
        }
        let Some(resultados) = self.resultados(cx) else { return };
        let selecionado = self.documento.read(cx).selecao().last().map(|alvo| alvo.item());
        let alvo = match passo {
            Passo::Proximo => resultados.depois(selecionado),
            Passo::Anterior => resultados.antes(selecionado),
        };
        if let Some(alvo) = alvo {
            self.selecionar(alvo, cx);
        }
    }

    fn quantos_a_vista(&self) -> usize {
        // A Tabela costuma ser baixa, e a lista não pode tomar o lugar das linhas.
        let maximo = match self.lugar_da_busca() {
            Visao::Tabela => RESULTADOS_NA_TABELA,
            Visao::Diagrama | Visao::Arvore => RESULTADOS_A_VISTA,
        };
        let achados = self.busca_aberta().and_then(|busca| busca.achados.as_ref());
        let quantos = achados.and_then(|achados| achados.resultados.as_ref().ok());
        quantos.map_or(0, |resultados| resultados.alvos().len().min(maximo))
    }

    /// A faixa de aviso aparece uma vez só, na primeira Visão ligada.
    pub(super) fn com_faixa(&self, visao: Visao, cx: &App) -> bool {
        let documento = self.documento.read(cx);
        visao == self.primeira_ligada()
            && (documento.erro().is_some() || documento.limite_ultrapassado().is_some())
    }

    fn topo_da_busca(&self, visao: Visao, cx: &App) -> f64 {
        if self.com_faixa(visao, cx) { TOPO_COM_FAIXA } else { TOPO }
    }

    /// Quanto o painel cobre do alto da Visão, em pixels da tela.
    pub(super) fn coberto(&self, visao: Visao, cx: &App) -> f64 {
        if !self.buscando() || self.lugar_da_busca() != visao {
            return 0.;
        }
        let lista = self.quantos_a_vista() as f64 * ALTURA_DO_RESULTADO;
        self.topo_da_busca(visao, cx) + ALTURA_DA_CAIXA + lista
    }

    pub(super) fn painel_da_busca(
        &self,
        visao: Visao,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let busca = self.busca_aberta().filter(|_| self.lugar_da_busca() == visao)?;
        let tema = cx.theme();
        let resultados = busca.achados.as_ref().map(|achados| &achados.resultados);
        let quantos = resultados
            .and_then(|resultados| resultados.as_ref().ok())
            .map_or(0, |resultados| resultados.alvos().len());
        let atual = self.resultado_atual(cx);
        let invalido = matches!(resultados, Some(Err(_)));
        let contagem: SharedString = match (resultados, atual) {
            (None, _) => SharedString::default(),
            (Some(Err(_)), _) => t!("busca.caminho_invalido").into(),
            (Some(Ok(_)), Some(atual)) => {
                t!("busca.atual", atual = atual + 1, total = quantos).into()
            }
            (Some(Ok(_)), None) => match quantos {
                0 => t!("busca.nenhum").into(),
                1 => t!("busca.um").into(),
                _ => t!("busca.varios", total = quantos).into(),
            },
        };
        let de_icone = |id, icone, nome: SharedString| {
            Button::new(id)
                .ghost()
                .xsmall()
                .icon(Icon::new(icone))
                .accessibility_label(nome.clone())
                .tooltip(nome)
        };
        let anterior =
            de_icone("resultado-anterior", IconName::ChevronUp, t!("busca.anterior").into())
                .disabled(quantos == 0)
                .on_click(cx.listener(|visao, _, _, cx| {
                    visao.ir_ao_resultado(Passo::Anterior, cx);
                }));
        let proximo =
            de_icone("proximo-resultado", IconName::ChevronDown, t!("busca.proximo").into())
                .disabled(quantos == 0)
                .on_click(cx.listener(|visao, _, _, cx| {
                    visao.ir_ao_resultado(Passo::Proximo, cx);
                }));
        let fechar = de_icone("fechar-busca", IconName::Close, t!("busca.fechar").into()).on_click(
            cx.listener(|visao, _, window, cx| {
                visao.fechar_busca(window, cx);
            }),
        );
        let caixa = div()
            .h(px(ALTURA_DA_CAIXA as f32))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&busca.caixa)
                        .small()
                        .prefix(Icon::new(IconName::Search).small())
                        .aria_label(t!("busca.nome")),
                ),
            )
            .child(
                LiveRegion::new("contagem-da-busca", contagem)
                    .px_1()
                    .text_sm()
                    .whitespace_nowrap()
                    .text_color(if invalido { tema.danger } else { tema.muted_foreground }),
            )
            .child(anterior)
            .child(proximo)
            .child(fechar);
        let altura_da_lista = self.quantos_a_vista() as f64 * ALTURA_DO_RESULTADO;
        let lista = (quantos > 0).then(|| {
            div()
                .relative()
                // Um pixel a mais, da borda.
                .h(px(altura_da_lista as f32 + 1.))
                .border_t_1()
                .border_color(tema.border)
                .child(
                    uniform_list(
                        "resultados",
                        quantos,
                        cx.processor(|visao, visiveis: std::ops::Range<usize>, _, cx| {
                            let atual = visao.resultado_atual(cx);
                            visiveis
                                .filter_map(|posicao| {
                                    visao.linha_do_resultado(posicao, atual == Some(posicao), cx)
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&busca.rolagem)
                    .size_full(),
                )
                .child(Scrollbar::vertical(&busca.rolagem))
        });
        let largura = LARGURA.min(self.area_da_visao(visao).size.width.to_f64() - 2. * TOPO);
        Some(
            div()
                .id("busca")
                .absolute()
                .top(px(self.topo_da_busca(visao, cx) as f32))
                .right_2()
                .w(px(largura as f32))
                .occlude()
                .overflow_hidden()
                .rounded_md()
                .border_1()
                .border_color(tema.border)
                .bg(tema.popover)
                .text_color(tema.popover_foreground)
                .shadow_md()
                .on_action(cx.listener(|visao, _: &Escape, window, cx| {
                    visao.fechar_busca(window, cx);
                }))
                // Antes da caixa, em que estas teclas levam ao começo e ao fim do termo.
                .capture_action(cx.listener(|visao, _: &MoveDown, _, cx| {
                    cx.stop_propagation();
                    visao.ir_ao_resultado(Passo::Proximo, cx);
                }))
                .capture_action(cx.listener(|visao, _: &MoveUp, _, cx| {
                    cx.stop_propagation();
                    visao.ir_ao_resultado(Passo::Anterior, cx);
                }))
                .child(caixa)
                .children(lista),
        )
    }

    fn linha_do_resultado(
        &mut self,
        posicao: usize,
        atual: bool,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let diagrama = self.documento.read(cx).diagrama()?.clone();
        let busca = self.busca.as_mut()?;
        let achados = busca.achados.as_ref()?;
        let alvo = *achados.resultados.as_ref().ok()?.alvos().get(posicao)?;
        let LinhaDaLista { caminho, valor, oculto } = busca
            .linhas
            .entry(posicao)
            .or_insert_with(|| {
                let caminho = achados.conteudo.caminho_legivel(alvo.item());
                let valor = diagrama.em_uma_linha(&achados.conteudo, alvo.item(), VALOR_MOSTRADO);
                LinhaDaLista {
                    caminho: sem_o_comeco(&caminho).into(),
                    valor: valor.into(),
                    oculto: diagrama.projecao().oculto_em(alvo.item()).is_some(),
                }
            })
            .clone();
        let tema = cx.theme();
        let mut nome = t!("busca.resultado", caminho = caminho, valor = valor).to_string();
        if oculto {
            nome = t!("busca.oculto", nome = nome).to_string();
        }
        Some(
            div()
                .id(("resultado", posicao))
                .role(Role::ListBoxOption)
                .aria_label(nome)
                .aria_selected(atual)
                .h(px(ALTURA_DO_RESULTADO as f32))
                .w_full()
                .px_3()
                .flex()
                .items_center()
                .gap_3()
                .text_sm()
                .cursor_pointer()
                .hover(|linha| linha.bg(tema.accent))
                .when(atual, |linha| linha.bg(tema.selection))
                .when(oculto, |linha| {
                    let marca = Icon::new(IconName::EyeOff).small();
                    linha.child(marca.text_color(tema.muted_foreground))
                })
                .child(div().flex_none().child(caminho))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(tema.muted_foreground)
                        .child(valor),
                )
                .on_click(cx.listener(move |visao, _, _, cx| {
                    // A lista pode ter mudado depois de desenhada.
                    let resultados = visao.resultados(cx);
                    if resultados.is_some_and(|atuais| atuais.alvos().get(posicao) == Some(&alvo)) {
                        visao.selecionar(alvo, cx);
                    }
                })),
        )
    }
}

/// Um caminho longo, só com o fim, que é o que distingue um resultado do outro.
fn sem_o_comeco(caminho: &str) -> String {
    let quantas = caminho.chars().count();
    if quantas <= CAMINHO_MOSTRADO {
        return caminho.to_owned();
    }
    let fim = caminho.chars().skip(quantas - CAMINHO_MOSTRADO + 1);
    std::iter::once('…').chain(fim).collect()
}
