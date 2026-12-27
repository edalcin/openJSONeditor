//! Uma aba: o Documento e as partes da janela que o mostram.

use super::{Janela, busca_do_texto::BuscaDoTexto};
use crate::{
    barra_de_estado::BarraDeEstado,
    documento::{Documento, NoDisco, Origem, TAMANHO_GRANDE},
    validacao::{Validacao, registrar_aberto},
    violacoes::ListaDeViolacoes,
    visoes::{Visao, Visoes},
};
use gpui_kit::{component::input::EditorState, *};
use openjsoneditor_core::{
    perfil::{Arranjo, Associacao},
    projecao::ChavesOcultas,
};
use rust_i18n::t;
use std::rc::Rc;

/// Conteúdo de um Documento novo.
pub(super) const DOCUMENTO_NOVO: &str = "{}";

pub(super) struct Aba {
    pub(super) documento: Entity<Documento>,
    pub(super) visoes: Entity<Visoes>,
    pub(super) validacao: Entity<Validacao>,
    pub(super) violacoes: Entity<ListaDeViolacoes>,
    pub(super) barra_de_estado: Entity<BarraDeEstado>,
    pub(super) busca_do_texto: Entity<BuscaDoTexto>,
    _assinaturas: [Subscription; 7],
}

/// Como as Visões estavam da última vez.
#[derive(Default)]
pub(super) struct Vista {
    /// No formato de [`Visoes::vista`].
    pub(super) lugar: Option<[f64; 3]>,
    pub(super) ocultas: ChavesOcultas,
    pub(super) arranjo: Arranjo,
    pub(super) associacao: Associacao,
}

impl Aba {
    /// Documento sem arquivo, com o número que aparece no nome.
    pub(super) fn nova(numero: usize, window: &mut Window, cx: &mut Context<Janela>) -> Self {
        let origem = Origem {
            arquivo: None,
            numero,
            codificacao: Default::default(),
            base: None,
            rascunho: None,
            criado: false,
        };
        Self::com(DOCUMENTO_NOVO.into(), origem, Vista::default(), window, cx)
    }

    /// Documento sem arquivo com um Texto que o aplicativo criou.
    pub(super) fn criada(
        texto: String,
        numero: usize,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        let origem = Origem {
            arquivo: None,
            numero,
            codificacao: Default::default(),
            base: None,
            rascunho: None,
            criado: true,
        };
        Self::com(texto, origem, Vista::default(), window, cx)
    }

    pub(super) fn com(
        conteudo: String,
        origem: Origem,
        vista: Vista,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        let Vista { lugar, ocultas, arranjo, associacao } = vista;
        // A árvore de sintaxe ocuparia gigabytes.
        let sem_cores = conteudo.len() > TAMANHO_GRANDE;
        let texto = cx.new(|cx| {
            // A dobra de código estoura o quadro com 5 MB (ADR 0001).
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .folding(false)
                .soft_wrap(false)
                // A busca é a de `busca_do_texto`.
                .searchable(false)
                .default_value(conteudo)
        });
        if sem_cores {
            texto.update(cx, |texto, cx| texto.set_highlighter_factory(Rc::new(|_| None), cx));
        }
        let busca_do_texto = cx.new(|cx| BuscaDoTexto::nova(texto.clone(), window, cx));
        let documento = cx.new(|cx| Documento::novo(texto, origem, ocultas, cx));
        registrar_aberto(&documento, cx);
        let validacao = cx.new(|cx| Validacao::nova(documento.clone(), associacao, cx));
        let pedidos = cx.subscribe_in(&validacao, window, Janela::atender_ao_esquema);
        let mudancas = cx.observe_in(&documento, window, |janela, _, window, cx| {
            janela.atualizar_titulo(window, cx);
        });
        let visoes = cx.new(|cx| Visoes::novas(documento.clone(), lugar, arranjo, window, cx));
        let foco = documento.read(cx).texto().focus_handle(cx);
        let no_texto = cx.on_focus_in(&foco, window, |janela, _, cx| {
            janela.nas_visoes = false;
            // Em uma aba nova, só agora o contorno da área pode aparecer.
            cx.notify();
        });
        let [no_diagrama, na_arvore, na_tabela] = Visao::TODAS.map(|visao| {
            let foco = visoes.read(cx).foco_do_painel(visao).clone();
            cx.on_focus_in(&foco, window, |janela, _, _| janela.nas_visoes = true)
        });
        let violacoes = cx.new(|cx| {
            ListaDeViolacoes::nova(documento.clone(), validacao.clone(), visoes.clone(), cx)
        });
        // Ela pode fechar sozinha.
        let lista = cx.observe(&violacoes, |_, _, cx| cx.notify());
        Self {
            visoes,
            barra_de_estado: cx
                .new(|cx| BarraDeEstado::nova(documento.clone(), validacao.clone(), cx)),
            validacao,
            violacoes,
            busca_do_texto,
            documento,
            _assinaturas: [mudancas, pedidos, lista, no_texto, no_diagrama, na_arvore, na_tabela],
        }
    }
}

/// Nome do Documento, com as marcas de alterações não salvas e de arquivo inexistente.
pub(super) fn nome_na_aba(documento: &Documento) -> String {
    let marca = if documento.alterado() { "*" } else { "" };
    let nome = match documento.no_disco() {
        NoDisco::Ausente => t!("abas.ausente", nome = documento.nome()).into(),
        _ => documento.nome(),
    };
    format!("{marca}{nome}")
}
