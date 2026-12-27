//! Janela principal: as abas, o menu e as ações de arquivo.

mod aba;
mod arquivos;
mod atalhos;
mod atualizacao;
mod busca_do_texto;
mod configuracoes;
mod disco;
mod esquema;
mod exportacao;
mod foco;
mod pergunta;
mod sessao;
mod sobre;

use crate::{
    barra_de_estado::menu_do_esquema,
    documento::{Documento, NoDisco},
    perfil::{Perfil, gravar_preferencias},
    preferencias::{aplicar_tema, em_uso},
    visoes::Visao,
};
use aba::{Aba, nome_na_aba};
use async_channel::Receiver;
use atualizacao::Atualizacao;
use disco::Vigias;
use exportacao::EmCurso;
use foco::{Area, Focos};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::{Editor, Enter, Redo, Replace, default_context_menu},
        live_region::LiveRegion,
        menu::{DropdownMenu as _, PopupMenuItem, ShowContextMenu},
        native_menu::NativeMenu,
        notification::Notification,
        resizable::{h_resizable, resizable_panel},
        tab::{Tab, TabBar},
        tooltip::Tooltip,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::perfil::Leitura;
pub use pergunta::motivo_de_nao_abrir;
use rust_i18n::t;
use sessao::Guardada;
use std::path::{Path, PathBuf};

actions!(
    janela,
    [
        Nova,
        Abrir,
        Salvar,
        SalvarComo,
        SalvarTudo,
        ExportarImagem,
        FecharAba,
        ProximaAba,
        AbaAnterior,
        LimparRecentes,
        Configurar,
        AumentarLetra,
        DiminuirLetra,
        LetraPadrao,
        Buscar,
        ProximaArea,
        AreaAnterior,
        AbrirMenu,
        MostrarAtalhos,
        Corrigir,
        Sobre
    ]
);

/// Largura a partir da qual o nome de uma aba é cortado.
const LARGURA_DA_ABA: Pixels = px(240.);

/// Contexto das teclas que só valem no Texto.
const NO_TEXTO: &str = "Texto";

/// O que fazer na janela depois de uma pergunta ou de uma gravação.
type Acao = Box<dyn FnOnce(&mut Janela, &mut Window, &mut Context<Janela>)>;

/// Teclas da janela e do Texto.
pub fn instalar_teclas(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", Nova, None),
        KeyBinding::new("ctrl-o", Abrir, None),
        KeyBinding::new("ctrl-s", Salvar, None),
        KeyBinding::new("ctrl-shift-s", SalvarComo, None),
        KeyBinding::new("ctrl-shift-e", ExportarImagem, None),
        KeyBinding::new("ctrl-w", FecharAba, None),
        KeyBinding::new("ctrl-tab", ProximaAba, None),
        KeyBinding::new("ctrl-shift-tab", AbaAnterior, None),
        KeyBinding::new("ctrl-,", Configurar, None),
        KeyBinding::new("f6", ProximaArea, None),
        KeyBinding::new("shift-f6", AreaAnterior, None),
        KeyBinding::new("f10", AbrirMenu, None),
        KeyBinding::new("f1", MostrarAtalhos, None),
        KeyBinding::new("ctrl-.", Corrigir, None),
        // No lugar da tecla do editor do GPUI Kit, que abriria sugestões que não existem aqui.
        KeyBinding::new("ctrl-.", Corrigir, Some("Input")),
        // `Shift+F10` já vem do GPUI Kit.
        KeyBinding::new("menu", ShowContextMenu, None),
        // `Ctrl+Y` também.
        KeyBinding::new("ctrl-shift-z", Redo, None),
        // Com o foco no Texto, vale a mesma tecla do GPUI Kit.
        KeyBinding::new("ctrl-f", Buscar, None),
        KeyBinding::new("ctrl-+", AumentarLetra, Some(NO_TEXTO)),
        KeyBinding::new("ctrl-shift-+", AumentarLetra, Some(NO_TEXTO)),
        KeyBinding::new("ctrl-=", AumentarLetra, Some(NO_TEXTO)),
        KeyBinding::new("ctrl--", DiminuirLetra, Some(NO_TEXTO)),
        KeyBinding::new("ctrl-0", LetraPadrao, Some(NO_TEXTO)),
        // O GPUI Kit fecha o diálogo com `Enter`, sem acionar o botão em foco.
        KeyBinding::new("enter", NoAction, Some("Dialog")),
    ]);
    // Depois das que valem em toda a janela, para valerem no lugar delas.
    cx.bind_keys(foco::teclas_do_menu());
}

pub struct Janela {
    /// Nunca vazia: fechar a última deixa um Documento novo no lugar.
    abas: Vec<Aba>,
    ativa: usize,
    /// O último painel com foco foi o do Diagrama, e não o do Texto.
    nas_visoes: bool,
    focos: Focos,
    rolagem_das_abas: ScrollHandle,
    perfil: Perfil,
    titulo: String,
    /// Nomes dos arquivos que estão sendo abertos.
    abrindo: Vec<String>,
    /// O diálogo "Abrir" está na tela.
    escolhendo: bool,
    guardada: Guardada,
    vigias: Vigias,
    /// Linhas da roda do mouse, com `Ctrl`, que ainda não mudaram o tamanho da letra.
    roda: f32,
    atualizacao: Atualizacao,
    exportando: Option<EmCurso>,
    /// Instalador que deve rodar quando a janela fechar.
    a_instalar: Option<PathBuf>,
    _assinaturas: [Subscription; 4],
}

impl Janela {
    /// Abre com as abas da última sessão e os arquivos dados ou, sem nada disso, com um Documento
    /// novo.
    ///
    /// `pedidos` traz os caminhos de cada nova execução do aplicativo. Sem ele, outra instância é
    /// dona da sessão, e esta não a lê nem a muda.
    pub fn nova(
        arquivos: Vec<PathBuf>,
        pedidos: Option<Receiver<Vec<PathBuf>>>,
        preferencias: Leitura,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let aparencia = cx.observe_window_appearance(window, |_, window, cx| {
            aplicar_tema(Some(window), cx);
        });
        let janela = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            janela.update(cx, |janela, cx| janela.pode_fechar(window, cx)).unwrap_or(true)
        });
        let ativacao = cx.observe_window_activation(window, |janela, window, cx| {
            if window.is_window_active() {
                janela.conferir_arquivos(window, cx);
                janela.aplicar_idioma(window, cx);
            }
        });
        // Ao sair do Windows, não há tempo para mais nada depois disto.
        let saida = cx.on_app_quit(|janela, cx| {
            janela.guardar_ao_sair(cx);
            let _ = gravar_preferencias();
            async {}
        });
        let sem_foco = cx.on_focus_lost(window, Self::recuperar_foco);
        let guardada = Guardada::nova(pedidos.is_some(), em_uso(cx).restaurar_abas);
        let mut janela = Self {
            abas: vec![Aba::nova(1, window, cx)],
            ativa: 0,
            nas_visoes: false,
            focos: Focos::novos(cx),
            rolagem_das_abas: ScrollHandle::new(),
            perfil: Perfil::abrir(),
            titulo: String::new(),
            abrindo: Vec::new(),
            escolhendo: false,
            guardada,
            vigias: Vigias::novas(window, cx),
            roda: 0.,
            atualizacao: Atualizacao::default(),
            exportando: None,
            a_instalar: None,
            _assinaturas: [aparencia, ativacao, saida, sem_foco],
        };
        janela.ativar(0, window, cx);
        janela.restaurar(arquivos, window, cx);
        janela.guardar_sempre(window, cx);
        if preferencias == Leitura::Invalida {
            // A janela ainda está sendo criada, e as notificações dependem dela.
            window.defer(cx, |window, cx| {
                let aviso = Notification::warning(t!("preferencias.invalidas")).autohide(false);
                window.push_notification(aviso, cx);
            });
        }
        if let Some(pedidos) = pedidos {
            cx.spawn_in(window, async move |janela, cx| {
                while let Ok(caminhos) = pedidos.recv().await {
                    let atendido = janela.update_in(cx, |janela, window, cx| {
                        window.activate_window();
                        janela.abrir(caminhos, window, cx);
                    });
                    if atendido.is_err() {
                        return;
                    }
                }
            })
            .detach();
        }
        janela
    }

    fn documento(&self) -> &Entity<Documento> {
        &self.abas[self.ativa].documento
    }

    fn atualizar_titulo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let titulo = format!("{} - openJSONeditor", nome_na_aba(self.documento().read(cx)));
        if titulo != self.titulo {
            window.set_window_title(&titulo);
            self.titulo = titulo;
        }
        // As abas também mostram os nomes.
        cx.notify();
    }

    fn ativar(&mut self, indice: usize, window: &mut Window, cx: &mut Context<Self>) {
        if indice != self.ativa {
            let anterior = self.abas.get(self.ativa).map(|aba| aba.visoes.clone());
            if let Some(anterior) = anterior {
                anterior.update(cx, |visoes, cx| visoes.tirar_aviso(window, cx));
            }
        }
        self.ativa = indice;
        self.rolagem_das_abas.scroll_to_item(indice);
        let texto = self.documento().read(cx).texto().clone();
        texto.update(cx, |texto, cx| texto.focus(window, cx));
        self.atualizar_titulo(window, cx);
    }

    fn ativar_documento(
        &mut self,
        documento: &Entity<Documento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let indice = self.abas.iter().position(|aba| aba.documento == *documento);
        if let Some(indice) = indice.filter(|&indice| indice != self.ativa) {
            self.ativar(indice, window, cx);
        }
    }

    /// Abre a busca do último painel usado. Sem Diagrama, é sempre a do Texto.
    fn buscar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visoes = self.visoes().clone();
        // O gpui só avisa a mudança de foco em janela ativa.
        let nas_visoes = visoes.read(cx).foco_em_um_painel(window, cx)
            || self.nas_visoes && !self.foco_da_area(Area::Texto, cx).contains_focused(window, cx);
        if nas_visoes && visoes.update(cx, |visoes, cx| visoes.abrir_busca(window, cx)) {
            return;
        }
        self.buscar_no_texto(false, window, cx);
    }

    fn buscar_no_texto(&self, substituindo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let busca = self.abas[self.ativa].busca_do_texto.clone();
        busca.update(cx, |busca, cx| busca.abrir(substituindo, window, cx));
    }

    /// Ativa a aba que está `passo` posições adiante, em ciclo.
    fn percorrer(&mut self, passo: isize, window: &mut Window, cx: &mut Context<Self>) {
        let total = self.abas.len() as isize;
        let indice = (self.ativa as isize + passo).rem_euclid(total);
        self.ativar(indice as usize, window, cx);
    }

    /// Põe a aba no fim, ou no lugar da ativa se ela é um Documento novo e intocado.
    fn mostrar(&mut self, aba: Aba, window: &mut Window, cx: &mut Context<Self>) {
        let atual = self.documento().read(cx);
        let indice = if atual.caminho().is_none() && !atual.alterado() {
            self.abas[self.ativa] = aba;
            self.ativa
        } else {
            self.abas.push(aba);
            self.abas.len() - 1
        };
        self.ativar(indice, window, cx);
    }

    fn criar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let aba = Aba::nova(self.numero_livre(cx), window, cx);
        self.abas.push(aba);
        self.ativar(self.abas.len() - 1, window, cx);
    }

    /// Menor número que nenhum Documento sem arquivo usa.
    fn numero_livre(&self, cx: &App) -> usize {
        let em_uso: Vec<usize> =
            self.abas.iter().filter_map(|aba| aba.documento.read(cx).numero()).collect();
        (1..).find(|numero| !em_uso.contains(numero)).unwrap_or(1)
    }

    /// Tira a aba do Documento, sem perguntar.
    fn remover(
        &mut self,
        documento: &Entity<Documento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(indice) = self.abas.iter().position(|aba| aba.documento == *documento) else {
            return;
        };
        self.guardar_antes_de_fechar_aba(cx);
        let aba = self.abas.remove(indice);
        aba.visoes.update(cx, |visoes, cx| visoes.tirar_aviso(window, cx));
        self.apagar_rascunho(&aba.documento, cx);
        if self.abas.is_empty() {
            self.abas.push(Aba::nova(1, window, cx));
        }
        // Fechar uma aba que não é a ativa não muda o que está na tela.
        if indice < self.ativa {
            self.ativa -= 1;
        }
        self.ativar(self.ativa.min(self.abas.len() - 1), window, cx);
    }

    /// O que a janela está fazendo em segundo plano, se demora.
    fn andamento(&self) -> Option<SharedString> {
        if self.guardada.fechando() {
            return Some(t!("sessao.guardando").into());
        }
        if self.guardada.restaurando() {
            return Some(t!("sessao.restaurando").into());
        }
        self.abrindo.last().map(|nome| t!("arquivo.abrindo", nome = nome).into())
    }

    fn menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let janela = cx.weak_entity();
        let recentes = self.perfil.recentes().arquivos().to_vec();
        let validacao = self.abas[self.ativa].validacao.clone();
        Button::new("menu")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Menu))
            .label(t!("menu.nome"))
            .track_focus(&self.focos.botao_do_menu)
            // Quem abre é o `dropdown_menu`. Isto só declara a ação ao leitor de tela.
            .on_click(|_, _, _| {})
            .dropdown_menu(move |menu, window, cx| {
                // As ações do menu valem para o Documento, mesmo com o foco no próprio menu.
                let Some(foco) = janela.upgrade().map(|j| j.read(cx).foco_do_ultimo_painel(cx))
                else {
                    return menu;
                };
                let (janela, recentes, validacao, foco_dos_recentes) =
                    (janela.clone(), recentes.clone(), validacao.clone(), foco.clone());
                menu.accessibility_label(t!("menu.nome"))
                    .action_context(foco.clone())
                    .menu(t!("menu.nova"), Box::new(Nova))
                    .menu(t!("menu.abrir"), Box::new(Abrir))
                    .submenu(t!("menu.recentes"), window, cx, move |menu, _, _| {
                        if recentes.is_empty() {
                            return menu.label(t!("menu.sem_recentes"));
                        }
                        let itens = recentes.iter().map(|caminho| {
                            let (janela, caminho) = (janela.clone(), caminho.clone());
                            PopupMenuItem::new(caminho.display().to_string()).on_click(
                                move |_, window, cx| {
                                    let caminhos = vec![caminho.clone()];
                                    let _ = janela.update(cx, |janela, cx| {
                                        janela.abrir(caminhos, window, cx);
                                    });
                                },
                            )
                        });
                        itens
                            .fold(menu.max_w(px(640.)), |menu, item| menu.item(item))
                            .action_context(foco_dos_recentes.clone())
                            .separator()
                            .menu(t!("menu.limpar_recentes"), Box::new(LimparRecentes))
                    })
                    .separator()
                    .menu(t!("menu.salvar"), Box::new(Salvar))
                    .menu(t!("menu.salvar_como"), Box::new(SalvarComo))
                    .menu(t!("menu.salvar_tudo"), Box::new(SalvarTudo))
                    .separator()
                    .menu(t!("menu.exportar"), Box::new(ExportarImagem))
                    .submenu(t!("esquema.nome"), window, cx, move |menu, _, cx| {
                        menu_do_esquema(menu, &validacao, cx)
                    })
                    .separator()
                    .menu(t!("menu.fechar_aba"), Box::new(FecharAba))
                    .separator()
                    .menu(t!("menu.configuracoes"), Box::new(Configurar))
                    .separator()
                    .menu(t!("atalhos.titulo"), Box::new(MostrarAtalhos))
                    .menu(t!("menu.sobre"), Box::new(Sobre))
            })
    }

    fn area_do_texto(&self, cx: &Context<Self>) -> Div {
        let janela = cx.weak_entity();
        // Antes do editor, que rolaria o Texto com a mesma roda.
        let roda = canvas(
            |area, window, _| window.insert_hitbox(area, HitboxBehavior::Normal),
            move |_, area, window, _| {
                window.on_mouse_event(move |evento: &ScrollEvent, fase, window, cx| {
                    if fase.capture() && evento.modifiers.control && area.is_hovered(window) {
                        cx.stop_propagation();
                        let _ = janela.update(cx, |janela, cx| {
                            janela.rolar_letra(evento.delta, window, cx);
                        });
                    }
                });
            },
        );
        div()
            .key_context(NO_TEXTO)
            .relative()
            .size_full()
            .on_action(cx.listener(|janela, _: &AumentarLetra, window, cx| {
                janela.mudar_letra(Some(1), window, cx);
            }))
            .on_action(cx.listener(|janela, _: &DiminuirLetra, window, cx| {
                janela.mudar_letra(Some(-1), window, cx);
            }))
            .on_action(cx.listener(|janela, _: &LetraPadrao, window, cx| {
                janela.mudar_letra(None, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &ShowContextMenu, window, cx| {
                janela.menu_do_texto(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &Replace, window, cx| {
                janela.buscar_no_texto(true, window, cx);
            }))
            .flex()
            .flex_col()
            .child(self.abas[self.ativa].busca_do_texto.clone())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .capture_action(cx.listener(|janela, tecla: &Enter, window, cx| {
                        let documento = janela.documento().clone();
                        let quebrou = !tecla.secondary
                            && documento
                                .update(cx, |documento, cx| documento.quebrar_linha(window, cx));
                        if quebrou {
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        Editor::new(self.documento().read(cx).texto())
                            .size_full()
                            .bordered(false)
                            .aria_label(t!("texto.nome")),
                    ),
            )
            .child(roda.absolute().inset_0())
    }

    /// Abre junto ao cursor o menu que o editor só mostra com o botão direito.
    fn menu_do_texto(&self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.documento().read(cx).texto().clone();
        if !texto.focus_handle(cx).is_focused(window) {
            return;
        }
        let texto = texto.read(cx);
        let cursor = texto.cursor();
        let lugar = texto
            .range_to_bounds(&(cursor..cursor))
            .map_or(texto.input_bounds().origin, |cursor| cursor.bottom_left());
        let menu = default_context_menu(NativeMenu::new(), texto.context_menu_capabilities());
        menu.show(lugar, window, cx);
    }

    /// Ligam e desligam cada Visão. A única ligada não pode ser desligada.
    fn botoes_das_visoes(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let visoes = self.visoes().read(cx);
        let sem_visoes = self.documento().read(cx).diagrama_desligado().is_some();
        let botao = |id, visao, nome: SharedString| {
            let ligada = visoes.ligada(visao);
            let unica = visoes.e_a_unica(visao);
            let dica = match (unica, ligada) {
                (true, _) => t!("visoes.unica"),
                (_, true) => t!("visoes.desligar", nome = nome),
                (_, false) => t!("visoes.ligar", nome = nome),
            };
            let visoes = self.visoes().clone();
            Button::new(id)
                .ghost()
                .small()
                .label(nome)
                .toggled(ligada)
                .selected(ligada)
                .disabled(unica || sem_visoes)
                .tooltip(dica.to_string())
                .on_click(move |_, window, cx| {
                    visoes.update(cx, |visoes, cx| visoes.alternar_visao(visao, window, cx));
                })
        };
        div()
            .id("visoes")
            .role(Role::Group)
            .aria_label(t!("visoes.nome"))
            .flex()
            .gap_1()
            .child(botao("ligar-diagrama", Visao::Diagrama, t!("diagrama.nome").into()))
            .child(botao("ligar-arvore", Visao::Arvore, t!("arvore.nome").into()))
            .child(botao("ligar-tabela", Visao::Tabela, t!("tabela.nome").into()))
    }

    fn barra_de_abas(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let abas = self.abas.iter().enumerate().map(|(indice, aba)| {
            let documento = aba.documento.read(cx);
            let nome = documento.nome();
            let mut descricao = match documento.no_disco() {
                NoDisco::Ausente => t!("abas.ausente", nome = nome).to_string(),
                _ => nome.clone(),
            };
            if documento.alterado() {
                descricao = t!("abas.alterada", nome = descricao).to_string();
            }
            let caminho = documento.caminho().map(|caminho| caminho.display().to_string());
            let fechar = Button::new(("fechar-aba", indice))
                .ghost()
                .xsmall()
                .icon(Icon::new(IconName::Close))
                .accessibility_label(t!("abas.fechar", nome = nome))
                .on_click(cx.listener({
                    let documento = aba.documento.clone();
                    move |janela, _, window, cx| {
                        // O clique não chega à aba, que seria ativada.
                        cx.stop_propagation();
                        janela.fechar_aba(documento.clone(), window, cx);
                    }
                }));
            Tab::new()
                .label(nome_na_aba(documento))
                .aria_label(descricao)
                .suffix(div().pr_1().child(fechar))
                .when_some(caminho, |aba, caminho| {
                    aba.tooltip(move |window, cx| Tooltip::new(caminho.clone()).build(window, cx))
                })
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener({
                        let documento = aba.documento.clone();
                        move |janela, _, window, cx| {
                            janela.fechar_aba(documento.clone(), window, cx);
                        }
                    }),
                )
        });
        TabBar::new("abas")
            .track_scroll(&self.rolagem_das_abas)
            .max_width(LARGURA_DA_ABA)
            .selected_index(self.ativa)
            .children(abas)
            .on_click(cx.listener(|janela, &indice: &usize, window, cx| {
                // A aba pode ter sido fechada pelo mesmo clique.
                if indice < janela.abas.len() {
                    janela.ativar(indice, window, cx);
                }
            }))
            .suffix(
                Button::new("nova-aba")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Plus))
                    .accessibility_label(t!("menu.nova"))
                    .tooltip(t!("menu.nova"))
                    .on_click(cx.listener(|janela, _, window, cx| janela.criar(window, cx))),
            )
    }
}

pub fn nome_de(caminho: &Path) -> String {
    caminho.file_name().unwrap_or(caminho.as_os_str()).to_string_lossy().into_owned()
}

impl Render for Janela {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let aba = &self.abas[self.ativa];
        let menu = div()
            .flex()
            .p_1()
            .items_center()
            .gap_2()
            .child(self.menu(cx))
            .children(self.andamento().map(|mensagem| LiveRegion::new("andamento", mensagem)))
            .child(div().flex_1())
            .child(self.botoes_das_visoes(cx));
        let faixa = self.faixa_do_disco(cx).map(|faixa| div().child(faixa));
        let lista = aba.violacoes.read(cx).aberta().then(|| div().child(aba.violacoes.clone()));
        let estado = div()
            .flex()
            .child(div().flex_1().min_w_0().child(aba.barra_de_estado.clone()))
            .children(self.andamento_da_exportacao(cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|janela, _: &Nova, window, cx| janela.criar(window, cx)))
            .on_action(cx.listener(|janela, _: &Abrir, window, cx| {
                janela.escolher_arquivos(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &Salvar, window, cx| {
                janela.salvar(janela.documento().clone(), None, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &SalvarComo, window, cx| {
                janela.salvar_como(janela.documento().clone(), None, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &SalvarTudo, window, cx| {
                janela.salvar_tudo(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &ExportarImagem, window, cx| {
                janela.abrir_exportacao(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &FecharAba, window, cx| {
                janela.fechar_aba(janela.documento().clone(), window, cx);
            }))
            .on_action(cx.listener(|janela, _: &ProximaAba, window, cx| {
                janela.percorrer(1, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &AbaAnterior, window, cx| {
                janela.percorrer(-1, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &LimparRecentes, _, cx| {
                janela.limpar_recentes(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|janela, _: &Configurar, window, cx| {
                janela.configurar(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &Buscar, window, cx| janela.buscar(window, cx)))
            .on_action(cx.listener(|janela, _: &ProximaArea, window, cx| {
                janela.percorrer_areas(true, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &AreaAnterior, window, cx| {
                janela.percorrer_areas(false, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &AbrirMenu, window, cx| {
                janela.abrir_menu(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &MostrarAtalhos, window, cx| {
                janela.mostrar_atalhos(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &Corrigir, window, cx| {
                janela.documento().clone().update(cx, |documento, cx| {
                    documento.corrigir(window, cx);
                });
            }))
            .on_action(cx.listener(|janela, _: &Sobre, window, cx| {
                janela.mostrar_sobre(window, cx);
            }))
            .on_drop(cx.listener(|janela, soltos: &ExternalPaths, window, cx| {
                janela.abrir(soltos.paths().to_vec(), window, cx);
            }))
            .child(self.com_foco(Area::Menu, menu, window, cx))
            .child(self.com_foco(Area::Abas, div().child(self.barra_de_abas(cx)), window, cx))
            .children(faixa.map(|faixa| self.com_foco(Area::Faixa, faixa, window, cx)))
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("paineis")
                        .child(resizable_panel().child(self.com_foco(
                            Area::Texto,
                            self.area_do_texto(cx),
                            window,
                            cx,
                        )))
                        .child(resizable_panel().child(aba.visoes.clone())),
                ),
            )
            .children(lista.map(|lista| self.com_foco(Area::Violacoes, lista, window, cx)))
            .child(self.com_foco(Area::Estado, estado, window, cx))
    }
}
