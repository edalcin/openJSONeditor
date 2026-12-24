//! O diálogo Sobre e as licenças de terceiros.

use super::{Janela, atualizacao::VERSAO};
use gpui_kit::{
    component::{
        ActiveTheme as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        dialog::DialogFooter,
        input::{Editor, EditorState},
        live_region::LiveRegion,
    },
    *,
};
use openjsoneditor_core::{idioma::Idioma, sistema::versao_do_windows};
use rust_i18n::t;
use std::rc::Rc;

const REPOSITORIO: &str = env!("CARGO_PKG_REPOSITORY");
/// Dia em UTC, como `2026-12-21`.
const DATA_DA_COMPILACAO: &str = env!("DATA_DA_COMPILACAO");
const LICENCA: &str = env!("CARGO_PKG_LICENSE");
/// Gerado pelo `cargo-about` na CI.
const LICENCAS_DE_TERCEIROS: &str = include_str!(concat!(env!("OUT_DIR"), "/licencas.txt"));

const LARGURA: Pixels = px(480.);
const LARGURA_DAS_LICENCAS: Pixels = px(760.);
const ALTURA_DAS_LICENCAS: Pixels = px(460.);

fn idioma() -> Idioma {
    Idioma::da_tag(&rust_i18n::locale())
}

/// Texto para colar em um relato de problema.
fn informacoes() -> String {
    format!(
        "openJSONeditor {VERSAO}\n{DATA_DA_COMPILACAO}\n{}\n{}",
        versao_do_windows(),
        idioma().tag()
    )
}

impl Janela {
    pub(super) fn mostrar_sobre(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let janela = cx.weak_entity();
        let sobre = cx.new(|_| Sobre { copiado: false });
        window.open_dialog(cx, move |dialogo, _, _| {
            let janela = janela.clone();
            dialogo
                .title("openJSONeditor")
                .w(LARGURA)
                .close_button(false)
                .child(sobre.clone())
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("procurar-pelo-sobre")
                                .label(t!("sobre.procurar").to_string())
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = janela.update(cx, |janela, cx| {
                                        janela.configurar_sistema(window, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("fechar-sobre")
                                .label(t!("dialogo.fechar").to_string())
                                .primary()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        ),
                )
        });
    }
}

struct Sobre {
    copiado: bool,
}

impl Sobre {
    fn mostrar_licencas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .folding(false)
                .soft_wrap(true)
                .default_value(LICENCAS_DE_TERCEIROS)
        });
        // São 300 KB de texto corrido, sem o que colorir.
        texto.update(cx, |texto, cx| texto.set_highlighter_factory(Rc::new(|_| None), cx));
        window.open_dialog(cx, move |dialogo, _, _| {
            dialogo
                .title(t!("sobre.licencas").to_string())
                .w(LARGURA_DAS_LICENCAS)
                .close_button(false)
                .child(div().h(ALTURA_DAS_LICENCAS).child(
                    Editor::new(&texto).size_full().readonly(true).aria_label(t!("sobre.licencas")),
                ))
                .footer(
                    DialogFooter::new().child(
                        Button::new("fechar-licencas")
                            .label(t!("dialogo.fechar").to_string())
                            .primary()
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        });
    }
}

impl Render for Sobre {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let linha = |id: &'static str, texto: SharedString| {
            div().id(id).role(Role::Label).aria_value(texto.clone()).child(texto)
        };
        let data = idioma()
            .data_por_extenso(DATA_DA_COMPILACAO)
            .unwrap_or_else(|| DATA_DA_COMPILACAO.into());
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .py_2()
            .text_sm()
            .child(linha("versao", t!("sobre.versao", versao = VERSAO).into()))
            .child(linha("autor", t!("sobre.autor").into()))
            .child(
                linha("data", t!("sobre.data", data = data).into())
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                Button::new("repositorio")
                    .link()
                    .small()
                    .px_0()
                    .label(REPOSITORIO)
                    .on_click(|_, _, cx| cx.open_url(REPOSITORIO)),
            )
            .child(linha("licenca", t!("sobre.licenca", licenca = LICENCA).into()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .pt_2()
                    .child(
                        Button::new("licencas")
                            .small()
                            .label(t!("sobre.licencas").to_string())
                            .on_click(cx.listener(|sobre, _, window, cx| {
                                sobre.mostrar_licencas(window, cx);
                            })),
                    )
                    .child(
                        Button::new("copiar-informacoes")
                            .small()
                            .label(t!("sobre.copiar").to_string())
                            .on_click(cx.listener(|sobre, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(informacoes()));
                                sobre.copiado = true;
                                cx.notify();
                            })),
                    )
                    .children(
                        self.copiado.then(|| LiveRegion::new("copiado", t!("sobre.copiado"))),
                    ),
            )
    }
}
