//! Preferências em uso, e como elas chegam ao tema e ao idioma.

use crate::perfil;
use gpui_kit::{
    component::{ActiveTheme as _, Theme, ThemeMode},
    *,
};
use openjsoneditor_core::{
    barra_de_titulo,
    idioma::Idioma,
    perfil::{Leitura, Preferencias, Tema},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

struct EmUso(Preferencias);

impl Global for EmUso {}

pub fn em_uso(cx: &App) -> &Preferencias {
    &cx.global::<EmUso>().0
}

pub fn trocar(preferencias: Preferencias, cx: &mut App) {
    cx.set_global(EmUso(preferencias));
}

/// Avisa a cada troca de preferências.
pub fn observar<T: 'static>(
    cx: &mut Context<T>,
    avisar: impl FnMut(&mut T, &mut Context<T>) + 'static,
) -> Subscription {
    cx.observe_global::<EmUso>(avisar)
}

/// Lê as preferências e as aplica, antes de haver uma janela.
pub fn iniciar(cx: &mut App) -> Leitura {
    let (preferencias, leitura) = perfil::abrir_preferencias();
    trocar(preferencias, cx);
    aplicar_idioma(cx);
    aplicar_tema(None, cx);
    leitura
}

/// Informa se o idioma da interface mudou. Vale também para os textos do próprio GPUI Kit.
pub fn aplicar_idioma(cx: &App) -> bool {
    let tag = em_uso(cx).idioma.unwrap_or_else(Idioma::do_windows).tag();
    let mudou = *rust_i18n::locale() != *tag;
    if mudou {
        rust_i18n::set_locale(tag);
    }
    mudou
}

/// Aplica o tema escolhido, ou o do Windows, e o tamanho da letra do Texto.
pub fn aplicar_tema(window: Option<&mut Window>, cx: &mut App) {
    let &Preferencias { tema, tamanho_da_letra, .. } = em_uso(cx);
    let janela = window.as_deref().and_then(identificador);
    match tema {
        None => Theme::sync_system_appearance(window, cx),
        Some(Tema::Claro) => Theme::change(ThemeMode::Light, window, cx),
        Some(Tema::Escuro) => Theme::change(ThemeMode::Dark, window, cx),
    }
    // Trocar de tema volta aos tamanhos dele.
    Theme::update(cx, |tema| tema.mono_font_size = px(f32::from(tamanho_da_letra)));
    if let Some(janela) = janela {
        // Depois do gpui, que põe a barra no tema do Windows logo após avisar que ele mudou.
        cx.spawn(async move |cx| {
            cx.update(|cx| barra_de_titulo::escurecer(janela, cx.theme().mode.is_dark()));
        })
        .detach();
    }
}

/// `HWND` da janela.
pub fn identificador(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(janela) => Some(janela.hwnd.get()),
        _ => None,
    }
}
