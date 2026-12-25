//! Edição de uma chave ou de um valor no lugar em que aparece no Diagrama.

use super::{VisaoDoDiagrama, desenho::ZOOM_DO_TEXTO};
use crate::documento::{DiagramaTrocado, FalhaAoEditar};
use gpui_kit::{
    component::{
        ActiveTheme as _, Sizable as _,
        input::{Escape, InputEvent, Textarea, TextareaState},
        live_region::LiveRegion,
    },
    prelude::FluentBuilder as _,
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
const LARGURA_MINIMA_DA_CHAVE: f64 = 140.;
/// Até quantas linhas a caixa cresce antes de rolar.
const LINHAS_DA_CAIXA: usize = 10;
/// Borda e margem interna da caixa, que ficam à esquerda do valor.
const RECUO_DA_CAIXA: f64 = 5.;
/// A caixa não encolhe com o zoom abaixo disto, para continuar legível.
const ZOOM_MINIMO_DA_CAIXA: f64 = 0.9;

/// O que se edita em um Campo.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Parte {
    Chave,
    Valor,
}

pub(super) struct Edicao {
    /// Item em edição, na versão mostrada no Diagrama.
    item: usize,
    parte: Parte,
    original: String,
    /// A caixa cresce para cima.
    para_cima: bool,
    caixa: Entity<TextareaState>,
    falha: Option<FalhaAoEditar>,
    _eventos: Subscription,
}

impl VisaoDoDiagrama {
    /// Abre a edição da chave ou do valor simples que está no ponto.
    pub(super) fn editar_em(
        &mut self,
        diagrama: &Arc<Diagrama>,
        na_tela: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // De longe, não há texto em que clicar.
        let Some(vista) = self.vista.filter(|vista| vista.zoom >= ZOOM_DO_TEXTO) else { return };
        let (x, y) = vista.ponto(na_tela, self.area);
        let Some((no, Some(campo))) = diagrama.em(x, y) else { return };
        let Linha::Valor { item, .. } = diagrama.projecao().campos()[campo].linha else { return };
        let na_chave =
            diagrama.exibido(no, campo).chave.is_some() && x < diagrama.x_dos_valores(no);
        let parte = if na_chave { Parte::Chave } else { Parte::Valor };
        self.editar(diagrama, item, parte, window, cx);
    }

    /// Abre a edição da chave ou do valor do item, se ele a permite.
    pub(super) fn editar(
        &mut self,
        diagrama: &Arc<Diagrama>,
        item: usize,
        parte: Parte,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.documento.read(cx).erro().is_some() {
            return;
        }
        let conteudo = diagrama.projecao().conteudo();
        let original = match parte {
            Parte::Chave => conteudo.chave_editavel(item),
            Parte::Valor => conteudo.valor_editavel(item),
        };
        let Some(original) = original else { return };
        let Some((no, campo)) = diagrama.projecao().campo_do_item(item) else { return };
        let exibidas = match parte {
            Parte::Chave => 1,
            Parte::Valor => diagrama.exibido(no, campo).valor.len().max(1),
        };
        // Perto da borda de baixo, a caixa cresce para cima, para não sair da vista.
        let (acima, abaixo) = self.vista.map_or((0., 0.), |vista| {
            let linha = ALTURA_DA_LINHA * zoom_da_caixa(vista.zoom);
            let topo = (diagrama.topo_do_campo(no, campo) - vista.y) * vista.zoom;
            let abaixo = (self.area.size.height.to_f64() - topo) / linha;
            (topo / linha + exibidas as f64, abaixo)
        });
        let para_cima = abaixo < LINHAS_DA_CAIXA as f64 && acima > abaixo;
        let cabem = if para_cima { acima } else { abaixo };
        let maximo = LINHAS_DA_CAIXA.min(cabem as usize).max(exibidas);

        let caixa = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(exibidas, maximo)
                .submit_on_enter(true)
                .default_value(original.clone())
        });
        caixa.update(cx, |caixa, cx| {
            caixa.set_selected_range(0..original.len(), cx);
            caixa.focus(window, cx);
        });
        let eventos =
            cx.subscribe_in(&caixa, window, |visao, _, evento, window, cx| match evento {
                InputEvent::PressEnter { shift: false, .. } => {
                    visao.teclar_enter(window, cx);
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
        self.edicao = Some(Edicao {
            item,
            parte,
            original,
            para_cima,
            caixa,
            falha: None,
            _eventos: eventos,
        });
        cx.notify();
    }

    /// Confirma a edição. Da chave, passa ao valor.
    fn teclar_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((item, parte)) = self.edicao.as_ref().map(|edicao| (edicao.item, edicao.parte))
        else {
            return;
        };
        if !self.confirmar(cx, window) {
            return;
        }
        window.focus(&self.foco, cx);
        if parte == Parte::Chave
            && let Some(diagrama) = self.documento.read(cx).diagrama().cloned()
        {
            // O Diagrama ainda é o de antes, e a edição acompanha a troca dele.
            self.editar(&diagrama, item, Parte::Valor, window, cx);
        }
    }

    /// Termina a edição aberta, como um clique fora dela.
    pub fn concluir_edicao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirmar(cx, window);
        self.edicao = None;
        cx.notify();
    }

    /// Grava no Texto o que foi digitado. Se não for possível, a edição continua aberta e mostra o motivo.
    fn confirmar(&mut self, cx: &mut Context<Self>, window: &mut Window) -> bool {
        let Some(edicao) = &self.edicao else { return false };
        let digitado = edicao.caixa.read(cx).value();
        let (item, parte) = (edicao.item, edicao.parte);
        let resultado = if *digitado == edicao.original {
            Ok(())
        } else {
            self.documento.update(cx, |documento, cx| {
                let calcular = |conteudo: &_| match parte {
                    Parte::Chave => edicao::renomear(conteudo, item, &digitado),
                    Parte::Valor => edicao::trocar_valor(conteudo, item, &digitado),
                };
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
        let (margem, dos_valores) = (caixa.x + MARGEM, diagrama.x_dos_valores(no));
        let (x, largura, nome) = match edicao.parte {
            Parte::Chave => {
                let largura = (dos_valores - margem).max(LARGURA_MINIMA_DA_CHAVE);
                (margem, largura, t!("edicao.chave"))
            }
            Parte::Valor => {
                let x = if exibido.chave.is_some() { dos_valores } else { margem };
                (x, (caixa.direita() - x).max(LARGURA_MINIMA), t!("edicao.valor"))
            }
        };
        let zoom = zoom_da_caixa(vista.zoom);
        let medida = |valor: f64| px(valor as f32);
        let tema = cx.theme();
        Some(
            div()
                .absolute()
                .left(medida((x - vista.x) * vista.zoom - RECUO_DA_CAIXA))
                .map(|lugar| {
                    let topo = (diagrama.topo_do_campo(no, campo) - vista.y) * vista.zoom - 1.;
                    if !edicao.para_cima {
                        return lugar.top(medida(topo));
                    }
                    let linhas = match edicao.parte {
                        Parte::Chave => 1,
                        Parte::Valor => exibido.valor.len().max(1),
                    };
                    let fim = topo + linhas as f64 * ALTURA_DA_LINHA * zoom + 2.;
                    lugar.bottom(self.area.size.height - medida(fim))
                })
                .w(medida(largura * zoom + RECUO_DA_CAIXA))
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
                                .aria_label(nome),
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
                        .border_1()
                        .border_color(tema.danger)
                        .bg(tema.popover)
                        .text_color(tema.popover_foreground)
                        .child(LiveRegion::new("falha", motivo(falha)))
                })),
        )
    }
}

fn zoom_da_caixa(zoom: f64) -> f64 {
    zoom.max(ZOOM_MINIMO_DA_CAIXA)
}

pub(super) fn motivo(falha: FalhaAoEditar) -> SharedString {
    match falha {
        FalhaAoEditar::Desatualizado => t!("edicao.desatualizado"),
        FalhaAoEditar::Recusada(Recusa::NumeroInvalido) => t!("edicao.numero_invalido"),
        FalhaAoEditar::Recusada(Recusa::BooleanoInvalido) => t!("edicao.booleano_invalido"),
        FalhaAoEditar::Recusada(Recusa::ChaveRepetida) => t!("edicao.chave_repetida"),
        FalhaAoEditar::Recusada(Recusa::NaoSeAplica) => t!("edicao.nao_se_aplica"),
    }
    .into()
}
