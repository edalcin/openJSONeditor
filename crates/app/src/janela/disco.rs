//! Mudanças feitas nos arquivos por outros programas.

use super::{Janela, nome_de, pergunta::motivo_de_nao_abrir};
use crate::documento::{Conferido, Documento, NoDisco};
use async_channel::Sender;
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _, WindowExt as _, button::Button,
        live_region::LiveRegion, notification::Notification,
    },
    *,
};
use openjsoneditor_core::arquivo::{Vigia, vigiar};
use rust_i18n::t;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

/// Tempo entre o aviso do Windows e a conferência, para o outro programa terminar de gravar.
const ESPERA_DA_GRAVACAO: Duration = Duration::from_millis(300);

/// Pastas dos arquivos abertos, vigiadas pelo Windows.
pub(super) struct Vigias {
    por_pasta: HashMap<PathBuf, Vigia>,
    avisar: Sender<()>,
}

impl Vigias {
    pub(super) fn novas(window: &Window, cx: &Context<Janela>) -> Self {
        // Um aviso basta: ele confere todas as abas.
        let (avisar, avisos) = async_channel::bounded(1);
        cx.spawn_in(window, async move |janela, cx| {
            while avisos.recv().await.is_ok() {
                cx.background_executor().timer(ESPERA_DA_GRAVACAO).await;
                let _ = avisos.try_recv();
                let conferidos =
                    janela.update_in(cx, |janela, window, cx| janela.conferir_arquivos(window, cx));
                if conferidos.is_err() {
                    return;
                }
            }
        })
        .detach();
        Self { por_pasta: HashMap::new(), avisar }
    }

    fn acompanhar(&mut self, pastas: &[&Path]) {
        self.por_pasta.retain(|pasta, _| pastas.contains(&&**pasta));
        for &pasta in pastas {
            if !self.por_pasta.contains_key(pasta) {
                let avisar = self.avisar.clone();
                // Sem a vigia, resta a conferência ao voltar para a janela.
                if let Ok(vigia) = vigiar(pasta, move || {
                    // Cheio: já há um aviso esperando.
                    let _ = avisar.try_send(());
                }) {
                    self.por_pasta.insert(pasta.to_owned(), vigia);
                }
            }
        }
    }
}

impl Janela {
    /// Vigia as pastas dos arquivos que estão abertos agora e as dos schemas deles.
    pub(super) fn atualizar_vigias(&mut self, cx: &App) {
        let dos_documentos =
            self.abas.iter().filter_map(|aba| aba.documento.read(cx).caminho()?.parent());
        let dos_esquemas = self.abas.iter().flat_map(|aba| aba.validacao.read(cx).pastas());
        let pastas: Vec<&Path> = dos_documentos.chain(dos_esquemas).collect();
        self.vigias.acompanhar(&pastas);
    }

    pub(super) fn conferir_arquivos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let documentos: Vec<_> = self.abas.iter().map(|aba| aba.documento.clone()).collect();
        for documento in documentos {
            self.conferir(documento, window, cx);
        }
        for aba in &self.abas {
            aba.validacao.update(cx, |validacao, cx| validacao.conferir_disco(cx));
        }
    }

    pub(super) fn conferir(
        &mut self,
        documento: Entity<Documento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let conferencia = documento.update(cx, |documento, cx| documento.conferir(window, cx));
        let Some(conferencia) = conferencia else { return };
        cx.spawn_in(window, async move |janela, cx| {
            let conferido = conferencia.await;
            let _ = janela.update_in(cx, |janela, window, cx| match conferido {
                Conferido::Nada => {}
                Conferido::DeNovo => janela.conferir(documento, window, cx),
                Conferido::Recarregado => {
                    let aviso = t!("arquivo.recarregado", nome = documento.read(cx).nome());
                    window.push_notification(Notification::info(aviso), cx);
                }
            });
        })
        .detach();
    }

    fn recarregar(
        &mut self,
        documento: &Entity<Documento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recarga = documento.update(cx, |documento, cx| documento.recarregar(window, cx));
        let caminho = documento.read(cx).caminho().map(nome_de).unwrap_or_default();
        cx.spawn_in(window, async move |janela, cx| {
            let Err(falha) = recarga.await else { return };
            let _ = janela.update_in(cx, |janela, window, cx| {
                let titulo = t!("arquivo.nao_abriu", nome = caminho);
                janela.informar(titulo.into(), motivo_de_nao_abrir(falha), window, cx);
            });
        })
        .detach();
    }

    /// Pergunta o que fazer quando outro programa mudou o arquivo da aba ativa.
    pub(super) fn faixa_do_disco(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let documento = self.documento();
        let atual = documento.read(cx);
        if atual.no_disco() != (NoDisco::Mudou { dispensado: false }) {
            return None;
        }
        let mensagem = t!("arquivo.mudou", nome = atual.nome());
        let tema = cx.theme();
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(tema.border)
                .child(Icon::new(IconName::TriangleAlert).small().text_color(tema.warning))
                .child(LiveRegion::new("mudou-no-disco", mensagem))
                .child(Button::new("recarregar").small().label(t!("arquivo.recarregar")).on_click(
                    cx.listener({
                        let documento = documento.clone();
                        move |janela, _, window, cx| janela.recarregar(&documento, window, cx)
                    }),
                ))
                .child(Button::new("manter").small().label(t!("arquivo.manter")).on_click({
                    let documento = documento.clone();
                    move |_, _, cx| documento.update(cx, |documento, cx| documento.manter(cx))
                })),
        )
    }
}
