//! O diálogo de Configurações, e o que acontece quando uma preferência muda.

use super::{
    Acao, Janela,
    atualizacao::{Atualizacao, VERSAO},
    pergunta::Botao,
};
use crate::{
    perfil::{self, registrar_falha},
    preferencias::{self, em_uso, identificador},
};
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
        scroll::ScrollableElement as _,
        switch::Switch,
    },
    *,
};
use openjsoneditor_core::{
    dialogo,
    idioma::Idioma,
    perfil::{Leitura, Preferencias, TAMANHOS_DA_LETRA, Tema},
};
use rust_i18n::t;

/// Página de aplicativos padrão do Windows, no nome que o instalador registra.
const APLICATIVOS_PADRAO: &str = "ms-settings:defaultapps?registeredAppUser=openJSONeditor";

const LARGURA: Pixels = px(620.);
/// Altura do diálogo além do conteúdo: margens, título e rodapé.
const MOLDURA: Pixels = px(190.);
/// Posição da seção Sistema entre as do diálogo.
const SECAO_SISTEMA: usize = 2;

/// Na ordem em que aparecem.
const IDIOMAS: [Option<Idioma>; 3] = [None, Some(Idioma::Portugues), Some(Idioma::Ingles)];
const TEMAS: [Option<Tema>; 3] = [None, Some(Tema::Claro), Some(Tema::Escuro)];

impl Janela {
    pub(super) fn configurar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        self.abrir_configuracoes(window, cx);
    }

    /// Abre com a seção Sistema à vista.
    pub(super) fn configurar_sistema(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rolagem = self.abrir_configuracoes(window, cx);
        // Antes do primeiro quadro, as seções ainda não têm posição.
        window.on_next_frame(move |window, _| {
            rolagem.scroll_to_top_of_item(SECAO_SISTEMA);
            window.refresh();
        });
    }

    fn abrir_configuracoes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> ScrollHandle {
        let janela = cx.entity();
        let configuracoes = cx.new(|cx| Configuracoes::novas(&janela, cx));
        let rolagem = configuracoes.read(cx).rolagem.clone();
        window.open_dialog(cx, move |dialogo, _, _| {
            dialogo
                .title(t!("configuracoes.titulo").to_string())
                .w(LARGURA)
                .close_button(false)
                .overlay_closable(false)
                .child(configuracoes.clone())
                .footer(
                    DialogFooter::new().child(
                        Button::new("fechar-configuracoes")
                            .label(t!("dialogo.fechar"))
                            .primary()
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        });
        rolagem
    }

    /// Muda as preferências na hora e as grava em segundo plano.
    pub(super) fn mudar_preferencias(
        &mut self,
        mudar: impl FnOnce(&mut Preferencias),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut novas = em_uso(cx).clone();
        mudar(&mut novas);
        if novas == *em_uso(cx) {
            return;
        }
        perfil::pedir_preferencias(novas.clone());
        self.adotar(novas, window, cx);
        let gravacao = cx.background_spawn(async { perfil::gravar_preferencias() });
        cx.spawn_in(window, async move |_, cx| {
            if gravacao.await.is_err() {
                let _ = cx.update(|window, cx| {
                    let aviso = Notification::warning(t!("preferencias.nao_gravou"));
                    window.push_notification(aviso, cx);
                });
            }
        })
        .detach();
    }

    fn adotar(&mut self, novas: Preferencias, window: &mut Window, cx: &mut Context<Self>) {
        let antigas = em_uso(cx).clone();
        preferencias::trocar(novas.clone(), cx);
        if (novas.tema, novas.tamanho_da_letra) != (antigas.tema, antigas.tamanho_da_letra) {
            preferencias::aplicar_tema(Some(window), cx);
        }
        if novas.restaurar_abas != antigas.restaurar_abas {
            self.ligar_restauracao(novas.restaurar_abas, cx);
        }
        self.aplicar_idioma(window, cx);
        cx.refresh_windows();
    }

    /// Refaz os textos se o idioma mudou, aqui ou no Windows.
    pub(super) fn aplicar_idioma(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !preferencias::aplicar_idioma(cx) {
            return;
        }
        for aba in &self.abas {
            aba.documento.update(cx, |documento, cx| documento.traduzir(cx));
        }
        self.atualizar_titulo(window, cx);
        cx.refresh_windows();
    }

    /// Passa a usar o que foi escrito à mão no arquivo de preferências.
    pub(super) fn reler_preferencias(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let atuais = em_uso(cx).clone();
        let leitura = cx.background_spawn(async move { perfil::ler_preferencias(&atuais) });
        cx.spawn_in(window, async move |janela, cx| {
            let (lidas, leitura) = leitura.await;
            if leitura != Leitura::Ausente {
                let _ = janela.update_in(cx, |janela, window, cx| janela.adotar(lidas, window, cx));
            }
        })
        .detach();
    }

    /// Muda o tamanho da letra em `passo` pixels ou, sem ele, volta ao padrão.
    pub(super) fn mudar_letra(
        &mut self,
        passo: Option<i8>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mudar_preferencias(
            |preferencias| {
                let atual = preferencias.tamanho_da_letra;
                preferencias.tamanho_da_letra = match passo {
                    Some(passo) => atual
                        .saturating_add_signed(passo)
                        .clamp(*TAMANHOS_DA_LETRA.start(), *TAMANHOS_DA_LETRA.end()),
                    None => Preferencias::default().tamanho_da_letra,
                };
            },
            window,
            cx,
        );
    }

    /// `Ctrl` com a roda do mouse sobre o Texto: um passo por linha inteira.
    pub(super) fn rolar_letra(
        &mut self,
        delta: ScrollDelta,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let linha = px(20.);
        self.roda += delta.pixel_delta(linha).y / linha;
        if self.roda.abs() >= 1. {
            let passo = if self.roda > 0. { 1 } else { -1 };
            self.roda = 0.;
            self.mudar_letra(Some(passo), window, cx);
        }
    }

    fn escolher_pasta_padrao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dono) = identificador(window).filter(|_| !self.escolhendo) else { return };
        self.escolhendo = true;
        let atual = em_uso(cx).pasta_padrao.clone();
        let escolha = cx.background_spawn(async move {
            let pasta = atual.filter(|pasta| pasta.is_dir()).or_else(dialogo::documentos);
            dialogo::escolher_pasta(dono, pasta.as_deref())
        });
        cx.spawn_in(window, async move |janela, cx| {
            let pasta = escolha.await;
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.escolhendo = false;
                if pasta.is_some() {
                    janela.mudar_preferencias(|p| p.pasta_padrao = pasta, window, cx);
                }
            });
        })
        .detach();
    }

    fn abrir_preferencias(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        // Pode ter sido apagado com o aplicativo aberto, ou ainda ter uma mudança por gravar.
        perfil::pedir_preferencias(em_uso(cx).clone());
        let gravacao = cx.background_spawn(async { perfil::gravar_preferencias() });
        cx.spawn_in(window, async move |janela, cx| {
            // Se falhou, abrir mostra o motivo.
            let _ = gravacao.await;
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.abrir(vec![perfil::arquivo_de_preferencias()], window, cx);
            });
        })
        .detach();
    }

    fn abrir_registro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let existe =
            cx.background_spawn(async { Some(perfil::registro()).filter(|r| r.is_file()) });
        cx.spawn_in(window, async move |janela, cx| {
            let registro = existe.await;
            let _ = janela.update_in(cx, |janela, window, cx| match registro {
                Some(registro) => cx.open_with_system(&registro),
                None => janela.informar(
                    t!("configuracoes.registro_vazio").into(),
                    t!("configuracoes.registro_vazio_detalhe").into(),
                    window,
                    cx,
                ),
            });
        })
        .detach();
    }

    fn confirmar(
        &mut self,
        titulo: SharedString,
        descricao: SharedString,
        botao: SharedString,
        acao: Acao,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let botoes = vec![
            Botao::novo(t!("dialogo.cancelar"), None),
            Botao::novo(botao, Some(acao)).principal(),
        ];
        self.perguntar(titulo, descricao, botoes, window, cx);
    }

    fn perguntar_se_limpa(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirmar(
            t!("configuracoes.limpar_pergunta").into(),
            t!("configuracoes.limpar_explicacao").into(),
            t!("configuracoes.limpar_confirma").into(),
            Box::new(|janela, window, cx| janela.limpar_dados_locais(window, cx)),
            window,
            cx,
        );
    }

    fn perguntar_se_restaura_padroes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirmar(
            t!("configuracoes.padroes_pergunta").into(),
            t!("configuracoes.padroes_explicacao").into(),
            t!("configuracoes.padroes").into(),
            Box::new(|janela, window, cx| {
                janela.mudar_preferencias(|p| *p = Preferencias::default(), window, cx);
            }),
            window,
            cx,
        );
    }

    fn limpar_dados_locais(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let limpeza = self.esquecer_sessao(cx);
        cx.spawn_in(window, async move |janela, cx| {
            let resultado = limpeza.await;
            let aviso = match resultado {
                Ok(()) => Notification::success(t!("configuracoes.limpou")),
                Err(motivo) => {
                    cx.background_spawn(async move {
                        registrar_falha("limpar os dados locais", motivo);
                    })
                    .detach();
                    Notification::warning(t!("configuracoes.nao_limpou")).autohide(false)
                }
            };
            let _ = janela.update_in(cx, |_, window, cx| {
                window.push_notification(aviso, cx);
                // O menu mostra os recentes.
                cx.notify();
            });
        })
        .detach();
    }
}

/// Conteúdo do diálogo.
struct Configuracoes {
    janela: WeakEntity<Janela>,
    rolagem: ScrollHandle,
    _assinaturas: [Subscription; 2],
}

/// O que um botão do diálogo faz na janela.
type Tarefa = fn(&mut Janela, &mut Window, &mut Context<Janela>);

impl Configuracoes {
    fn novas(janela: &Entity<Janela>, cx: &mut Context<Self>) -> Self {
        Self {
            janela: janela.downgrade(),
            rolagem: ScrollHandle::new(),
            _assinaturas: [
                preferencias::observar(cx, |_, cx| cx.notify()),
                cx.observe(janela, |_, _, cx| cx.notify()),
            ],
        }
    }

    fn escolha<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        nome: SharedString,
        opcoes: [(T, SharedString); 3],
        atual: T,
        mudar: fn(&mut Preferencias, T),
    ) -> impl IntoElement + use<T> {
        let janela = self.janela.clone();
        let valores = opcoes.each_ref().map(|(valor, _)| *valor);
        let botoes = opcoes.into_iter().enumerate().map(|(indice, (_, opcao))| {
            // O leitor de tela não anuncia o nome do grupo ao chegar em uma opção.
            let completo = format!("{nome}: {opcao}");
            Radio::new((id, indice)).label(opcao).accessibility_label(completo)
        });
        RadioGroup::horizontal(id)
            .children(botoes)
            .selected_index(valores.iter().position(|valor| *valor == atual))
            .on_change(move |&indice, window, cx| {
                let _ = janela.update(cx, |janela, cx| {
                    janela.mudar_preferencias(|p| mudar(p, valores[indice]), window, cx);
                });
            })
    }

    fn chave(
        &self,
        id: &'static str,
        nome: SharedString,
        ligada: bool,
        mudar: fn(&mut Preferencias, bool),
    ) -> impl IntoElement + use<> {
        let janela = self.janela.clone();
        Switch::new(id).checked(ligada).label(nome).on_change(move |&ligada, window, cx| {
            let _ = janela.update(cx, |janela, cx| {
                janela.mudar_preferencias(|p| mudar(p, ligada), window, cx);
            });
        })
    }

    fn botao(&self, id: &'static str, nome: SharedString, tarefa: Tarefa) -> Button {
        let janela = self.janela.clone();
        Button::new(id).small().label(nome).on_click(move |_, window, cx| {
            let _ = janela.update(cx, |janela, cx| tarefa(janela, window, cx));
        })
    }

    fn letra(&self, tamanho: u8) -> impl IntoElement + use<> {
        let passo = |id, icone, nome: SharedString, limite: u8, tarefa: Tarefa| {
            let janela = self.janela.clone();
            Button::new(id)
                .small()
                .icon(Icon::new(icone))
                .accessibility_label(nome.clone())
                .tooltip(nome)
                .disabled(tamanho == limite)
                .on_click(move |_, window, cx| {
                    let _ = janela.update(cx, |janela, cx| tarefa(janela, window, cx));
                })
        };
        let (minimo, maximo) = (*TAMANHOS_DA_LETRA.start(), *TAMANHOS_DA_LETRA.end());
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(passo(
                "diminuir-letra",
                IconName::Minus,
                t!("configuracoes.diminuir_letra").into(),
                minimo,
                |janela, window, cx| janela.mudar_letra(Some(-1), window, cx),
            ))
            .child(LiveRegion::new("tamanho-da-letra", format!("{tamanho} px")))
            .child(passo(
                "aumentar-letra",
                IconName::Plus,
                t!("configuracoes.aumentar_letra").into(),
                maximo,
                |janela, window, cx| janela.mudar_letra(Some(1), window, cx),
            ))
    }
}

impl Configuracoes {
    /// Situação da atualização e o próximo passo.
    fn atualizacao(&self, atualizacao: &Atualizacao) -> Div {
        let (situacao, passo): (SharedString, Option<(SharedString, Tarefa)>) = match atualizacao {
            Atualizacao::Parada => return div(),
            Atualizacao::Procurando => (t!("atualizacao.procurando").into(), None),
            Atualizacao::EmDia => (t!("atualizacao.em_dia").into(), None),
            Atualizacao::Falhou(causa) => (causa.clone(), None),
            Atualizacao::Nova(versao) => (
                t!("atualizacao.nova", versao = versao.numero).into(),
                Some((t!("atualizacao.atualizar").into(), Janela::baixar_atualizacao)),
            ),
            Atualizacao::Baixando { versao, .. } => (
                t!("atualizacao.baixando", versao = versao.numero).into(),
                Some((t!("dialogo.cancelar").into(), Janela::cancelar_atualizacao)),
            ),
            Atualizacao::Pronta { versao, .. } => (
                t!("atualizacao.pronta", versao = versao.numero).into(),
                Some((t!("atualizacao.reiniciar").into(), Janela::reiniciar_e_atualizar)),
            ),
        };
        let progresso = match atualizacao {
            Atualizacao::Baixando { porcento, .. } => Some(
                Progress::new("progresso-da-atualizacao")
                    .value(f32::from(*porcento))
                    .accessibility_label(situacao.clone()),
            ),
            _ => None,
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(LiveRegion::new("situacao-da-atualizacao", situacao))
                    // O mesmo botão em todos os passos, para não perder o foco do teclado.
                    .children(passo.map(|(nome, tarefa)| {
                        self.botao("passo-da-atualizacao", nome, tarefa).primary()
                    })),
            )
            .children(progresso)
    }
}

/// Nome da preferência à esquerda e o controle à direita.
fn linha(nome: SharedString, controle: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_1()
        .child(div().w(px(130.)).flex_shrink_0().child(nome))
        .child(controle)
}

fn botoes(botoes: impl IntoIterator<Item = Button>) -> Div {
    div().flex().flex_wrap().gap_2().children(botoes)
}

impl Render for Configuracoes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let preferencias = em_uso(cx).clone();
        let pode_limpar =
            self.janela.upgrade().is_some_and(|janela| janela.read(cx).guardada.pode_esquecer());
        let secao = |nome: SharedString| {
            div().flex().flex_col().gap_3().child(
                div()
                    .id(nome.clone())
                    .role(Role::Heading)
                    .aria_label(nome.clone())
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(nome),
            )
        };
        let do_windows = || SharedString::from(t!("configuracoes.do_windows"));
        // O nome de cada idioma não é traduzido, para ser reconhecido por quem o fala.
        let nomes_dos_idiomas = [do_windows(), "Português".into(), "English".into()];
        let nomes_dos_temas =
            [do_windows(), t!("configuracoes.claro").into(), t!("configuracoes.escuro").into()];
        let opcoes = |indice: usize| (IDIOMAS[indice], nomes_dos_idiomas[indice].clone());
        let idiomas = std::array::from_fn(opcoes);
        let temas = std::array::from_fn(|i| (TEMAS[i], nomes_dos_temas[i].clone()));

        let pasta = preferencias.pasta_padrao.as_ref().map_or_else(
            || SharedString::from(t!("configuracoes.documentos")),
            |pasta| pasta.display().to_string().into(),
        );
        let pasta_padrao = div()
            .flex()
            .flex_col()
            .gap_2()
            .min_w_0()
            .flex_1()
            .child(
                div()
                    .id("pasta-padrao")
                    .role(Role::Label)
                    .aria_value(pasta.clone())
                    .text_color(cx.theme().muted_foreground)
                    .child(pasta),
            )
            .child(botoes([
                self.botao(
                    "escolher-pasta",
                    t!("configuracoes.escolher_pasta").into(),
                    Janela::escolher_pasta_padrao,
                ),
                self.botao(
                    "usar-pasta-padrao",
                    t!("configuracoes.usar_pasta_padrao").into(),
                    |janela, window, cx| {
                        janela.mudar_preferencias(|p| p.pasta_padrao = None, window, cx);
                    },
                )
                .disabled(preferencias.pasta_padrao.is_none()),
            ]));
        let nome_do_idioma = SharedString::from(t!("configuracoes.idioma"));
        let nome_do_tema = SharedString::from(t!("configuracoes.tema"));
        let versao = t!("configuracoes.versao", versao = VERSAO);
        let (atualizacao, ocupada) = self.janela.upgrade().map_or_else(
            || (div(), true),
            |janela| {
                let atualizacao = &janela.read(cx).atualizacao;
                (self.atualizacao(atualizacao), atualizacao.ocupada())
            },
        );

        let conteudo = div()
            .id("secoes")
            .track_scroll(&self.rolagem)
            .overflow_y_scroll()
            .max_h((window.viewport_size().height - MOLDURA).max(px(120.)))
            .flex()
            .flex_col()
            .gap_6()
            .py_2()
            .pl_1()
            .pr_3()
            .text_sm()
            .child(
                secao(t!("configuracoes.geral").into())
                    .child(linha(
                        nome_do_idioma.clone(),
                        self.escolha(
                            "idioma",
                            nome_do_idioma,
                            idiomas,
                            preferencias.idioma,
                            |p, i| {
                                p.idioma = i;
                            },
                        ),
                    ))
                    .child(linha(
                        nome_do_tema.clone(),
                        self.escolha("tema", nome_do_tema, temas, preferencias.tema, |p, tema| {
                            p.tema = tema;
                        }),
                    ))
                    .child(
                        linha(t!("configuracoes.pasta_padrao").into(), pasta_padrao).items_start(),
                    ),
            )
            .child(
                secao(t!("configuracoes.edicao").into())
                    .child(self.chave(
                        "restaurar-abas",
                        t!("configuracoes.restaurar_abas").into(),
                        preferencias.restaurar_abas,
                        |p, ligada| p.restaurar_abas = ligada,
                    ))
                    .child(self.chave(
                        "seguir-cursor",
                        t!("configuracoes.seguir_cursor").into(),
                        preferencias.seguir_cursor,
                        |p, ligada| p.seguir_cursor = ligada,
                    ))
                    .child(self.chave(
                        "cores-por-chave",
                        t!("configuracoes.cores_por_chave").into(),
                        preferencias.cores_por_chave,
                        |p, ligada| p.cores_por_chave = ligada,
                    ))
                    .child(linha(
                        t!("configuracoes.letra").into(),
                        self.letra(preferencias.tamanho_da_letra),
                    )),
            )
            .child(
                secao(t!("configuracoes.sistema").into())
                    .child(
                        div()
                            .id("versao")
                            .role(Role::Label)
                            .aria_value(versao.to_string())
                            .child(versao.to_string()),
                    )
                    .child(botoes([
                        self.botao(
                            "procurar-atualizacoes",
                            t!("atualizacao.procurar").into(),
                            Janela::procurar_atualizacoes,
                        )
                        .disabled(ocupada),
                        self.botao(
                            "tornar-padrao",
                            t!("configuracoes.tornar_padrao").into(),
                            |_, _, cx| cx.open_url(APLICATIVOS_PADRAO),
                        ),
                    ]))
                    .child(atualizacao),
            )
            .child(
                secao(t!("configuracoes.dados").into()).child(botoes([
                    self.botao(
                        "abrir-preferencias",
                        t!("configuracoes.abrir_preferencias").into(),
                        Janela::abrir_preferencias,
                    ),
                    self.botao(
                        "abrir-registro",
                        t!("configuracoes.abrir_registro").into(),
                        Janela::abrir_registro,
                    ),
                    self.botao(
                        "limpar-dados",
                        t!("configuracoes.limpar").into(),
                        Janela::perguntar_se_limpa,
                    )
                    .disabled(!pode_limpar),
                    self.botao(
                        "restaurar-padroes",
                        t!("configuracoes.padroes_botao").into(),
                        Janela::perguntar_se_restaura_padroes,
                    ),
                ])),
            );
        div().relative().child(conteudo).vertical_scrollbar(&self.rolagem)
    }
}
