//! Edição de um valor no lugar em que ele aparece no Diagrama.

use super::VisaoDoDiagrama;
use crate::documento::{DiagramaTrocado, FalhaAoEditar};
use gpui_kit::{
    component::{
        ActiveTheme as _, Sizable as _,
        input::{Escape, InputEvent, Textarea, TextareaState},
        live_region::LiveRegion,
    },
    *,
};
use openjsoneditor_core::{
    conteudo::acompanhar,
    edicao::{self, Recusa},
    layout::{ALTURA_DA_LINHA, Diagrama, FONTE, MARGEM},
    projecao::Linha,
};
use rust_i18n::t;
use std::sync::Arc;

/// Menor largura da caixa de edição, em pixels do Diagrama.
const LARGURA_MINIMA: f64 = 90.;
/// Borda e margem interna da caixa, que ficam à esquerda do valor.
const RECUO_DA_CAIXA: f64 = 5.;
/// A caixa não encolhe com o zoom abaixo disto, para continuar legível.
const ZOOM_MINIMO_DA_CAIXA: f64 = 0.9;

pub(super) struct Edicao {
    /// Item em edição, na versão mostrada no Diagrama.
    item: usize,
    original: String,
    caixa: Entity<TextareaState>,
    falha: Option<FalhaAoEditar>,
    _eventos: Subscription,
}

impl VisaoDoDiagrama {
    /// Abre a edição do valor simples que está no ponto.
    pub(super) fn editar_em(
        &mut self,
        diagrama: &Arc<Diagrama>,
        na_tela: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((x, y)) = self.vista.map(|vista| vista.ponto(na_tela, self.area)) else { return };
        let Some((no, Some(campo))) = diagrama.em(x, y) else { return };
        let Linha::Valor { item, .. } = diagrama.projecao().campos()[campo].linha else { return };
        let na_chave =
            diagrama.exibido(no, campo).chave.is_some() && x < diagrama.x_dos_valores(no);
        if !na_chave {
            self.editar_item(diagrama, item, window, cx);
        }
    }

    /// Abre a edição do item, se ele é um valor simples.
    pub(super) fn editar_item(
        &mut self,
        diagrama: &Arc<Diagrama>,
        item: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.documento.read(cx).erro().is_some() {
            return;
        }
        let Some(original) = diagrama.projecao().conteudo().valor_editavel(item) else { return };

        let caixa = cx.new(|cx| {
            TextareaState::new(window, cx).submit_on_enter(true).default_value(original.clone())
        });
        caixa.update(cx, |caixa, cx| {
            caixa.set_selected_range(0..original.len(), cx);
            caixa.focus(window, cx);
        });
        let eventos =
            cx.subscribe_in(&caixa, window, |visao, _, evento, window, cx| match evento {
                InputEvent::PressEnter { shift: false, .. } => {
                    if visao.confirmar(cx, window) {
                        window.focus(&visao.foco, cx);
                    }
                }
                // Um clique fora confirma. O que não pode ser gravado é descartado.
                InputEvent::Blur if visao.edicao.is_some() => {
                    visao.concluir_edicao(window, cx);
                }
                InputEvent::Change => {
                    if let Some(edicao) = &mut visao.edicao {
                        edicao.falha = None;
                        cx.notify();
                    }
                }
                _ => {}
            });
        self.edicao = Some(Edicao { item, original, caixa, falha: None, _eventos: eventos });
        cx.notify();
    }

    /// Termina a edição aberta, como um clique fora dela.
    pub fn concluir_edicao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirmar(cx, window);
        self.edicao = None;
        cx.notify();
    }

    /// Grava o valor no Texto. Se não for possível, a edição continua aberta e mostra o motivo.
    fn confirmar(&mut self, cx: &mut Context<Self>, window: &mut Window) -> bool {
        let Some(edicao) = &self.edicao else { return false };
        let digitado = edicao.caixa.read(cx).value();
        let item = edicao.item;
        let resultado = if *digitado == edicao.original {
            Ok(())
        } else {
            self.documento.update(cx, |documento, cx| {
                let calcular = |conteudo: &_| edicao::trocar_valor(conteudo, item, &digitado);
                documento.editar(calcular, window, cx)
            })
        };
        cx.notify();
        match resultado {
            Ok(()) => {
                self.edicao = None;
                true
            }
            Err(falha) => {
                if let Some(edicao) = &mut self.edicao {
                    edicao.falha = Some(falha);
                }
                false
            }
        }
    }

    /// Mantém a edição no mesmo item da versão nova, ou a fecha se ele saiu do Texto.
    pub(super) fn acompanhar_edicao(&mut self, troca: &DiagramaTrocado, cx: &App) {
        let Some(edicao) = &mut self.edicao else { return };
        let item = troca.anterior.as_ref().and_then(|anterior| {
            let novo = self.documento.read(cx).diagrama()?.projecao().conteudo();
            let antigo = anterior.projecao().conteudo();
            if Arc::ptr_eq(antigo, novo) {
                return Some(edicao.item);
            }
            let item = acompanhar(edicao.item, antigo, novo, &troca.mudancas)?;
            (novo.item(item).tipo == antigo.item(edicao.item).tipo).then_some(item)
        });
        match item {
            Some(item) => edicao.item = item,
            None => self.edicao = None,
        }
    }

    pub(super) fn campo_em_edicao(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let (edicao, vista) = (self.edicao.as_ref()?, self.vista?);
        let diagrama = self.documento.read(cx).diagrama()?;
        let (no, campo) = diagrama.projecao().campo_do_item(edicao.item)?;
        let caixa = diagrama.caixa(no);
        let exibido = diagrama.exibido(no, campo);
        let x = match exibido.chave {
            Some(_) => diagrama.x_dos_valores(no),
            None => caixa.x + MARGEM,
        };
        let zoom = vista.zoom.max(ZOOM_MINIMO_DA_CAIXA);
        let largura = (caixa.direita() - x).max(LARGURA_MINIMA) * zoom;
        let altura = exibido.valor.len().max(1) as f64 * ALTURA_DA_LINHA * zoom;
        let medida = |valor: f64| px(valor as f32);
        let tema = cx.theme();
        Some(
            div()
                .absolute()
                .left(medida((x - vista.x) * vista.zoom - RECUO_DA_CAIXA))
                .top(medida((diagrama.topo_do_campo(no, campo) - vista.y) * vista.zoom - 1.))
                .w(medida(largura + RECUO_DA_CAIXA))
                // Um clique na caixa não é um clique no Diagrama.
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_action(cx.listener(|visao, _: &Escape, window, cx| {
                    visao.edicao = None;
                    window.focus(&visao.foco, cx);
                    cx.notify();
                }))
                .child(
                    div()
                        .h(medida(altura + 2.))
                        .bg(tema.background)
                        .border_1()
                        .border_color(if edicao.falha.is_some() {
                            tema.danger
                        } else {
                            tema.primary
                        })
                        .child(
                            Textarea::new(&edicao.caixa)
                                .appearance(false)
                                .xsmall()
                                .text_size(medida(FONTE * zoom))
                                .line_height(medida(ALTURA_DA_LINHA * zoom))
                                .font_family("Consolas")
                                .h(medida(altura))
                                .aria_label(t!("edicao.valor")),
                        ),
                )
                .children(edicao.falha.map(|falha| {
                    // Mais larga que a caixa, se precisar.
                    div()
                        .absolute()
                        .top_full()
                        .left_0()
                        .px_1()
                        .text_sm()
                        .whitespace_nowrap()
                        .bg(tema.danger)
                        .text_color(tema.danger_foreground)
                        .child(LiveRegion::new("falha", motivo(falha)))
                })),
        )
    }
}

fn motivo(falha: FalhaAoEditar) -> SharedString {
    match falha {
        FalhaAoEditar::Desatualizado => t!("edicao.desatualizado"),
        FalhaAoEditar::Recusada(Recusa::NumeroInvalido) => t!("edicao.numero_invalido"),
        FalhaAoEditar::Recusada(Recusa::BooleanoInvalido) => t!("edicao.booleano_invalido"),
        FalhaAoEditar::Recusada(Recusa::ChaveRepetida) => t!("edicao.chave_repetida"),
        FalhaAoEditar::Recusada(Recusa::NaoSeAplica) => t!("edicao.nao_se_aplica"),
    }
    .into()
}
