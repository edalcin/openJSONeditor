//! Edição de uma chave ou de um valor no lugar em que aparece no Diagrama.

use super::{Revelar, VisaoDoDiagrama, desenho::ZOOM_DO_TEXTO};
use crate::{
    documento::{DiagramaTrocado, FalhaAoEditar},
    tema::CoresDoDiagrama,
};
use gpui_kit::{
    component::{
        ActiveTheme as _, Sizable as _, WindowExt as _,
        input::{Escape, InputEvent, Textarea, TextareaState},
        live_region::LiveRegion,
        notification::Notification,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    analise::Tipo,
    conteudo::{Conteudo, acompanhar},
    edicao::{self, Lugar, Recusa},
    layout::{ALTURA_DA_LINHA, COLUNA, Diagrama, FONTE, MARGEM},
    projecao::Linha,
    selecao::Alvo,
};
use rust_i18n::t;
use std::sync::Arc;

/// Menor largura da caixa de edição, em pixels do Diagrama.
const LARGURA_MINIMA: f64 = 90.;
const LARGURA_MINIMA_DA_CHAVE: f64 = 140.;
/// Até quantas linhas a caixa cresce antes de rolar.
const LINHAS_DA_CAIXA: usize = 10;
/// Quanto da chave de um Campo novo aparece enquanto se digita o valor, em caracteres.
const CHAVE_MOSTRADA: usize = 18;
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

/// O que um Campo novo traz.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Novidade {
    Valor,
    Objeto,
    Array,
}

/// Onde entra um Campo novo, em relação ao que está selecionado.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Onde {
    Antes,
    Depois,
    /// No fim do objeto ou array.
    Dentro,
}

/// Campo que só existe no Diagrama até ser confirmado.
#[derive(Clone)]
struct Novo {
    lugar: Lugar,
    novidade: Novidade,
    /// Chave já confirmada, enquanto se digita o valor.
    chave: Option<String>,
}

#[derive(Clone)]
enum Editado {
    /// Item na versão mostrada no Diagrama.
    Item(usize),
    Novo(Novo),
}

pub(super) struct Edicao {
    editado: Editado,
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
        let topo = diagrama.topo_do_campo(no, campo);
        self.abrir_caixa(Editado::Item(item), parte, original, (topo, exibidas), window, cx);
    }

    /// Abre a caixa sobre as linhas exibidas a partir de `topo`, no Diagrama.
    fn abrir_caixa(
        &mut self,
        editado: Editado,
        parte: Parte,
        original: String,
        (topo, exibidas): (f64, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Perto da borda de baixo, a caixa cresce para cima, para não sair da vista.
        let (acima, abaixo) = self.vista.map_or((0., 0.), |vista| {
            let linha = ALTURA_DA_LINHA * zoom_da_caixa(vista.zoom);
            let topo = (topo - vista.y) * vista.zoom;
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
            editado,
            parte,
            original,
            para_cima,
            caixa,
            falha: None,
            _eventos: eventos,
        });
        cx.notify();
    }

    /// O que se pode inserir em relação ao alvo: o lugar no Documento, o Nó e o Campo antes do qual a
    /// linha aparece.
    pub(super) fn lugar_do_novo(
        diagrama: &Diagrama,
        alvo: Alvo,
        onde: Onde,
    ) -> Option<(Lugar, usize, usize)> {
        let projecao = diagrama.projecao();
        let item = alvo.item();
        let da_linha = projecao.campo_do_item(item);
        match (alvo, onde) {
            (Alvo::Mais(_) | Alvo::Ocultos(_), _) | (Alvo::No(_), Onde::Antes | Onde::Depois) => {
                None
            }
            (_, Onde::Dentro) => {
                let tipo = projecao.conteudo().item(item).tipo;
                if !matches!(tipo, Tipo::Objeto | Tipo::Array) {
                    return None;
                }
                // Sem Nó próprio, a linha fica logo abaixo do Campo.
                let (no, antes_de) = match projecao.no_do_item(item) {
                    // A linha dos Campos ocultos continua no fim.
                    Some(no) => {
                        let campos = projecao.nos()[no].campos.clone();
                        let ultima = campos.clone().next_back();
                        let dos_ocultos = ultima.filter(|&campo| {
                            matches!(projecao.campos()[campo].linha, Linha::Ocultos { .. })
                        });
                        (no, dos_ocultos.unwrap_or(campos.end))
                    }
                    None => da_linha.map(|(no, campo)| (no, campo + 1))?,
                };
                Some((Lugar::NoFim(item), no, antes_de))
            }
            (Alvo::Campo(_), onde) => {
                projecao.conteudo().estrutura().pai(item)?;
                let (no, campo) = da_linha?;
                Some(match onde {
                    Onde::Antes => (Lugar::Antes(item), no, campo),
                    _ => (Lugar::Depois(item), no, campo + 1),
                })
            }
        }
    }

    /// Abre uma linha provisória para um Campo novo, que só entra no Texto ao confirmar.
    pub(super) fn inserir(
        &mut self,
        onde: Onde,
        novidade: Novidade,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let documento = self.documento.read(cx);
        if documento.erro().is_some() || !documento.mudancas().is_empty() {
            return;
        }
        let Some((diagrama, alvo)) = self.alvo(cx) else { return };
        let Some((lugar, no, antes_de)) = Self::lugar_do_novo(&diagrama, alvo, onde) else {
            return;
        };
        let novo = Novo { lugar, novidade, chave: None };
        let em_objeto = em_objeto(diagrama.projecao().conteudo(), lugar);
        if !em_objeto && novidade != Novidade::Valor {
            // Nada há para digitar.
            if let Err(falha) = self.gravar_novo(&novo, None, "", window, cx) {
                window.push_notification(Notification::warning(motivo(falha)), cx);
            }
            return;
        }
        self.documento.update(cx, |documento, cx| documento.abrir_vaga(no, antes_de, cx));
        let parte = if em_objeto { Parte::Chave } else { Parte::Valor };
        self.abrir_caixa_do_novo(novo, parte, window, cx);
    }

    fn abrir_caixa_do_novo(
        &mut self,
        novo: Novo,
        parte: Parte,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let vaga = self.documento.read(cx).diagrama().and_then(|diagrama| diagrama.vaga());
        let Some((_, vaga)) = vaga else { return };
        let visivel = self.vista.map(|vista| vista.visivel(self.area));
        if !visivel
            .is_some_and(|area| area.contem(vaga.x, vaga.y) && area.contem(vaga.x, vaga.baixo()))
        {
            self.mostrar(vaga, cx);
        }
        self.abrir_caixa(Editado::Novo(novo), parte, String::new(), (vaga.y, 1), window, cx);
    }

    /// Escreve o Campo novo no Texto, em um passo do desfazer.
    fn gravar_novo(
        &mut self,
        novo: &Novo,
        chave: Option<&str>,
        digitado: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), FalhaAoEditar> {
        let valor = match novo.novidade {
            Novidade::Valor => edicao::valor_digitado(digitado),
            Novidade::Objeto => "{}".to_owned(),
            Novidade::Array => "[]".to_owned(),
        };
        self.documento.update(cx, |documento, cx| {
            let calcular = |conteudo: &_| edicao::inserir(conteudo, novo.lugar, chave, &valor);
            documento.inserir(calcular, window, cx)
        })?;
        // O lugar aberto continua até o Diagrama novo chegar.
        self.edicao = None;
        self.a_revelar = Some(Revelar::Selecao);
        cx.notify();
        Ok(())
    }

    /// Confirma a edição. Da chave, passa ao valor.
    fn teclar_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edicao) = &self.edicao else { return };
        let parte = edicao.parte;
        match edicao.editado.clone() {
            Editado::Item(item) => {
                if !self.confirmar(item, cx, window) {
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
            Editado::Novo(novo) => self.confirmar_novo(novo, parte, window, cx),
        }
    }

    fn confirmar_novo(
        &mut self,
        mut novo: Novo,
        parte: Parte,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(edicao) = &self.edicao else { return };
        let digitado = edicao.caixa.read(cx).value();
        let resultado = if parte == Parte::Chave && novo.novidade == Novidade::Valor {
            // A chave é conferida já, para o motivo da recusa aparecer nela.
            let documento = self.documento.read(cx);
            let conferida = documento.diagrama().map(|diagrama| {
                let conteudo = diagrama.projecao().conteudo();
                edicao::inserir(conteudo, novo.lugar, Some(&digitado), "null")
            });
            match conferida {
                Some(Err(recusa)) => Err(FalhaAoEditar::Recusada(recusa)),
                _ => {
                    novo.chave = Some(digitado.to_string());
                    return self.abrir_caixa_do_novo(novo, Parte::Valor, window, cx);
                }
            }
        } else {
            let (chave, valor) = match parte {
                Parte::Chave => (Some(&*digitado), ""),
                Parte::Valor => (novo.chave.as_deref(), &*digitado),
            };
            self.gravar_novo(&novo, chave, valor, window, cx)
        };
        match resultado {
            Ok(()) => window.focus(&self.foco, cx),
            Err(falha) => self.mostrar_falha(falha, cx),
        }
    }

    fn mostrar_falha(&mut self, falha: FalhaAoEditar, cx: &mut Context<Self>) {
        if let Some(edicao) = &mut self.edicao {
            edicao.falha = Some(falha);
            cx.notify();
        }
    }

    /// Termina a edição aberta, como um clique fora dela.
    pub fn concluir_edicao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edicao) = &self.edicao else { return };
        match (edicao.editado.clone(), edicao.parte) {
            (Editado::Item(item), _) => {
                self.confirmar(item, cx, window);
            }
            (Editado::Novo(novo), parte) => {
                let digitado = edicao.caixa.read(cx).value();
                let no_texto = self.documento.read(cx).texto().focus_handle(cx).is_focused(window);
                let intocado = digitado.is_empty() && novo.chave.is_none();
                if !no_texto && !intocado {
                    let (chave, valor) = match parte {
                        Parte::Chave => (Some(&*digitado), ""),
                        Parte::Valor => (novo.chave.as_deref(), &*digitado),
                    };
                    // O que não pode ser gravado é descartado.
                    let _ = self.gravar_novo(&novo, chave, valor, window, cx);
                }
            }
        }
        self.fechar_edicao(cx);
    }

    /// Fecha a edição sem gravar.
    fn fechar_edicao(&mut self, cx: &mut Context<Self>) {
        if let Some(Edicao { editado: Editado::Novo(_), .. }) = self.edicao.take() {
            self.documento.update(cx, |documento, cx| documento.fechar_vaga(cx));
        }
        cx.notify();
    }

    /// Grava no Texto o que foi digitado. Se não for possível, a edição continua aberta e mostra o motivo.
    fn confirmar(&mut self, item: usize, cx: &mut Context<Self>, window: &mut Window) -> bool {
        let Some(edicao) = &self.edicao else { return false };
        let digitado = edicao.caixa.read(cx).value();
        let parte = edicao.parte;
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
                self.mostrar_falha(falha, cx);
                false
            }
        }
    }

    /// Mantém a edição no mesmo item da versão nova, ou a fecha se ele saiu do Texto.
    pub(super) fn acompanhar_edicao(&mut self, troca: &DiagramaTrocado, cx: &App) {
        let Some(edicao) = &mut self.edicao else { return };
        let Editado::Item(em_edicao) = edicao.editado else {
            // O lugar dela estava no Diagrama anterior.
            self.edicao = None;
            return;
        };
        let item = troca.anterior.as_ref().and_then(|anterior| {
            let novo = self.documento.read(cx).diagrama()?.projecao().conteudo();
            let antigo = anterior.projecao().conteudo();
            if Arc::ptr_eq(antigo, novo) {
                return Some(em_edicao);
            }
            let item = acompanhar(em_edicao, antigo, novo, &troca.mudancas)?;
            (novo.item(item).tipo == antigo.item(em_edicao).tipo).then_some(item)
        });
        match item {
            Some(item) => edicao.editado = Editado::Item(item),
            None => self.edicao = None,
        }
    }

    /// O fundo do Campo novo, com a chave já confirmada.
    pub(super) fn linha_provisoria(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let (edicao, vista) = (self.edicao.as_ref()?, self.vista?);
        let Editado::Novo(novo) = &edicao.editado else { return None };
        let (_, vaga) = self.documento.read(cx).diagrama()?.vaga()?;
        let medida = |valor: f64| px((valor * vista.zoom) as f32);
        let tema = cx.theme();
        let chave = novo.chave.as_ref().map(|chave| {
            let chave: String = chave.chars().take(CHAVE_MOSTRADA).collect();
            div().text_color(CoresDoDiagrama::do_tema(cx).chave).child(chave)
        });
        Some(
            div()
                .absolute()
                .left(medida(vaga.x - vista.x))
                .top(medida(vaga.y - vista.y))
                .w(medida(vaga.largura))
                .h(medida(vaga.altura))
                .pl(medida(MARGEM))
                .bg(tema.selection.opacity(0.5))
                .font_family("Consolas")
                .text_size(medida(FONTE))
                .line_height(medida(ALTURA_DA_LINHA))
                .whitespace_nowrap()
                .children(chave),
        )
    }

    pub(super) fn campo_em_edicao(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let (edicao, vista) = (self.edicao.as_ref()?, self.vista?);
        let diagrama = self.documento.read(cx).diagrama()?;
        // Onde está a linha, quantas ela ocupa e onde o valor começa.
        let (no, topo, linhas, dos_valores) = match &edicao.editado {
            Editado::Item(item) => {
                let (no, campo) = diagrama.projecao().campo_do_item(*item)?;
                let exibido = diagrama.exibido(no, campo);
                let com_chave = exibido.chave.is_some();
                let x = if com_chave {
                    diagrama.x_dos_valores(no)
                } else {
                    diagrama.caixa(no).x + MARGEM
                };
                (no, diagrama.topo_do_campo(no, campo), exibido.valor.len().max(1), x)
            }
            Editado::Novo(novo) => {
                let (no, vaga) = diagrama.vaga()?;
                (no, vaga.y, 1, x_do_valor_novo(diagrama, no, novo))
            }
        };
        let e_novo = matches!(edicao.editado, Editado::Novo(_));
        let caixa = diagrama.caixa(no);
        let margem = caixa.x + MARGEM;
        let (x, largura, nome) = match edicao.parte {
            Parte::Chave => {
                let largura = (dos_valores - margem).max(LARGURA_MINIMA_DA_CHAVE);
                let nome = if e_novo { t!("edicao.chave_nova") } else { t!("edicao.chave") };
                (margem, largura, nome)
            }
            Parte::Valor => {
                let nome = if e_novo { t!("edicao.valor_novo") } else { t!("edicao.valor") };
                (dos_valores, (caixa.direita() - dos_valores).max(LARGURA_MINIMA), nome)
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
                    let topo = (topo - vista.y) * vista.zoom - 1.;
                    if !edicao.para_cima {
                        return lugar.top(medida(topo));
                    }
                    let linhas = match edicao.parte {
                        Parte::Chave => 1,
                        Parte::Valor => linhas,
                    };
                    let fim = topo + linhas as f64 * ALTURA_DA_LINHA * zoom + 2.;
                    lugar.bottom(self.area.size.height - medida(fim))
                })
                .w(medida(largura * zoom + RECUO_DA_CAIXA))
                // Um clique na caixa não é um clique no Diagrama.
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_action(cx.listener(|visao, _: &Escape, window, cx| {
                    visao.fechar_edicao(cx);
                    window.focus(&visao.foco, cx);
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

/// O Campo novo entra em um objeto, e por isso precisa de chave.
fn em_objeto(conteudo: &Conteudo, lugar: Lugar) -> bool {
    let aberto = match lugar {
        Lugar::NoFim(aberto) => Some(aberto),
        Lugar::Antes(item) | Lugar::Depois(item) => conteudo.estrutura().pai(item),
    };
    aberto.is_some_and(|aberto| conteudo.item(aberto).tipo == Tipo::Objeto)
}

/// Na coluna dos valores do Nó ou, se a chave nova passa dela, depois da chave.
fn x_do_valor_novo(diagrama: &Diagrama, no: usize, novo: &Novo) -> f64 {
    let chave = novo.chave.as_ref().map_or(0, |chave| chave.chars().take(CHAVE_MOSTRADA).count());
    let depois_da_chave = diagrama.caixa(no).x + MARGEM + chave as f64 * COLUNA;
    let folga = if novo.chave.is_some() { 2. * RECUO_DA_CAIXA } else { 0. };
    diagrama.x_dos_valores(no).max(depois_da_chave + folga)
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
