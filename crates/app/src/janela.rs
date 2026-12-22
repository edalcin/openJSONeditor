//! Janela principal.

use crate::{barra_de_estado::BarraDeEstado, documento::Documento};
use gpui_kit::{
    component::{
        ActiveTheme as _, Theme,
        input::{Editor, EditorState},
    },
    *,
};
use rust_i18n::t;

/// Conteúdo de um Documento novo.
const DOCUMENTO_NOVO: &str = "{}";

pub struct Janela {
    documento: Entity<Documento>,
    barra_de_estado: Entity<BarraDeEstado>,
    _aparencia: Subscription,
}

impl Janela {
    pub fn nova(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let texto = cx.new(|cx| {
            // A dobra de código estoura o quadro com 5 MB (ADR 0001).
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .folding(false)
                .soft_wrap(false)
                .default_value(DOCUMENTO_NOVO)
        });
        texto.update(cx, |texto, cx| texto.focus(window, cx));
        let aparencia = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
        });
        let documento = cx.new(|cx| Documento::novo(texto, cx));
        let barra_de_estado = cx.new(|cx| BarraDeEstado::nova(documento.clone(), cx));
        Self { documento, barra_de_estado, _aparencia: aparencia }
    }
}

impl Render for Janela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let texto = self.documento.read(cx).texto();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div().flex_1().min_h_0().child(
                    Editor::new(texto).size_full().bordered(false).aria_label(t!("texto.nome")),
                ),
            )
            .child(self.barra_de_estado.clone())
    }
}
