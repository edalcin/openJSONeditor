//! Janela principal: o Documento aberto, o menu e as ações de arquivo.

use crate::{
    barra_de_estado::BarraDeEstado,
    diagrama::VisaoDoDiagrama,
    documento::{Documento, Origem},
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _, Theme, WindowExt as _,
        button::{Button, ButtonVariants as _},
        dialog::DialogFooter,
        input::{Editor, EditorState},
        live_region::LiveRegion,
        menu::DropdownMenu as _,
        notification::Notification,
        resizable::{h_resizable, resizable_panel},
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::arquivo::{self, FalhaAoAbrir, FalhaAoGravar, Lido, Motivo};
use rust_i18n::t;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

actions!(janela, [Abrir, Salvar, SalvarComo]);

/// Conteúdo de um Documento novo.
const DOCUMENTO_NOVO: &str = "{}";

/// A partir daqui, em bytes, o Texto fica sem cores: a árvore de sintaxe ocuparia gigabytes.
const TAMANHO_SEM_CORES: usize = 50 * 1024 * 1024;

/// O que fazer na janela depois de uma pergunta ou de uma gravação.
type Acao = Box<dyn FnOnce(&mut Janela, &mut Window, &mut Context<Janela>)>;

/// Teclas válidas em toda a janela.
pub fn instalar_teclas(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", Abrir, None),
        KeyBinding::new("ctrl-s", Salvar, None),
        KeyBinding::new("ctrl-shift-s", SalvarComo, None),
    ]);
}

/// Um Documento e as partes da janela que o mostram.
struct Painel {
    documento: Entity<Documento>,
    diagrama: Entity<VisaoDoDiagrama>,
    barra_de_estado: Entity<BarraDeEstado>,
    _mudancas: Subscription,
}

impl Painel {
    fn novo(
        lido: Lido,
        caminho: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        let sem_cores = lido.texto.len() > TAMANHO_SEM_CORES;
        let texto = cx.new(|cx| {
            // A dobra de código estoura o quadro com 5 MB (ADR 0001).
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .folding(false)
                .soft_wrap(false)
                .default_value(lido.texto)
        });
        texto.update(cx, |texto, cx| {
            if sem_cores {
                texto.set_highlighter_factory(Rc::new(|_| None), cx);
            }
            texto.focus(window, cx);
        });
        let origem = Origem { caminho, codificacao: lido.codificacao };
        let documento = cx.new(|cx| Documento::novo(texto, origem, cx));
        let mudancas = cx.observe_in(&documento, window, |janela, _, window, cx| {
            janela.atualizar_titulo(window, cx);
        });
        Self {
            diagrama: cx.new(|cx| VisaoDoDiagrama::nova(documento.clone(), window, cx)),
            barra_de_estado: cx.new(|cx| BarraDeEstado::nova(documento.clone(), cx)),
            documento,
            _mudancas: mudancas,
        }
    }
}

pub struct Janela {
    painel: Painel,
    titulo: String,
    /// Nome do arquivo que está sendo aberto.
    abrindo: Option<String>,
    _aparencia: Subscription,
}

impl Janela {
    /// Abre com o arquivo dado ou, sem ele, com um Documento novo.
    pub fn nova(arquivo: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let aparencia = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
        });
        let janela = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            janela.update(cx, |janela, cx| janela.pode_fechar(window, cx)).unwrap_or(true)
        });
        let novo = Lido { texto: DOCUMENTO_NOVO.into(), codificacao: Default::default() };
        let mut janela = Self {
            painel: Painel::novo(novo, None, window, cx),
            titulo: String::new(),
            abrindo: None,
            _aparencia: aparencia,
        };
        janela.atualizar_titulo(window, cx);
        if let Some(arquivo) = arquivo {
            janela.abrir(arquivo, window, cx);
        }
        janela
    }

    fn documento(&self) -> &Entity<Documento> {
        &self.painel.documento
    }

    fn atualizar_titulo(&mut self, window: &mut Window, cx: &App) {
        let documento = self.documento().read(cx);
        let marca = if documento.alterado() { "*" } else { "" };
        let titulo = format!("{marca}{} - openJSONeditor", documento.nome());
        if titulo != self.titulo {
            window.set_window_title(&titulo);
            self.titulo = titulo;
        }
    }

    fn escolher_arquivo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let escolha = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |janela, cx| {
            let Ok(Ok(Some(caminhos))) = escolha.await else { return };
            let Some(caminho) = caminhos.into_iter().next() else { return };
            let _ = janela.update_in(cx, |janela, window, cx| janela.abrir(caminho, window, cx));
        })
        .detach();
    }

    /// Troca o Documento da janela pelo do arquivo.
    fn abrir(&mut self, caminho: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.abrindo = Some(nome_de(&caminho));
        cx.notify();
        let leitura = cx.background_spawn({
            let caminho = caminho.clone();
            async move { arquivo::ler(&caminho) }
        });
        cx.spawn_in(window, async move |janela, cx| {
            let leitura = leitura.await;
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.abrindo = None;
                cx.notify();
                match leitura {
                    Ok(lido) => {
                        let mostrar: Acao = Box::new(move |janela, window, cx| {
                            janela.painel = Painel::novo(lido, Some(caminho), window, cx);
                            janela.atualizar_titulo(window, cx);
                            cx.notify();
                        });
                        janela.resolver_alteracoes(mostrar, window, cx);
                    }
                    Err(falha) => {
                        let titulo = t!("arquivo.nao_abriu", nome = nome_de(&caminho));
                        let fechar = Botao::novo(t!("dialogo.fechar"), None).principal();
                        let motivo = motivo_de_nao_abrir(falha);
                        janela.perguntar(titulo.into(), motivo, vec![fechar], window, cx);
                    }
                }
            });
        })
        .detach();
    }

    /// Grava o Documento. `depois` só acontece com a gravação confirmada.
    fn salvar(&mut self, depois: Option<Acao>, window: &mut Window, cx: &mut Context<Self>) {
        match self.documento().read(cx).caminho().map(Path::to_owned) {
            Some(caminho) => self.gravar(caminho, depois, window, cx),
            None => self.salvar_como(depois, window, cx),
        }
    }

    fn salvar_como(&mut self, depois: Option<Acao>, window: &mut Window, cx: &mut Context<Self>) {
        let documento = self.documento().read(cx);
        // Sem pasta, o Windows abre na última usada.
        let (pasta, nome) = match documento.caminho() {
            Some(caminho) => (caminho.parent().unwrap_or(Path::new("")), documento.nome()),
            None => (Path::new(""), format!("{}.json", documento.nome())),
        };
        let escolha = cx.prompt_for_new_path(pasta, Some(&nome));
        cx.spawn_in(window, async move |janela, cx| {
            let Ok(Ok(Some(caminho))) = escolha.await else { return };
            let _ = janela
                .update_in(cx, |janela, window, cx| janela.gravar(caminho, depois, window, cx));
        })
        .detach();
    }

    fn gravar(
        &mut self,
        caminho: PathBuf,
        depois: Option<Acao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let documento = self.documento().clone();
        let gravacao = documento.update(cx, |documento, cx| documento.gravar(caminho.clone(), cx));
        cx.spawn_in(window, async move |janela, cx| {
            let gravacao = gravacao.await;
            let _ = janela.update_in(cx, |janela, window, cx| match gravacao {
                Ok(()) => {
                    if documento.read(cx).vazio(cx) {
                        let aviso = Notification::warning(t!("arquivo.salvo_vazio"));
                        window.push_notification(aviso, cx);
                    }
                    if let Some(depois) = depois {
                        depois(janela, window, cx);
                    }
                }
                Err(falha) => janela.explicar_falha(&caminho, falha, depois, window, cx),
            });
        })
        .detach();
    }

    fn explicar_falha(
        &mut self,
        caminho: &Path,
        falha: FalhaAoGravar,
        depois: Option<Acao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut motivo = motivo_do_acesso(falha.motivo).to_string();
        if let Some(copia) = falha.recuperado {
            motivo.push(' ');
            motivo.push_str(&t!("arquivo.copia_guardada", caminho = copia.display()));
        }
        let salvar_como: Acao =
            Box::new(|janela, window, cx| janela.salvar_como(depois, window, cx));
        let botoes = vec![
            Botao::novo(t!("dialogo.cancelar"), None),
            Botao::novo(t!("menu.salvar_como"), Some(salvar_como)).principal(),
        ];
        let titulo = t!("arquivo.nao_salvou", nome = nome_de(caminho));
        self.perguntar(titulo.into(), motivo.into(), botoes, window, cx);
    }

    /// Segue para `depois`, perguntando antes o que fazer com alterações não salvas.
    fn resolver_alteracoes(&mut self, depois: Acao, window: &mut Window, cx: &mut Context<Self>) {
        let documento = self.documento().read(cx);
        if !documento.alterado() {
            return depois(self, window, cx);
        }
        let titulo = t!("arquivo.salvar_antes", nome = documento.nome());
        // Só um dos dois botões chega a usá-la.
        let depois = Rc::new(RefCell::new(Some(depois)));
        let descartar: Acao = Box::new({
            let depois = depois.clone();
            move |janela, window, cx| {
                if let Some(depois) = depois.take() {
                    depois(janela, window, cx);
                }
            }
        });
        let salvar: Acao =
            Box::new(move |janela, window, cx| janela.salvar(depois.take(), window, cx));
        let botoes = vec![
            Botao::novo(t!("dialogo.cancelar"), None),
            Botao::novo(t!("dialogo.descartar"), Some(descartar)),
            Botao::novo(t!("menu.salvar"), Some(salvar)).principal(),
        ];
        let explicacao = t!("arquivo.alteracoes_se_perdem").into();
        self.perguntar(titulo.into(), explicacao, botoes, window, cx);
    }

    fn pode_fechar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.documento().read(cx).alterado() {
            return true;
        }
        // O diálogo aberto precisa de uma resposta antes.
        if !window.has_active_dialog(cx) {
            let fechar: Acao = Box::new(|_, window, _| window.remove_window());
            self.resolver_alteracoes(fechar, window, cx);
        }
        false
    }

    fn perguntar(
        &self,
        titulo: SharedString,
        descricao: SharedString,
        botoes: Vec<Botao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let janela = cx.weak_entity();
        let botoes = Rc::new(botoes);
        window.open_alert_dialog(cx, move |dialogo, _, _| {
            let rodape = botoes.iter().enumerate().map(|(indice, botao)| {
                let janela = janela.clone();
                let acao = botao.acao.clone();
                Button::new(("resposta", indice))
                    .label(botao.nome.clone())
                    .when(botao.principal, |botao| botao.primary())
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        if let Some(acao) = acao.take() {
                            let _ = janela.update(cx, |janela, cx| acao(janela, window, cx));
                        }
                    })
            });
            dialogo
                .title(titulo.clone())
                .description(descricao.clone())
                .footer(DialogFooter::new().children(rodape))
        });
    }

    fn menu(&self, cx: &App) -> impl IntoElement + use<> {
        // As ações do menu valem para o Documento, mesmo com o foco no próprio menu.
        let foco = self.documento().read(cx).texto().focus_handle(cx);
        Button::new("menu")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Menu))
            .label(t!("menu.nome"))
            .dropdown_menu(move |menu, _, _| {
                menu.action_context(foco.clone())
                    .menu(t!("menu.abrir"), Box::new(Abrir))
                    .separator()
                    .menu(t!("menu.salvar"), Box::new(Salvar))
                    .menu(t!("menu.salvar_como"), Box::new(SalvarComo))
            })
    }
}

/// Botão de um diálogo. Sem ação, ele só fecha.
struct Botao {
    nome: SharedString,
    acao: Rc<RefCell<Option<Acao>>>,
    principal: bool,
}

impl Botao {
    fn novo(nome: impl Into<SharedString>, acao: Option<Acao>) -> Self {
        Self { nome: nome.into(), acao: Rc::new(RefCell::new(acao)), principal: false }
    }

    fn principal(self) -> Self {
        Self { principal: true, ..self }
    }
}

pub fn nome_de(caminho: &Path) -> String {
    caminho.file_name().unwrap_or(caminho.as_os_str()).to_string_lossy().into_owned()
}

fn motivo_de_nao_abrir(falha: FalhaAoAbrir) -> SharedString {
    match falha {
        FalhaAoAbrir::GrandeDemais => t!("arquivo.grande_demais").into(),
        FalhaAoAbrir::OutraCodificacao => t!("arquivo.outra_codificacao").into(),
        FalhaAoAbrir::Acesso(motivo) => motivo_do_acesso(motivo),
    }
}

fn motivo_do_acesso(motivo: Motivo) -> SharedString {
    match motivo {
        Motivo::SomenteLeitura => t!("arquivo.somente_leitura"),
        Motivo::SemPermissao => t!("arquivo.sem_permissao"),
        Motivo::EmUso => t!("arquivo.em_uso"),
        Motivo::NaoEncontrado => t!("arquivo.nao_encontrado"),
        Motivo::DiscoCheio => t!("arquivo.disco_cheio"),
        Motivo::Outro(Some(codigo)) => t!("arquivo.outro_motivo", codigo = codigo),
        Motivo::Outro(None) => t!("arquivo.motivo_desconhecido"),
    }
    .into()
}

impl Render for Janela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let texto = self.documento().read(cx).texto();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|janela, _: &Abrir, window, cx| {
                janela.escolher_arquivo(window, cx);
            }))
            .on_action(cx.listener(|janela, _: &Salvar, window, cx| {
                janela.salvar(None, window, cx);
            }))
            .on_action(cx.listener(|janela, _: &SalvarComo, window, cx| {
                janela.salvar_como(None, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .p_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .items_center()
                    .gap_2()
                    .child(self.menu(cx))
                    .children(self.abrindo.as_ref().map(|nome| {
                        LiveRegion::new("abrindo", t!("arquivo.abrindo", nome = nome))
                    })),
            )
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("paineis")
                        .child(
                            resizable_panel().child(
                                Editor::new(texto)
                                    .size_full()
                                    .bordered(false)
                                    .aria_label(t!("texto.nome")),
                            ),
                        )
                        .child(resizable_panel().child(self.painel.diagrama.clone())),
                ),
            )
            .child(self.painel.barra_de_estado.clone())
    }
}
