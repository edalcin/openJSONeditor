//! Janela principal.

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
    texto: Entity<EditorState>,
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
        Self { texto, _aparencia: aparencia }
    }
}

impl Render for Janela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(cx.theme().background).text_color(cx.theme().foreground).child(
            Editor::new(&self.texto).size_full().bordered(false).aria_label(t!("texto.nome")),
        )
    }
}
