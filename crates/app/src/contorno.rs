//! O contorno da área da janela em que o foco está.

use gpui_kit::{
    component::{ActiveTheme as _, FocusTrapElement as _},
    *,
};

/// Prende `Tab` no conteúdo e o contorna quando o foco está nele, sem mudar o tamanho.
pub fn com_contorno(
    id: ElementId,
    conteudo: Div,
    foco: &FocusHandle,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let contorno = foco
        .contains_focused(window, cx)
        .then(|| div().absolute().inset_0().border_1().border_color(cx.theme().ring));
    conteudo.relative().children(contorno).tab_group().focus_trap(id, foco)
}
