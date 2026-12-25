//! Exportação do Diagrama: o diálogo, o trabalho em segundo plano e o seu andamento.

use super::{Janela, arquivos::pasta_de, nome_de, pergunta::motivo_do_acesso};
use crate::{
    documento::Documento,
    perfil::{pasta_de_recuperacao, registrar_falha},
    preferencias::{em_uso, identificador},
    tema::CoresDoDiagrama,
};
use async_channel::Sender;
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        dialog::DialogFooter,
        live_region::LiveRegion,
        notification::Notification,
        progress::Progress,
        radio::{Radio, RadioGroup},
        status_bar::StatusBar,
        switch::Switch,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    arquivo::{self, FalhaAoGravar},
    dialogo,
    exportacao::{ESCALAS, Exportacao, Falha, Formato, escala_possivel},
    layout::Diagrama,
    perfil::EscolhasDaExportacao,
};
use rust_i18n::t;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const LARGURA: Pixels = px(480.);
/// Uma exportação mais curta que isto não mostra o andamento.
const ESPERA_DO_ANDAMENTO: Duration = Duration::from_millis(500);

/// Identifica o aviso do fim, para o de uma exportação tomar o lugar do da anterior.
struct AvisoDoFim;

/// Exportação em segundo plano. Há no máximo uma.
pub(super) struct EmCurso {
    porcento: u8,
    visivel: bool,
    cancelar: Arc<AtomicBool>,
}

/// O que será exportado, como estava no momento do pedido.
struct Pedido {
    diagrama: Arc<Diagrama>,
    cores: CoresDoDiagrama,
    escolhas: EscolhasDaExportacao,
    /// Sem ele, a imagem vai para a área de transferência.
    destino: Option<PathBuf>,
}

enum Passo {
    Porcento(u8),
    Fim(Result<Pronta, FalhaAoExportar>),
}

/// Imagem pronta, com a escala usada se ela é menor que a pedida.
struct Pronta {
    onde: Onde,
    reduzida: Option<u8>,
}

enum Onde {
    Arquivo(PathBuf),
    Memoria(Vec<u8>),
}

enum FalhaAoExportar {
    Cancelada,
    /// Nem em 1x a imagem respeita os limites do PNG.
    NaoCabe,
    Desenho,
    Gravacao(PathBuf, FalhaAoGravar),
}

impl From<Falha> for FalhaAoExportar {
    fn from(falha: Falha) -> Self {
        match falha {
            Falha::Cancelada => Self::Cancelada,
            Falha::Desenho => Self::Desenho,
        }
    }
}

impl Pedido {
    /// Roda fora da thread da interface.
    fn atender(
        self,
        cancelar: &AtomicBool,
        passos: &Sender<Passo>,
    ) -> Result<Pronta, FalhaAoExportar> {
        let Self { diagrama, cores, escolhas, destino } = self;
        let cores = cores.para_exportar();
        let transparente = escolhas.transparente;
        let exportacao = Exportacao { diagrama: &diagrama, cores: &cores, transparente, cancelar };
        let andamento = |porcento| {
            let _ = passos.send_blocking(Passo::Porcento(porcento));
        };
        let (bytes, reduzida) = match escolhas.formato {
            Formato::Svg => (exportacao.svg(andamento)?, None),
            Formato::Png => {
                let escala =
                    escala_possivel(&diagrama, escolhas.escala).ok_or(FalhaAoExportar::NaoCabe)?;
                let reduzida = (escala < escolhas.escala).then_some(escala);
                (exportacao.png(escala, andamento)?, reduzida)
            }
        };
        let onde = match destino {
            None => Onde::Memoria(bytes),
            Some(destino) => match arquivo::gravar(&destino, &bytes, &pasta_de_recuperacao()) {
                Ok(()) => Onde::Arquivo(destino),
                Err(falha) => {
                    registrar_falha("exportar a imagem", falha.motivo);
                    return Err(FalhaAoExportar::Gravacao(destino, falha));
                }
            },
        };
        Ok(Pronta { onde, reduzida })
    }
}

impl Janela {
    pub(super) fn abrir_exportacao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let recusa = if self.exportando.is_some() {
            Some(t!("exportacao.ja_ha_uma"))
        } else if self.documento().read(cx).para_exportar().is_none() {
            Some(t!("exportacao.sem_diagrama"))
        } else {
            None
        };
        if let Some(recusa) = recusa {
            return window.push_notification(Notification::warning(recusa), cx);
        }
        let documento = self.documento().clone();
        let janela = cx.weak_entity();
        let escolhas = self.perfil.exportacao().clone();
        let conteudo = cx.new(|cx| DialogoDaExportacao {
            _mudancas: cx.observe(&documento, |_, _, cx| cx.notify()),
            janela,
            documento,
            escolhas,
        });
        window.open_dialog(cx, move |dialogo, _, _| {
            dialogo
                .title(t!("exportacao.titulo").to_string())
                .w(LARGURA)
                .close_button(false)
                .child(conteudo.clone())
        });
    }

    /// Pergunta onde salvar e, com a resposta, fecha o diálogo e exporta.
    fn salvar_imagem(
        &mut self,
        mut pedido: Pedido,
        documento: &Entity<Documento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dono) = identificador(window).filter(|_| !self.escolhendo) else { return };
        self.escolhendo = true;
        let documento = documento.read(cx);
        let extensao = pedido.escolhas.formato.extensao();
        let nome = documento.nome();
        let nome = Path::new(&nome).file_stem().unwrap_or(nome.as_ref()).to_string_lossy();
        let nome = format!("{nome}.{extensao}");
        let perfil = self.perfil.clone();
        let da_exportacao = pedido.escolhas.pasta.clone();
        let do_documento = pasta_de(documento);
        let padrao = em_uso(cx).pasta_padrao.clone();
        let escolha = cx.background_spawn(async move {
            let pasta = da_exportacao
                .filter(|pasta| pasta.is_dir())
                .or_else(|| perfil.pasta_inicial(do_documento, padrao));
            dialogo::escolher_destino(dono, pasta.as_deref(), &nome, extensao)
        });
        cx.spawn_in(window, async move |janela, cx| {
            let destino = escolha.await;
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.escolhendo = false;
                let Some(destino) = destino else { return };
                pedido.escolhas.pasta = destino.parent().map(Path::to_owned);
                pedido.destino = Some(destino);
                window.close_dialog(cx);
                janela.exportar(pedido, window, cx);
            });
        })
        .detach();
    }

    fn exportar(&mut self, pedido: Pedido, window: &mut Window, cx: &mut Context<Self>) {
        if self.exportando.is_some() {
            return;
        }
        *self.perfil.exportacao() = pedido.escolhas.clone();
        let perfil = self.perfil.clone();
        cx.background_spawn(async move { perfil.gravar_exportacao() }).detach();

        let cancelar = Arc::new(AtomicBool::new(false));
        self.exportando = Some(EmCurso { porcento: 0, visivel: false, cancelar: cancelar.clone() });
        let (envio, passos) = async_channel::unbounded();
        cx.background_spawn({
            let cancelar = cancelar.clone();
            async move {
                let fim = pedido.atender(&cancelar, &envio);
                let _ = envio.send_blocking(Passo::Fim(fim));
            }
        })
        .detach();
        cx.spawn(async move |janela, cx| {
            cx.background_executor().timer(ESPERA_DO_ANDAMENTO).await;
            let _ = janela.update(cx, |janela, cx| {
                // Pode já ser outra exportação.
                let em_curso = janela.exportando.as_mut();
                if let Some(atual) = em_curso.filter(|e| Arc::ptr_eq(&e.cancelar, &cancelar)) {
                    atual.visivel = true;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.spawn_in(window, async move |janela, cx| {
            let mut fim = None;
            while let Ok(passo) = passos.recv().await {
                match passo {
                    Passo::Porcento(porcento) => {
                        let _ = janela.update(cx, |janela, cx| {
                            if let Some(em_curso) = &mut janela.exportando {
                                em_curso.porcento = porcento;
                                if em_curso.visivel {
                                    cx.notify();
                                }
                            }
                        });
                    }
                    Passo::Fim(resultado) => fim = Some(resultado),
                }
            }
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.exportando = None;
                cx.notify();
                // Sem resposta, o trabalho parou por uma falha inesperada, que já está no log.
                janela.concluir(fim.unwrap_or(Err(FalhaAoExportar::Desenho)), window, cx);
            });
        })
        .detach();
    }

    fn concluir(
        &mut self,
        fim: Result<Pronta, FalhaAoExportar>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (titulo, motivo): (SharedString, SharedString) = match fim {
            Ok(Pronta { onde, reduzida }) => {
                let reducao = reduzida
                    .map(|escala| format!(" {}", t!("exportacao.reduzida", escala = escala)))
                    .unwrap_or_default();
                let aviso = match onde {
                    Onde::Memoria(png) => {
                        let imagem = Image::from_bytes(ImageFormat::Png, png);
                        cx.write_to_clipboard(ClipboardItem::new_image(&imagem));
                        Notification::success(t!("exportacao.copiada") + reducao.as_str())
                    }
                    Onde::Arquivo(caminho) => {
                        let salva = t!("exportacao.salva", nome = nome_de(&caminho));
                        Notification::success(salva + reducao.as_str()).action(move |_, _, cx| {
                            let caminho = caminho.clone();
                            Button::new("abrir-pasta")
                                .small()
                                .label(t!("exportacao.abrir_pasta"))
                                .on_click(cx.listener(move |aviso, _, window, cx| {
                                    aviso.dismiss(window, cx);
                                    cx.reveal_path(&caminho);
                                }))
                        })
                    }
                };
                return window.push_notification(aviso.id::<AvisoDoFim>(), cx);
            }
            Err(FalhaAoExportar::Cancelada) => return,
            Err(FalhaAoExportar::NaoCabe) => {
                (t!("exportacao.nao_exportou").into(), t!("exportacao.nao_cabe").into())
            }
            Err(FalhaAoExportar::Desenho) => {
                (t!("exportacao.nao_exportou").into(), t!("exportacao.falhou").into())
            }
            Err(FalhaAoExportar::Gravacao(caminho, falha)) => {
                let mut motivo = motivo_do_acesso(falha.motivo).to_string();
                if let Some(copia) = falha.recuperado {
                    motivo.push(' ');
                    motivo += &t!("arquivo.copia_guardada", caminho = copia.display());
                }
                (t!("arquivo.nao_salvou", nome = nome_de(&caminho)).into(), motivo.into())
            }
        };
        self.informar(titulo, motivo, window, cx);
    }

    /// Andamento ao lado da barra de estado, com "Cancelar".
    pub(super) fn andamento_da_exportacao(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let em_curso = self.exportando.as_ref().filter(|em_curso| em_curso.visivel)?;
        let cancelando = em_curso.cancelar.load(Ordering::Relaxed);
        let mensagem: SharedString = if cancelando {
            t!("exportacao.cancelando").into()
        } else {
            t!("exportacao.exportando").into()
        };
        Some(
            StatusBar::new()
                .h(px(28.))
                .left(LiveRegion::new("exportando", mensagem.clone()))
                .left(
                    div().w(px(120.)).child(
                        Progress::new("andamento-da-exportacao")
                            .value(f32::from(em_curso.porcento))
                            .accessibility_label(mensagem),
                    ),
                )
                .left(
                    Button::new("cancelar-exportacao")
                        .ghost()
                        .xsmall()
                        .label(t!("dialogo.cancelar"))
                        .accessibility_label(t!("exportacao.cancelar"))
                        .disabled(cancelando)
                        .on_click(cx.listener(|janela, _, _, cx| {
                            if let Some(em_curso) = &janela.exportando {
                                em_curso.cancelar.store(true, Ordering::Relaxed);
                                cx.notify();
                            }
                        })),
                ),
        )
    }
}

/// Conteúdo do diálogo.
struct DialogoDaExportacao {
    janela: WeakEntity<Janela>,
    documento: Entity<Documento>,
    escolhas: EscolhasDaExportacao,
    _mudancas: Subscription,
}

impl DialogoDaExportacao {
    fn mudar(&mut self, mudar: impl FnOnce(&mut EscolhasDaExportacao), cx: &mut Context<Self>) {
        mudar(&mut self.escolhas);
        cx.notify();
    }

    fn pedido(&self, cx: &App) -> Option<Pedido> {
        Some(Pedido {
            diagrama: self.documento.read(cx).para_exportar()?.clone(),
            cores: CoresDoDiagrama::do_tema(cx),
            escolhas: self.escolhas.clone(),
            destino: None,
        })
    }

    fn salvar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pedido) = self.pedido(cx) else { return };
        let _ = self.janela.update(cx, |janela, cx| {
            janela.salvar_imagem(pedido, &self.documento, window, cx);
        });
    }

    fn copiar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pedido) = self.pedido(cx) else { return };
        window.close_dialog(cx);
        let _ = self.janela.update(cx, |janela, cx| janela.exportar(pedido, window, cx));
    }
}

/// Nome da escolha à esquerda e as opções à direita.
fn escolha<const N: usize>(
    id: &'static str,
    nome: SharedString,
    opcoes: [SharedString; N],
    atual: Option<usize>,
    mudar: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let botoes = opcoes.into_iter().enumerate().map(|(indice, opcao)| {
        // O leitor de tela não anuncia o nome do grupo ao chegar em uma opção.
        let completo = format!("{nome}: {opcao}");
        Radio::new((id, indice)).label(opcao).accessibility_label(completo)
    });
    let grupo = RadioGroup::horizontal(id).children(botoes).selected_index(atual).on_change(mudar);
    div()
        .flex()
        .items_center()
        .gap_4()
        .child(div().w(px(80.)).flex_shrink_0().child(nome))
        .child(grupo)
}

impl Render for DialogoDaExportacao {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let documento = self.documento.read(cx);
        let png = self.escolhas.formato == Formato::Png;
        let diagrama = documento.para_exportar();
        let possivel =
            diagrama.and_then(|diagrama| escala_possivel(diagrama, self.escolhas.escala));
        let cabe = diagrama.is_some() && (!png || possivel.is_some());

        let mut avisos: Vec<SharedString> = Vec::new();
        if documento.erro().is_some() {
            avisos.push(t!("exportacao.desatualizada").into());
        }
        match possivel {
            _ if !png => {}
            None => avisos.push(t!("exportacao.nao_cabe").into()),
            Some(escala) if escala < self.escolhas.escala => {
                avisos.push(t!("exportacao.vai_reduzir", escala = escala).into());
            }
            Some(_) => {}
        }
        let avisos = avisos.into_iter().enumerate().map(|(indice, aviso)| {
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .flex_shrink_0()
                        .text_color(cx.theme().warning),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(LiveRegion::new(("aviso-da-exportacao", indice), aviso)),
                )
        });

        let formato = Formato::TODOS.iter().position(|&f| f == self.escolhas.formato);
        let escala = ESCALAS.iter().position(|&escala| escala == self.escolhas.escala);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pt_2()
            .text_sm()
            .child(escolha(
                "formato",
                t!("exportacao.formato").into(),
                Formato::TODOS.map(|formato| formato.extensao().to_uppercase().into()),
                formato,
                cx.listener(|dialogo, &indice: &usize, _, cx| {
                    dialogo.mudar(|escolhas| escolhas.formato = Formato::TODOS[indice], cx);
                }),
            ))
            .when(png, |conteudo| {
                conteudo.child(escolha(
                    "escala",
                    t!("exportacao.escala").into(),
                    ESCALAS.map(|escala| format!("{escala}x").into()),
                    escala,
                    cx.listener(|dialogo, &indice: &usize, _, cx| {
                        dialogo.mudar(|escolhas| escolhas.escala = ESCALAS[indice], cx);
                    }),
                ))
            })
            .child(
                Switch::new("fundo-transparente")
                    .checked(self.escolhas.transparente)
                    .label(SharedString::from(t!("exportacao.transparente")))
                    .on_change(cx.listener(|dialogo, &ligada: &bool, _, cx| {
                        dialogo.mudar(|escolhas| escolhas.transparente = ligada, cx);
                    })),
            )
            .children(avisos)
            .child(
                DialogFooter::new()
                    .child(
                        Button::new("cancelar-dialogo")
                            .label(t!("dialogo.cancelar"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    // A área de transferência só recebe PNG.
                    .when(png, |rodape| {
                        rodape.child(
                            Button::new("copiar-imagem")
                                .label(t!("exportacao.copiar"))
                                .disabled(!cabe)
                                .on_click(cx.listener(|dialogo, _, window, cx| {
                                    dialogo.copiar(window, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("salvar-imagem")
                            .label(t!("exportacao.salvar"))
                            .primary()
                            .disabled(!cabe)
                            .on_click(cx.listener(|dialogo, _, window, cx| {
                                dialogo.salvar(window, cx);
                            })),
                    ),
            )
    }
}
