//! Atualização pelo aplicativo: procurar, baixar e trocar a versão instalada, sempre a pedido.

use super::{Janela, pergunta::motivo_do_acesso};
use crate::perfil::registrar_falha;
use async_channel::{Receiver, Sender};
use gpui_kit::{component::WindowExt as _, *};
use openjsoneditor_core::atualizacao::{
    ErroDeDownload, FalhaAoAtualizar, Fonte, Versao, baixar_instalador, instalar_ao_sair, procurar,
};
use rust_i18n::t;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// Versão deste executável. Fora de uma tag, traz `-dev` e o commit.
pub(super) const VERSAO: &str = env!("VERSAO_DO_APLICATIVO");

const SEM_RELEASE: u32 = 404;

#[derive(Default)]
pub(super) enum Atualizacao {
    #[default]
    Parada,
    Procurando,
    EmDia,
    Nova(Versao),
    Baixando {
        versao: Versao,
        porcento: u8,
        cancelar: Arc<AtomicBool>,
    },
    /// O instalador já foi conferido.
    Pronta {
        versao: Versao,
        msi: PathBuf,
    },
    Falhou(SharedString),
}

impl Atualizacao {
    pub(super) fn ocupada(&self) -> bool {
        matches!(self, Self::Procurando | Self::Baixando { .. })
    }
}

enum Passo {
    Porcento(u8),
    Fim(Result<PathBuf, FalhaAoAtualizar>),
}

/// Só um build de desenvolvimento aceita outra origem, para os testes.
fn fonte() -> Fonte {
    if cfg!(debug_assertions)
        && let Ok(base) = std::env::var("OPENJSONEDITOR_RELEASES")
    {
        return Fonte { consulta: format!("{base}/latest"), instaladores: format!("{base}/") };
    }
    Fonte::github()
}

/// Roda `tarefa` em uma thread própria: a rede pode demorar, e ocuparia uma do executor.
fn em_thread<T: Send + 'static>(tarefa: impl FnOnce(Sender<T>) + Send + 'static) -> Receiver<T> {
    let (envio, recepcao) = async_channel::unbounded();
    std::thread::spawn(move || tarefa(envio));
    recepcao
}

fn causa(falha: FalhaAoAtualizar) -> SharedString {
    match falha {
        FalhaAoAtualizar::Download(erro) => match erro {
            ErroDeDownload::Resposta(codigo) => t!("atualizacao.recusada", codigo = codigo),
            ErroDeDownload::Incompleto => t!("atualizacao.interrompida"),
            ErroDeDownload::GrandeDemais => t!("atualizacao.nao_confere"),
            ErroDeDownload::Disco(erro) => {
                return t!("atualizacao.disco", motivo = motivo_do_acesso(erro.into())).into();
            }
            ErroDeDownload::Rede(codigo) => t!("atualizacao.sem_rede", codigo = codigo),
            ErroDeDownload::Cancelado
            | ErroDeDownload::UrlInvalida
            | ErroDeDownload::UrlInsegura => t!("atualizacao.inesperada"),
        },
        FalhaAoAtualizar::RespostaInesperada => t!("atualizacao.inesperada"),
        FalhaAoAtualizar::SemInstalador => t!("atualizacao.sem_instalador"),
        FalhaAoAtualizar::SemDigest => t!("atualizacao.sem_digest"),
        FalhaAoAtualizar::NaoConfere => t!("atualizacao.nao_confere"),
    }
    .into()
}

impl Janela {
    fn mudar_atualizacao(&mut self, atualizacao: Atualizacao, cx: &mut Context<Self>) {
        self.atualizacao = atualizacao;
        cx.notify();
    }

    pub(super) fn procurar_atualizacoes(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.atualizacao.ocupada() {
            return;
        }
        self.mudar_atualizacao(Atualizacao::Procurando, cx);
        let consulta = em_thread(|envio| {
            let _ = envio.send_blocking(procurar(&fonte(), VERSAO, &AtomicBool::new(false)));
        });
        cx.spawn(async move |janela, cx| {
            let Ok(resultado) = consulta.recv().await else { return };
            let atualizacao = match resultado {
                Ok(Some(versao)) => Atualizacao::Nova(versao),
                Ok(None) => Atualizacao::EmDia,
                Err(FalhaAoAtualizar::Download(ErroDeDownload::Resposta(SEM_RELEASE))) => {
                    Atualizacao::Falhou(t!("atualizacao.nenhuma_publicada").into())
                }
                Err(falha) => Atualizacao::Falhou(causa(falha)),
            };
            let _ = janela.update(cx, |janela, cx| janela.mudar_atualizacao(atualizacao, cx));
        })
        .detach();
    }

    pub(super) fn baixar_atualizacao(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Atualizacao::Nova(versao) = &self.atualizacao else { return };
        let versao = versao.clone();
        let cancelar = Arc::new(AtomicBool::new(false));
        let passos = em_thread({
            let (versao, cancelar) = (versao.clone(), cancelar.clone());
            move |envio| {
                let pasta = std::env::temp_dir().join("openJSONeditor");
                let mut ultimo = 0;
                let resultado = baixar_instalador(&versao, &pasta, &cancelar, |progresso| {
                    let total = progresso.total.unwrap_or(u64::MAX).max(1);
                    let porcento = (progresso.recebidos.saturating_mul(100) / total).min(100) as u8;
                    if porcento != ultimo {
                        ultimo = porcento;
                        let _ = envio.send_blocking(Passo::Porcento(porcento));
                    }
                });
                let _ = envio.send_blocking(Passo::Fim(resultado));
            }
        });
        let nova = versao.clone();
        self.mudar_atualizacao(Atualizacao::Baixando { versao, porcento: 0, cancelar }, cx);
        cx.spawn(async move |janela, cx| {
            while let Ok(passo) = passos.recv().await {
                let versao = nova.clone();
                let _ = janela.update(cx, |janela, cx| match passo {
                    Passo::Porcento(novo) => {
                        if let Atualizacao::Baixando { porcento, .. } = &mut janela.atualizacao {
                            *porcento = novo;
                            cx.notify();
                        }
                    }
                    Passo::Fim(resultado) => {
                        let atualizacao = match resultado {
                            Ok(msi) => Atualizacao::Pronta { versao, msi },
                            Err(FalhaAoAtualizar::Download(ErroDeDownload::Cancelado)) => {
                                Atualizacao::Nova(versao)
                            }
                            Err(falha) => Atualizacao::Falhou(causa(falha)),
                        };
                        janela.mudar_atualizacao(atualizacao, cx);
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn cancelar_atualizacao(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Atualizacao::Baixando { cancelar, .. } = &self.atualizacao {
            cancelar.store(true, Ordering::Relaxed);
        }
    }

    /// Fecha como sempre, guardando ou perguntando, e deixa o instalador para o fim.
    pub(super) fn reiniciar_e_atualizar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Atualizacao::Pronta { msi, .. } = &self.atualizacao else { return };
        self.a_instalar = Some(msi.clone());
        window.close_dialog(cx);
        if self.guardada.restaura() {
            self.guardar_e_fechar(window, cx);
        } else {
            self.fechar_janela(Vec::new(), window, cx);
        }
    }

    /// Entrega o instalador ao Windows, se houver um. Em caso de falha, avisa e devolve `false`.
    pub(super) fn entregar_instalador(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(msi) = self.a_instalar.take() else { return true };
        let Err(erro) = instalar_ao_sair(&msi) else { return true };
        let motivo = openjsoneditor_core::arquivo::Motivo::from(erro);
        registrar_falha("iniciar o instalador", motivo);
        self.informar(t!("atualizacao.nao_instalou").into(), motivo_do_acesso(motivo), window, cx);
        false
    }
}
