//! As Visões de um Documento: o Diagrama e a Árvore, lado a lado, com a Seleção, a edição, o menu e
//! a busca que elas compartilham.

mod acoes;
mod arvore;
mod busca;
mod campos;
mod desenho;
mod diagrama;
mod edicao;
mod selecao;

use crate::{
    contorno::com_contorno,
    documento::{DiagramaTrocado, Documento},
    preferencias::em_uso,
};
use acoes::{Menu, OQue, Sentido};
use arvore::VisaoEmArvore;
use busca::Busca;
use campos::PainelDeCampos;
use diagrama::{Arraste, Revelar, Vista, ZOOM_MAXIMO, ZOOM_MINIMO};
use edicao::Edicao;
use gpui_kit::{
    component::{
        input::{Redo, Undo},
        menu::ShowContextMenu,
        resizable::{ResizableState, h_resizable, resizable_panel},
    },
    *,
};
use openjsoneditor_core::{perfil::Arranjo, selecao::Direcao};
use std::path::PathBuf;

actions!(
    visoes,
    [
        AumentarZoom,
        DiminuirZoom,
        ZoomPadrao,
        EnquadrarTudo,
        MoverParaCima,
        MoverParaBaixo,
        MoverParaEsquerda,
        MoverParaDireita,
        Alternar,
        Entrar,
        EditarChave,
        Inserir,
        SubirCampo,
        DescerCampo,
        Copiar,
        Apagar,
        Subir
    ]
);

/// Contexto dos botões que aparecem sobre uma Visão.
const BOTOES: &str = "BotoesDasVisoes";
/// Diferença na divisória, em parte da largura, que não vale a pena refazer.
const DIVISORIA_IGUAL: f64 = 0.005;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visao {
    Diagrama,
    Arvore,
}

impl Visao {
    /// Contexto das teclas da Visão.
    fn contexto(self) -> &'static str {
        match self {
            Self::Diagrama => "Diagrama",
            Self::Arvore => "Arvore",
        }
    }

    /// Menu aberto sobre a Visão, de contexto ou da barra.
    fn menu(self) -> &'static str {
        match self {
            Self::Diagrama => "Diagrama > PopupMenu",
            Self::Arvore => "Arvore > PopupMenu",
        }
    }

    pub fn outra(self) -> Self {
        match self {
            Self::Diagrama => Self::Arvore,
            Self::Arvore => Self::Diagrama,
        }
    }
}

/// Teclas das Visões, válidas quando uma delas tem o foco.
pub fn instalar_teclas(cx: &mut App) {
    let do_diagrama = Some(Visao::Diagrama.contexto());
    cx.bind_keys([
        KeyBinding::new("ctrl-+", AumentarZoom, do_diagrama),
        KeyBinding::new("ctrl-shift-+", AumentarZoom, do_diagrama),
        KeyBinding::new("ctrl-=", AumentarZoom, do_diagrama),
        KeyBinding::new("ctrl--", DiminuirZoom, do_diagrama),
        KeyBinding::new("ctrl-0", ZoomPadrao, do_diagrama),
        KeyBinding::new("ctrl-9", EnquadrarTudo, do_diagrama),
    ]);
    for visao in [Visao::Diagrama, Visao::Arvore] {
        let contexto = Some(visao.contexto());
        cx.bind_keys([
            KeyBinding::new("up", MoverParaCima, contexto),
            KeyBinding::new("down", MoverParaBaixo, contexto),
            KeyBinding::new("left", MoverParaEsquerda, contexto),
            KeyBinding::new("right", MoverParaDireita, contexto),
            KeyBinding::new("space", Alternar, contexto),
            KeyBinding::new("enter", Entrar, contexto),
            KeyBinding::new("f2", EditarChave, contexto),
            KeyBinding::new("insert", Inserir, contexto),
            KeyBinding::new("alt-up", SubirCampo, contexto),
            KeyBinding::new("alt-down", DescerCampo, contexto),
            KeyBinding::new("ctrl-c", Copiar, contexto),
            // O menu mostra a última tecla de cada ação.
            KeyBinding::new("backspace", Apagar, contexto),
            KeyBinding::new("delete", Apagar, contexto),
            KeyBinding::new("escape", Subir, contexto),
            KeyBinding::new("ctrl-z", Undo, contexto),
            KeyBinding::new("ctrl-y", Redo, contexto),
        ]);
    }
    // Em um botão com foco, estas teclas são dele.
    cx.bind_keys(["enter", "space"].map(|tecla| KeyBinding::new(tecla, NoAction, Some(BOTOES))));
    // Com um menu aberto, as teclas que ele não usa não podem agir na Visão, por trás dele.
    let caladas = [
        "ctrl-+",
        "ctrl-shift-+",
        "ctrl-=",
        "ctrl--",
        "ctrl-0",
        "ctrl-9",
        "space",
        "f2",
        "insert",
        "alt-up",
        "alt-down",
        "ctrl-c",
        "backspace",
        "delete",
        "ctrl-z",
        "ctrl-y",
        "ctrl-shift-z",
    ];
    for menu in [Visao::Diagrama.menu(), Visao::Arvore.menu()] {
        cx.bind_keys(caladas.map(|tecla| KeyBinding::new(tecla, NoAction, Some(menu))));
    }
}

/// O menu do GPUI Kit repassa `←` e `→` quando o item não tem submenu.
fn com_menu_aberto(window: &Window) -> bool {
    window.context_stack().iter().any(|contexto| contexto.contains("PopupMenu"))
}

pub struct Visoes {
    documento: Entity<Documento>,
    arranjo: Arranjo,
    /// O arranjo que o perfil já tem, e de qual arquivo.
    lembrado: (Option<PathBuf>, Arranjo),
    divisoria: Entity<ResizableState>,
    /// A divisória ainda não está onde o arranjo diz.
    a_dividir: bool,
    /// A última Visão com foco. As ações e a edição são dela.
    com_foco: Visao,
    arvore: VisaoEmArvore,
    /// Ausente até o primeiro Diagrama aparecer.
    vista: Option<Vista>,
    /// A vista veio da última sessão, e o primeiro Diagrama não pode movê-la.
    vista_restaurada: bool,
    /// Onde o Diagrama foi desenhado na janela.
    area: Bounds<Pixels>,
    arraste: Option<Arraste>,
    foco: FocusHandle,
    /// Do painel inteiro, que além do Diagrama tem a busca.
    foco_do_painel: FocusHandle,
    busca: Option<Busca>,
    /// Lista de chaves aberta.
    campos: Option<PainelDeCampos>,
    /// Item do Nó que fica parado na tela ao ocultar chaves.
    ancora: Option<usize>,
    /// Chave ou valor em edição na própria Visão.
    edicao: Option<Edicao>,
    menu: Option<Menu>,
    /// Sentido de um mover pedido antes de o Diagrama acompanhar o anterior.
    a_mover: Option<Sentido>,
    /// Versão do Texto deixada pela edição cujo aviso oferece "Desfazer".
    aviso_de_perda: Option<u64>,
    /// Item do Nó com o cursor do Texto. A vista só o segue quando ele muda.
    no_do_cursor: Option<usize>,
    /// Campo com o cursor do Texto.
    marca: Option<usize>,
    /// O que levar para a vista no próximo Diagrama.
    a_revelar: Option<Revelar>,
    _assinaturas: [Subscription; 3],
}

impl Visoes {
    /// `vista` é a que outra sessão deixou, no formato de [`Self::vista`].
    pub fn novas(
        documento: Entity<Documento>,
        vista: Option<[f64; 3]>,
        arranjo: Arranjo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mudancas = cx.observe(&documento, |_, _, cx| cx.notify());
        let trocas = cx.subscribe_in(
            &documento,
            window,
            |visoes, _, troca: &DiagramaTrocado, window, cx| {
                visoes.acompanhar_edicao(troca, cx);
                visoes.acompanhar_busca(cx);
                visoes.acompanhar_campos(cx);
                visoes.acompanhar_arvore(troca, cx);
                visoes.conferir_aviso(window, cx);
                // O Nó que está sendo editado continua no mesmo lugar da tela.
                if let Some(vista) = &mut visoes.vista {
                    vista.x += troca.deslocamento.0;
                    vista.y += troca.deslocamento.1;
                }
                visoes.manter_ancora(troca, cx);
                visoes.acompanhar_cursor(troca, window, cx);
                if let Some(sentido) = visoes.a_mover.take() {
                    visoes.mover_campo(sentido, window, cx);
                }
                cx.notify();
            },
        );
        let texto = documento.read(cx).texto().clone();
        let cursor = cx.observe_in(&texto, window, |visoes, texto, window, cx| {
            // Só o que o usuário faz no Texto. Selecionar em uma Visão também move o cursor.
            if texto.focus_handle(cx).is_focused(window) {
                visoes.seguir_cursor(em_uso(cx).seguir_cursor, cx);
            }
        });
        let caminho = documento.read(cx).caminho().map(ToOwned::to_owned);
        Self {
            documento,
            arranjo,
            lembrado: (caminho, arranjo),
            divisoria: cx.new(|_| ResizableState::default()),
            a_dividir: true,
            com_foco: Visao::Diagrama,
            arvore: VisaoEmArvore::nova(cx),
            vista: vista.map(|[x, y, zoom]| Vista {
                x,
                y,
                zoom: zoom.clamp(ZOOM_MINIMO, ZOOM_MAXIMO),
            }),
            vista_restaurada: vista.is_some(),
            area: Bounds::default(),
            arraste: None,
            foco: cx.focus_handle().tab_stop(true),
            foco_do_painel: cx.focus_handle(),
            busca: None,
            campos: None,
            ancora: None,
            edicao: None,
            menu: None,
            a_mover: None,
            aviso_de_perda: None,
            no_do_cursor: None,
            marca: None,
            a_revelar: None,
            _assinaturas: [mudancas, trocas, cursor],
        }
    }

    pub fn arranjo(&self) -> Arranjo {
        self.arranjo
    }

    pub fn ligada(&self, visao: Visao) -> bool {
        match visao {
            Visao::Diagrama => self.arranjo.diagrama,
            Visao::Arvore => self.arranjo.arvore,
        }
    }

    /// Liga ou desliga a Visão. A última ligada continua.
    pub fn alternar_visao(&mut self, visao: Visao, window: &mut Window, cx: &mut Context<Self>) {
        let ligar = !self.ligada(visao);
        if !ligar && !self.ligada(visao.outra()) {
            return;
        }
        self.concluir_edicao(window, cx);
        let tinha_foco = self.foco_do_painel(visao).contains_focused(window, cx);
        match visao {
            Visao::Diagrama => self.arranjo.diagrama = ligar,
            Visao::Arvore => self.arranjo.arvore = ligar,
        }
        if ligar {
            self.a_dividir = true;
            self.divisoria = cx.new(|_| ResizableState::default());
        } else if tinha_foco {
            self.focar(window, cx);
        }
        cx.notify();
    }

    /// O arquivo e o arranjo dele, se o perfil ainda não o tem.
    pub fn arranjo_a_lembrar(&mut self, cx: &App) -> Option<(PathBuf, Arranjo)> {
        let atual = (self.documento.read(cx).caminho().map(ToOwned::to_owned), self.arranjo);
        if atual == self.lembrado {
            return None;
        }
        self.lembrado = atual.clone();
        Some((atual.0?, atual.1))
    }

    /// A Visão das ações: a última com foco ou, se ela foi desligada, a outra.
    pub fn em_uso(&self) -> Visao {
        if self.ligada(self.com_foco) { self.com_foco } else { self.com_foco.outra() }
    }

    /// Contém o foco da Visão e o de tudo o que aparece sobre ela.
    pub fn foco_do_painel(&self, visao: Visao) -> &FocusHandle {
        match visao {
            Visao::Diagrama => &self.foco_do_painel,
            Visao::Arvore => &self.arvore.foco_do_painel,
        }
    }

    pub fn foco_em_um_painel(&self, window: &Window, cx: &App) -> bool {
        [Visao::Diagrama, Visao::Arvore]
            .into_iter()
            .any(|visao| self.foco_do_painel(visao).contains_focused(window, cx))
    }

    fn foco_da_visao(&self, visao: Visao) -> &FocusHandle {
        match visao {
            Visao::Diagrama => &self.foco,
            Visao::Arvore => &self.arvore.foco,
        }
    }

    /// O da Visão das ações. Fora da tela quando o Diagrama está desligado por um limite.
    pub fn foco(&self) -> &FocusHandle {
        self.foco_da_visao(self.em_uso())
    }

    /// Leva o foco à Visão das ações.
    pub fn focar(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.foco().clone(), cx);
    }

    pub fn focar_visao(&mut self, visao: Visao, window: &mut Window, cx: &mut App) {
        self.com_foco = visao;
        self.focar(window, cx);
    }

    /// Canto superior esquerdo e zoom. Ausente se o Diagrama ainda não apareceu.
    pub fn vista(&self) -> Option<[f64; 3]> {
        self.vista.map(|vista| [vista.x, vista.y, vista.zoom])
    }

    /// Onde a Visão foi desenhada na janela.
    fn area_da_visao(&self, visao: Visao) -> Bounds<Pixels> {
        match visao {
            Visao::Diagrama => self.area,
            Visao::Arvore => self.arvore.area,
        }
    }

    /// Faz no Texto uma ação do desfazer. Durante uma edição, ela é do valor em edição.
    fn no_texto(&mut self, acao: &dyn Action, window: &mut Window, cx: &mut App) {
        if self.edicao.is_none() {
            let foco = self.documento.read(cx).texto().focus_handle(cx);
            foco.dispatch_action(acao, window, cx);
            self.a_revelar = Some(Revelar::Cursor);
        }
    }

    /// As ações que o teclado e o menu pedem em qualquer Visão.
    fn com_acoes(tela: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        tela.on_action(cx.listener(|visoes, _: &ShowContextMenu, window, cx| {
            visoes.abrir_menu_da_selecao(window, cx);
        }))
        // O histórico é um só, o do Texto.
        .on_action(cx.listener(|visoes, acao: &Undo, window, cx| {
            visoes.no_texto(acao, window, cx);
        }))
        .on_action(cx.listener(|visoes, acao: &Redo, window, cx| {
            visoes.no_texto(acao, window, cx);
        }))
        .on_action(cx.listener(|visoes, _: &MoverParaCima, window, cx| {
            visoes.seta(Direcao::Acima, window, cx);
        }))
        .on_action(cx.listener(|visoes, _: &MoverParaBaixo, window, cx| {
            visoes.seta(Direcao::Abaixo, window, cx);
        }))
        .on_action(cx.listener(|visoes, _: &MoverParaEsquerda, window, cx| {
            if !com_menu_aberto(window) {
                visoes.seta(Direcao::Fora, window, cx);
            }
        }))
        .on_action(cx.listener(|visoes, _: &MoverParaDireita, window, cx| {
            if !com_menu_aberto(window) {
                visoes.seta(Direcao::Dentro, window, cx);
            }
        }))
        .on_action(cx.listener(|visoes, _: &Alternar, window, cx| visoes.alternar(window, cx)))
        .on_action(cx.listener(|visoes, _: &Entrar, window, cx| visoes.entrar(window, cx)))
        .on_action(cx.listener(|visoes, _: &EditarChave, window, cx| {
            visoes.editar_chave(window, cx);
        }))
        .on_action(cx.listener(|visoes, _: &Inserir, window, cx| {
            visoes.inserir_pela_tecla(window, cx);
        }))
        .on_action(cx.listener(|visoes, _: &SubirCampo, window, cx| {
            visoes.mover_campo(Sentido::Cima, window, cx);
        }))
        .on_action(cx.listener(|visoes, _: &DescerCampo, window, cx| {
            visoes.mover_campo(Sentido::Baixo, window, cx);
        }))
        .on_action(cx.listener(|visoes, _: &Copiar, _, cx| visoes.copiar(OQue::Json, cx)))
        .on_action(cx.listener(|visoes, _: &Apagar, window, cx| visoes.apagar(window, cx)))
        .on_action(cx.listener(|visoes, _: &Subir, window, cx| visoes.subir(window, cx)))
    }

    /// Põe a divisória onde o arranjo diz, depois que a largura é conhecida.
    fn dividir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parte = self.arranjo.divisoria;
        self.divisoria.update(cx, |divisoria, cx| {
            let largura = divisoria.container_size();
            if largura.is_zero() {
                return;
            }
            self.a_dividir = false;
            if (parte - 0.5).abs() > DIVISORIA_IGUAL {
                divisoria.resize_panel(0, largura * parte as f32, window, cx);
            }
        });
        if !self.a_dividir {
            // Só depois de desenhadas as Visões têm o tamanho em que mostrar a Seleção.
            cx.on_next_frame(window, |visoes, _, cx| visoes.mostrar_selecao(cx));
        }
        cx.notify();
    }

    fn guardar_divisoria(&mut self, cx: &App) {
        let divisoria = self.divisoria.read(cx);
        let largura = divisoria.container_size();
        if let Some(&do_diagrama) = divisoria.sizes().first()
            && !largura.is_zero()
        {
            let parte = f64::from(do_diagrama / largura).clamp(0., 1.);
            // Sem os dígitos que nada mudam na tela.
            self.arranjo.divisoria = (parte * 1000.).round() / 1000.;
        }
    }
}

impl Render for Visoes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for visao in [Visao::Diagrama, Visao::Arvore] {
            if self.foco_do_painel(visao).contains_focused(window, cx) {
                self.com_foco = visao;
            }
        }
        if let Some(limite) = self.documento.read(cx).diagrama_desligado() {
            let desligado = div().size_full().child(self.desligado(limite));
            let foco = &self.foco_do_painel;
            return com_contorno("painel-do-diagrama".into(), desligado, foco, window, cx)
                .into_any_element();
        }
        let painel = |visoes: &Self, visao, conteudo: Div, window: &Window, cx: &App| {
            let id = match visao {
                Visao::Diagrama => "painel-do-diagrama",
                Visao::Arvore => "painel-da-arvore",
            };
            com_contorno(id.into(), conteudo, visoes.foco_do_painel(visao), window, cx)
        };
        let diagrama = self.arranjo.diagrama.then(|| {
            let conteudo = self.painel_do_diagrama(window, cx);
            painel(self, Visao::Diagrama, conteudo, window, cx)
        });
        let arvore = self.arranjo.arvore.then(|| {
            let conteudo = self.painel_da_arvore(window, cx);
            painel(self, Visao::Arvore, conteudo, window, cx)
        });
        match (diagrama, arvore) {
            (Some(diagrama), Some(arvore)) => {
                if self.a_dividir {
                    cx.on_next_frame(window, |visoes, window, cx| {
                        if visoes.a_dividir {
                            visoes.dividir(window, cx);
                        }
                    });
                }
                let visoes = cx.weak_entity();
                h_resizable("visoes")
                    .with_state(&self.divisoria)
                    .on_resize(move |_, _, cx| {
                        let _ = visoes.update(cx, |visoes, cx| visoes.guardar_divisoria(cx));
                    })
                    .child(resizable_panel().child(diagrama))
                    .child(resizable_panel().child(arvore))
                    .into_any_element()
            }
            (diagrama, arvore) => {
                div().size_full().children(diagrama).children(arvore).into_any_element()
            }
        }
    }
}
