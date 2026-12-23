//! Diálogos de pergunta e as mensagens de falha.

use super::{Acao, Janela};
use gpui_kit::{
    component::{
        WindowExt as _,
        button::{Button, ButtonVariants as _},
        dialog::DialogFooter,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::arquivo::{FalhaAoAbrir, Motivo};
use rust_i18n::t;
use std::{cell::RefCell, rc::Rc};

/// Botão de um diálogo. Sem ação, ele só fecha.
pub(super) struct Botao {
    nome: SharedString,
    acao: Rc<RefCell<Option<Acao>>>,
    principal: bool,
}

impl Botao {
    pub(super) fn novo(nome: impl Into<SharedString>, acao: Option<Acao>) -> Self {
        Self { nome: nome.into(), acao: Rc::new(RefCell::new(acao)), principal: false }
    }

    pub(super) fn principal(self) -> Self {
        Self { principal: true, ..self }
    }
}

impl Janela {
    pub(super) fn perguntar(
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

    /// Diálogo que só informa.
    pub(super) fn informar(
        &self,
        titulo: SharedString,
        descricao: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fechar = Botao::novo(t!("dialogo.fechar"), None).principal();
        self.perguntar(titulo, descricao, vec![fechar], window, cx);
    }
}

pub(super) fn motivo_de_nao_abrir(falha: FalhaAoAbrir) -> SharedString {
    match falha {
        FalhaAoAbrir::GrandeDemais => t!("arquivo.grande_demais").into(),
        FalhaAoAbrir::OutraCodificacao => t!("arquivo.outra_codificacao").into(),
        FalhaAoAbrir::Acesso(motivo) => motivo_do_acesso(motivo),
    }
}

pub(super) fn motivo_do_acesso(motivo: Motivo) -> SharedString {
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
