//! Uma aba: o Documento e as partes da janela que o mostram.

use super::{Janela, busca_do_texto::BuscaDoTexto};
use crate::{
    barra_de_estado::BarraDeEstado,
    diagrama::VisaoDoDiagrama,
    documento::{Documento, NoDisco, Origem, TAMANHO_GRANDE},
};
use gpui_kit::{component::input::EditorState, *};
use rust_i18n::t;
use std::rc::Rc;

/// Conteúdo de um Documento novo.
const DOCUMENTO_NOVO: &str = "{}";

pub(super) struct Aba {
    pub(super) documento: Entity<Documento>,
    pub(super) diagrama: Entity<VisaoDoDiagrama>,
    pub(super) barra_de_estado: Entity<BarraDeEstado>,
    pub(super) busca_do_texto: Entity<BuscaDoTexto>,
    _assinaturas: [Subscription; 3],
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
        };
        Self::com(DOCUMENTO_NOVO.into(), origem, None, window, cx)
    }

    /// `vista` é a que o Diagrama tinha na última sessão.
    pub(super) fn com(
        conteudo: String,
        origem: Origem,
        vista: Option<[f64; 3]>,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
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
        let documento = cx.new(|cx| Documento::novo(texto, origem, cx));
        let mudancas = cx.observe_in(&documento, window, |janela, _, window, cx| {
            janela.atualizar_titulo(window, cx);
        });
        let diagrama = cx.new(|cx| VisaoDoDiagrama::nova(documento.clone(), vista, window, cx));
        let foco = documento.read(cx).texto().focus_handle(cx);
        let no_texto = cx.on_focus_in(&foco, window, |janela, _, cx| {
            janela.no_diagrama = false;
            // Em uma aba nova, só agora o contorno da área pode aparecer.
            cx.notify();
        });
        let foco = diagrama.read(cx).foco_do_painel().clone();
        let no_diagrama = cx.on_focus_in(&foco, window, |janela, _, _| janela.no_diagrama = true);
        Self {
            diagrama,
            barra_de_estado: cx.new(|cx| BarraDeEstado::nova(documento.clone(), cx)),
            busca_do_texto,
            documento,
            _assinaturas: [mudancas, no_texto, no_diagrama],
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
