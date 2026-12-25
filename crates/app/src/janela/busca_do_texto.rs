//! Busca e substituição no Texto. A procura e o destaque são do editor; a barra é daqui porque a do
//! GPUI Kit tem controles sem nome para o leitor de tela.

use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::{EditorState, Escape, Input, InputEvent, InputState},
        live_region::LiveRegion,
    },
    prelude::FluentBuilder as _,
    *,
};
use rust_i18n::t;

/// Largura do que vem depois das caixas, igual nas duas linhas para elas ficarem alinhadas.
const LARGURA_DOS_BOTOES: Pixels = px(270.);

/// Fica na aba depois de fechada, para guardar o termo.
pub(super) struct BuscaDoTexto {
    texto: Entity<EditorState>,
    aberta: bool,
    substituindo: bool,
    caixa: Entity<InputState>,
    substituto: Entity<InputState>,
    _assinaturas: [Subscription; 3],
}

impl BuscaDoTexto {
    pub(super) fn nova(
        texto: Entity<EditorState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let caixa = cx.new(|cx| InputState::new(window, cx));
        let substituto = cx.new(|cx| InputState::new(window, cx));
        let assinaturas = [
            // A contagem muda com o Texto.
            cx.observe(&texto, |busca, _, cx| {
                if busca.aberta {
                    cx.notify();
                }
            }),
            cx.subscribe(&caixa, |busca, _, evento, cx| {
                if matches!(evento, InputEvent::Change) {
                    busca.procurar(cx);
                }
                busca.ao_teclar(evento, cx);
            }),
            cx.subscribe(&substituto, |busca, _, evento, cx| busca.ao_teclar(evento, cx)),
        ];
        Self {
            texto,
            aberta: false,
            substituindo: false,
            caixa,
            substituto,
            _assinaturas: assinaturas,
        }
    }

    /// Abre com o trecho selecionado no Texto ou, sem ele, com o último termo.
    pub(super) fn abrir(
        &mut self,
        substituindo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let texto = self.texto.read(cx);
        let no_texto = texto.focus_handle(cx).is_focused(window);
        let trecho = texto.selected_text().to_string();
        self.aberta = true;
        self.substituindo = substituindo;
        self.caixa.update(cx, |caixa, cx| {
            if no_texto && !trecho.is_empty() {
                caixa.set_value(trecho, window, cx);
            }
            caixa.focus(window, cx);
            caixa.select_all(window, cx);
        });
        self.procurar(cx);
    }

    fn fechar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.aberta = false;
        self.texto.update(cx, |texto, cx| {
            texto.close_search(cx);
            texto.focus(window, cx);
        });
        cx.notify();
    }

    fn ao_teclar(&mut self, evento: &InputEvent, cx: &mut Context<Self>) {
        if let InputEvent::PressEnter { shift, .. } = evento {
            self.passar(!shift, cx);
        }
    }

    fn procurar(&mut self, cx: &mut Context<Self>) {
        let termo = self.caixa.read(cx).value();
        self.texto.update(cx, |texto, cx| {
            let ignorar_maiusculas = texto.search_session().case_insensitive;
            texto.set_search_query(termo, ignorar_maiusculas, cx);
        });
        cx.notify();
    }

    fn passar(&mut self, adiante: bool, cx: &mut Context<Self>) {
        self.texto.update(cx, |texto, cx| {
            if adiante {
                texto.next_search_match(cx)
            } else {
                texto.previous_search_match(cx)
            };
            cx.notify();
        });
    }

    fn alternar_maiusculas(&mut self, cx: &mut Context<Self>) {
        let termo = self.caixa.read(cx).value();
        self.texto.update(cx, |texto, cx| {
            let ignorar_maiusculas = !texto.search_session().case_insensitive;
            texto.set_search_query(termo, ignorar_maiusculas, cx);
        });
    }

    fn alternar_palavra(&mut self, cx: &mut Context<Self>) {
        self.texto.update(cx, |texto, cx| {
            let inteira = !texto.search_session().is_whole_word();
            texto.set_search_whole_word(inteira, cx);
        });
    }

    fn substituir(&mut self, tudo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let substituto = self.substituto.read(cx).value();
        self.texto.update(cx, |texto, cx| {
            if tudo {
                texto.replace_all_search_matches(&substituto, window, cx);
            } else {
                texto.replace_current_search_match(&substituto, window, cx);
            }
        });
    }
}

impl Render for BuscaDoTexto {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.aberta {
            return Empty.into_any_element();
        }
        let tema = cx.theme();
        let sessao = self.texto.read(cx).search_session();
        let quantos = sessao.matcher.len();
        let contagem: SharedString = if sessao.query.is_empty() {
            SharedString::default()
        } else if quantos == 0 {
            t!("busca.nenhum").into()
        } else {
            let atual = sessao.matcher.current_match_index() + 1;
            t!("busca.atual", atual = atual, total = quantos).into()
        };
        let de_icone = |id, icone, nome: SharedString| {
            Button::new(id)
                .ghost()
                .xsmall()
                .icon(Icon::new(icone))
                .accessibility_label(nome.clone())
                .tooltip(nome)
        };
        let opcao =
            |id, icone, nome, ligada| de_icone(id, icone, nome).selected(ligada).toggled(ligada);
        let maiusculas = opcao(
            "maiusculas",
            IconName::CaseSensitive,
            t!("texto.maiusculas").into(),
            !sessao.case_insensitive,
        )
        .on_click(cx.listener(|busca, _, _, cx| busca.alternar_maiusculas(cx)));
        let palavra = opcao(
            "palavra-inteira",
            IconName::WholeWord,
            t!("texto.palavra_inteira").into(),
            sessao.is_whole_word(),
        )
        .on_click(cx.listener(|busca, _, _, cx| busca.alternar_palavra(cx)));
        let mostrar_substituir = opcao(
            "mostrar-substituir",
            IconName::Replace,
            t!("texto.mostrar_substituir").into(),
            self.substituindo,
        )
        .on_click(cx.listener(|busca, _, _, cx| {
            busca.substituindo = !busca.substituindo;
            cx.notify();
        }));
        let anterior =
            de_icone("resultado-anterior", IconName::ChevronUp, t!("busca.anterior").into())
                .disabled(quantos == 0)
                .on_click(cx.listener(|busca, _, _, cx| busca.passar(false, cx)));
        let proximo =
            de_icone("proximo-resultado", IconName::ChevronDown, t!("busca.proximo").into())
                .disabled(quantos == 0)
                .on_click(cx.listener(|busca, _, _, cx| busca.passar(true, cx)));
        let fechar = de_icone("fechar-busca", IconName::Close, t!("busca.fechar").into())
            .on_click(cx.listener(|busca, _, window, cx| busca.fechar(window, cx)));
        let linha = || div().flex().items_center().gap_2();
        let botoes = || div().w(LARGURA_DOS_BOTOES).flex_none().flex().items_center().gap_1();
        let caixa = |estado, nome: SharedString| {
            div().flex_1().min_w_0().child(Input::new(estado).small().aria_label(nome))
        };
        div()
            .id("busca-do-texto")
            .flex_none()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .border_b_1()
            .border_color(tema.border)
            .bg(tema.popover)
            .text_color(tema.popover_foreground)
            .on_action(cx.listener(|busca, _: &Escape, window, cx| busca.fechar(window, cx)))
            .child(
                linha().child(caixa(&self.caixa, t!("texto.buscar").into())).child(
                    botoes()
                        .child(maiusculas)
                        .child(palavra)
                        .child(mostrar_substituir)
                        .child(
                            LiveRegion::new("contagem-da-busca-do-texto", contagem)
                                .flex_1()
                                .text_sm()
                                .whitespace_nowrap()
                                .text_color(tema.muted_foreground),
                        )
                        .child(anterior)
                        .child(proximo)
                        .child(fechar),
                ),
            )
            .when(self.substituindo, |barra| {
                let botao = |id, nome: SharedString, tudo| {
                    Button::new(id).small().label(nome).disabled(quantos == 0).on_click(
                        cx.listener(move |busca, _, window, cx| busca.substituir(tudo, window, cx)),
                    )
                };
                barra.child(
                    linha()
                        .child(caixa(&self.substituto, t!("texto.substituir_por").into()))
                        .child(
                            botoes()
                                .child(botao("substituir", t!("texto.substituir").into(), false))
                                .child(botao(
                                    "substituir-tudo",
                                    t!("texto.substituir_tudo").into(),
                                    true,
                                )),
                        ),
                )
            })
            .into_any_element()
    }
}
