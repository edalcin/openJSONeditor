#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod barra_de_estado;
mod diagrama;
mod documento;
mod janela;
mod perfil;
mod tema;

use gpui_kit::{component::Theme, *};
use janela::Janela;
use openjsoneditor_core::{
    idioma::Idioma,
    instancia::{self, Instancia},
    perfil::Ocorrencia,
};
use std::path::PathBuf;

rust_i18n::i18n!("locales", fallback = "en");

/// Põe no log onde o programa entrou em pânico, sem a mensagem.
fn registrar_panicos() {
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panico| {
        if let Some(local) = panico.location() {
            perfil::registrar(Ocorrencia::Inesperada(local.into()));
        }
        anterior(panico);
    }));
}

fn main() {
    registrar_panicos();
    // Um caminho relativo vale para a pasta de onde o aplicativo foi chamado.
    let arquivos: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(|arquivo| std::path::absolute(&arquivo).unwrap_or(arquivo.into()))
        .collect();
    let pedidos = match instancia::entrar(&perfil::pasta_local(), &arquivos) {
        Instancia::Entregue => return,
        Instancia::Isolada => None,
        Instancia::Primeira(mut receptor) => {
            let (envio, pedidos) = async_channel::unbounded();
            // Passa a vida esperando, o que ocuparia uma thread do executor. Acaba com o processo.
            std::thread::spawn(move || {
                while let Ok(caminhos) = receptor.receber() {
                    if envio.send_blocking(caminhos).is_err() {
                        return;
                    }
                }
            });
            Some(pedidos)
        }
    };
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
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
        gpui_kit::open_window(opcoes, cx, |window, cx| {
            cx.new(|cx| Janela::nova(arquivos, pedidos, window, cx))
        })
        .detach_and_log_err(cx);
    });
}
