//! Uma aba: o Documento e as partes da janela que o mostram.

use super::Janela;
use crate::{
    barra_de_estado::BarraDeEstado,
    diagrama::VisaoDoDiagrama,
    documento::{Documento, Origem},
};
use gpui_kit::{component::input::EditorState, *};
use openjsoneditor_core::arquivo::Lido;
use std::{path::PathBuf, rc::Rc};

/// Conteúdo de um Documento novo.
const DOCUMENTO_NOVO: &str = "{}";

/// A partir daqui, em bytes, o Texto fica sem cores: a árvore de sintaxe ocuparia gigabytes.
const TAMANHO_SEM_CORES: usize = 50 * 1024 * 1024;

pub(super) struct Aba {
    pub(super) documento: Entity<Documento>,
    pub(super) diagrama: Entity<VisaoDoDiagrama>,
    pub(super) barra_de_estado: Entity<BarraDeEstado>,
    _mudancas: Subscription,
}

impl Aba {
    /// Documento sem arquivo, com o número que aparece no nome.
    pub(super) fn nova(numero: usize, window: &mut Window, cx: &mut Context<Janela>) -> Self {
        let lido = Lido { texto: DOCUMENTO_NOVO.into(), codificacao: Default::default() };
        Self::com(lido, None, numero, window, cx)
    }

    /// `arquivo` é o caminho escolhido pelo usuário e a identidade dele.
    pub(super) fn do_arquivo(
        lido: Lido,
        arquivo: (PathBuf, PathBuf),
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        Self::com(lido, Some(arquivo), 0, window, cx)
    }

    fn com(
        lido: Lido,
        arquivo: Option<(PathBuf, PathBuf)>,
        numero: usize,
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
        if sem_cores {
            texto.update(cx, |texto, cx| texto.set_highlighter_factory(Rc::new(|_| None), cx));
        }
        let origem = Origem { arquivo, numero, codificacao: lido.codificacao };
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
