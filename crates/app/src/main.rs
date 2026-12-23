#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod barra_de_estado;
mod diagrama;
mod documento;
mod janela;
mod tema;

use gpui_kit::{component::Theme, *};
use janela::Janela;
use openjsoneditor_core::idioma::Idioma;
use std::path::PathBuf;

rust_i18n::i18n!("locales", fallback = "en");

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        // Vale também para os textos do próprio GPUI Kit.
        rust_i18n::set_locale(Idioma::do_windows().tag());
        tema::instalar(cx);
        diagrama::instalar_teclas(cx);
        janela::instalar_teclas(cx);
        Theme::sync_system_appearance(None, cx);

        let opcoes = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("openJSONeditor".into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::centered(None, size(px(1200.), px(800.)), cx)),
            ..Default::default()
        };
        let arquivo = std::env::args_os().nth(1).map(PathBuf::from);
        // Um caminho relativo vale para a pasta de onde o aplicativo foi chamado.
        let arquivo = arquivo.map(|arquivo| std::path::absolute(&arquivo).unwrap_or(arquivo));
        gpui_kit::open_window(opcoes, cx, |window, cx| {
            cx.new(|cx| Janela::nova(arquivo, window, cx))
        })
        .detach_and_log_err(cx);
    });
}
