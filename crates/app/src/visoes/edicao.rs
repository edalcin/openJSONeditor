//! Edição de uma chave ou de um valor no lugar em que aparece na Visão.

use super::{Visao, Visoes, desenho::ZOOM_DO_TEXTO, diagrama::Revelar};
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
/// Até onde a caixa passa da célula da Tabela para mostrar um texto longo.
const LARGURA_DE_UM_TEXTO: f64 = 420.;
/// Até quantas linhas a caixa cresce antes de rolar.
const LINHAS_DA_CAIXA: usize = 10;
/// Quanto da chave de um Campo novo aparece enquanto se digita o valor, em caracteres.
pub(super) const CHAVE_MOSTRADA: usize = 18;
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

/// Campo que só existe na Visão até ser confirmado.
#[derive(Clone)]
struct Novo {
    lugar: Lugar,
    novidade: Novidade,
    /// Chave já confirmada, enquanto se digita o valor.
    chave: Option<String>,
    /// Tipo do valor, em uma célula da Tabela. Ausente se ele vem do que se digita.
    tipo: Option<Tipo>,
}

#[derive(Clone)]
enum Editado {
    /// Item na versão mostrada no Diagrama.
    Item(usize),
    Novo(Novo),
}

/// Onde a caixa se abre na Visão, em pixels da tela.
struct Abertura {
    topo: f64,
    altura_da_linha: f64,
    /// Linhas que o texto já ocupa.
    exibidas: usize,
}

/// Onde a caixa aberta é desenhada na Visão, em pixels da tela.
struct Medidas {
    esquerda: f64,
    topo: f64,
    largura: f64,
    zoom: f64,
    /// Linhas que ela cobre.
    linhas: usize,
}

pub(super) struct Edicao {
    visao: Visao,
    editado: Editado,
    parte: Parte,
    original: String,
    /// A caixa cresce para cima.
    para_cima: bool,
    caixa: Entity<TextareaState>,
    falha: Option<FalhaAoEditar>,
    _eventos: Subscription,
}

impl Visoes {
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
        let abertura = match self.em_uso() {
            Visao::Arvore => self.abertura_na_arvore(item),
            Visao::Tabela => self.topo_na_tabela(item).map(em_uma_linha),
            Visao::Diagrama => diagrama.projecao().campo_do_item(item).map(|(no, campo)| {
                let exibidas = match parte {
                    Parte::Chave => 1,
                    Parte::Valor => diagrama.exibido(no, campo).valor.len().max(1),
                };
                self.abertura_no_diagrama(diagrama.topo_do_campo(no, campo), exibidas)
            }),
        };
        let Some(abertura) = abertura else { return };
        self.abrir_caixa(Editado::Item(item), parte, original, abertura, window, cx);
    }

    fn abertura_no_diagrama(&self, topo: f64, exibidas: usize) -> Abertura {
        let (y, zoom) = self.vista.map_or((0., 1.), |vista| (vista.y, vista.zoom));
        Abertura {
            topo: (topo - y) * zoom,
            altura_da_linha: ALTURA_DA_LINHA * zoom_da_caixa(zoom),
            exibidas,
        }
    }

    fn abertura_na_arvore(&self, item: usize) -> Option<Abertura> {
        let lugar = self.lugar_na_arvore(item)?;
        Some(em_uma_linha(lugar.y))
    }

    /// Abre a caixa sobre as linhas já exibidas.
    fn abrir_caixa(
        &mut self,
        editado: Editado,
        parte: Parte,
        original: String,
        Abertura { topo, altura_da_linha, exibidas }: Abertura,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Perto da borda de baixo, a caixa cresce para cima, para não sair da vista.
        let visao = self.em_uso();
        let altura = self.area_da_visao(visao).size.height.to_f64();
        let acima = topo / altura_da_linha + exibidas as f64;
        let abaixo = (altura - topo) / altura_da_linha;
        let para_cima = abaixo < LINHAS_DA_CAIXA as f64 && acima > abaixo;
        let cabem = if para_cima { acima } else { abaixo };
        let maximo = LINHAS_DA_CAIXA.min(cabem.max(0.) as usize).max(exibidas);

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
            visao,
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

    /// O que se pode inserir em relação ao alvo, na Visão das ações.
    pub(super) fn lugar_do_novo(
        &self,
        diagrama: &Diagrama,
        alvo: Alvo,
        onde: Onde,
    ) -> Option<Lugar> {
        let conteudo = diagrama.projecao().conteudo();
        let item = alvo.item();
        if self.em_uso() == Visao::Tabela {
            // Nela só se inserem linhas.
            let objeto = self.tabela.objeto_do_item(item)?;
            return match onde {
                Onde::Antes => Some(Lugar::Antes(objeto)),
                Onde::Depois => Some(Lugar::Depois(objeto)),
                Onde::Dentro => None,
            };
        }
        let lugar = match (alvo, onde) {
            (Alvo::Mais(_) | Alvo::Ocultos(_), _) | (Alvo::No(_), Onde::Antes | Onde::Depois) => {
                return None;
            }
            (_, Onde::Dentro) => matches!(conteudo.item(item).tipo, Tipo::Objeto | Tipo::Array)
                .then_some(Lugar::NoFim(item))?,
            (Alvo::Campo(_), onde) => {
                conteudo.estrutura().pai(item)?;
                if onde == Onde::Antes { Lugar::Antes(item) } else { Lugar::Depois(item) }
            }
        };
        let cabe = match self.em_uso() {
            Visao::Arvore | Visao::Tabela => true,
            Visao::Diagrama => vaga_no_diagrama(diagrama, lugar).is_some(),
        };
        cabe.then_some(lugar)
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
        let Some(lugar) = self.lugar_do_novo(&diagrama, alvo, onde) else { return };
        let na_tabela = self.em_uso() == Visao::Tabela;
        let novidade = if na_tabela { Novidade::Objeto } else { novidade };
        let novo = Novo { lugar, novidade, chave: None, tipo: None };
        let em_objeto = em_objeto(diagrama.projecao().conteudo(), lugar);
        if !em_objeto && novidade != Novidade::Valor {
            // Nada há para digitar.
            if let Err(falha) = self.gravar_novo(&novo, None, "", window, cx) {
                window.push_notification(Notification::warning(motivo(falha)), cx);
            }
            return;
        }
        match self.em_uso() {
            Visao::Arvore => self.abrir_vaga_na_arvore(lugar, cx),
            // Uma linha da Tabela é inserida de uma vez.
            Visao::Tabela => return,
            Visao::Diagrama => {
                let Some((no, antes_de)) = vaga_no_diagrama(&diagrama, lugar) else { return };
                self.documento.update(cx, |documento, cx| documento.abrir_vaga(no, antes_de, cx));
            }
        }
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
        if self.em_uso() == Visao::Arvore {
            let Some(topo) = self.mostrar_vaga_na_arvore(cx) else { return };
            let abertura = em_uma_linha(topo);
            let editado = Editado::Novo(novo);
            return self.abrir_caixa(editado, parte, String::new(), abertura, window, cx);
        }
        let vaga = self.documento.read(cx).diagrama().and_then(|diagrama| diagrama.vaga());
        let Some((_, vaga)) = vaga else { return };
        let visivel = self.vista.map(|vista| vista.visivel(self.area));
        if !visivel
            .is_some_and(|area| area.contem(vaga.x, vaga.y) && area.contem(vaga.x, vaga.baixo()))
        {
            self.mostrar(vaga, cx);
        }
        let abertura = self.abertura_no_diagrama(vaga.y, 1);
        self.abrir_caixa(Editado::Novo(novo), parte, String::new(), abertura, window, cx);
    }

    /// Abre a caixa na célula selecionada da Tabela, cujo objeto não tem a chave.
    pub(super) fn criar_na_celula(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let documento = self.documento.read(cx);
        if documento.erro().is_some() || !documento.mudancas().is_empty() {
            return;
        }
        let Some((objeto, coluna)) = self.celula_ausente(cx) else { return };
        if !coluna.criavel {
            return;
        }
        let novo = Novo {
            lugar: Lugar::NoFim(objeto),
            novidade: Novidade::Valor,
            chave: Some(coluna.nome.clone()),
            tipo: Some(coluna.tipo),
        };
        let Some(topo) = self.topo_na_tabela(objeto) else { return };
        let abertura = em_uma_linha(topo);
        self.abrir_caixa(Editado::Novo(novo), Parte::Valor, String::new(), abertura, window, cx);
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
        let valor = match (novo.novidade, novo.tipo) {
            (Novidade::Valor, Some(tipo)) => {
                edicao::valor_do_tipo(tipo, digitado).map_err(FalhaAoEditar::Recusada)?
            }
            (Novidade::Valor, None) => edicao::valor_digitado(digitado),
            (Novidade::Objeto, _) => "{}".to_owned(),
            (Novidade::Array, _) => "[]".to_owned(),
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
                self.focar(window, cx);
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
            Ok(()) => self.focar(window, cx),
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
                let intocado = digitado.is_empty() && (novo.chave.is_none() || novo.tipo.is_some());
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
            self.arvore.fechar_vaga();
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

    /// A chave já confirmada do Campo novo, enquanto se digita o valor.
    pub(super) fn chave_do_novo(&self) -> Option<&str> {
        match &self.edicao.as_ref()?.editado {
            Editado::Novo(novo) => novo.chave.as_deref(),
            Editado::Item(_) => None,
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

    /// Onde a caixa fica no Diagrama.
    fn medidas_no_diagrama(&self, edicao: &Edicao, cx: &App) -> Option<Medidas> {
        let vista = self.vista?;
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
        let caixa = diagrama.caixa(no);
        let margem = caixa.x + MARGEM;
        let (x, largura) = match edicao.parte {
            Parte::Chave => (margem, (dos_valores - margem).max(LARGURA_MINIMA_DA_CHAVE)),
            Parte::Valor => (dos_valores, (caixa.direita() - dos_valores).max(LARGURA_MINIMA)),
        };
        Some(Medidas {
            esquerda: (x - vista.x) * vista.zoom,
            topo: (topo - vista.y) * vista.zoom,
            largura,
            zoom: zoom_da_caixa(vista.zoom),
            linhas,
        })
    }

    /// Onde a caixa fica na Árvore.
    fn medidas_na_arvore(&self, edicao: &Edicao) -> Option<Medidas> {
        let (topo, da_chave, do_valor) = match &edicao.editado {
            Editado::Item(item) => self.colunas_na_arvore(*item)?,
            Editado::Novo(novo) => self.colunas_da_vaga(novo.chave.as_deref())?,
        };
        let livre = self.arvore.area.size.width.to_f64() - 2. * RECUO_DA_CAIXA;
        let (esquerda, largura) = match edicao.parte {
            Parte::Chave => (da_chave, (do_valor - da_chave).max(LARGURA_MINIMA_DA_CHAVE)),
            Parte::Valor => (do_valor, (livre - do_valor).max(LARGURA_MINIMA)),
        };
        Some(Medidas { esquerda, topo, largura, zoom: 1., linhas: 1 })
    }

    /// Onde a caixa fica na Tabela.
    fn medidas_na_tabela(&self, edicao: &Edicao) -> Option<Medidas> {
        let (item, chave) = match &edicao.editado {
            Editado::Item(item) => (*item, None),
            Editado::Novo(Novo { lugar: Lugar::NoFim(objeto), chave, .. }) => {
                (*objeto, chave.as_deref())
            }
            Editado::Novo(_) => return None,
        };
        let celula = self.celula_na_tabela(item, chave)?;
        // Um texto maior que a célula usa o espaço à direita dela.
        let escrito = edicao.original.chars().count() as f64 * COLUNA + 8. * RECUO_DA_CAIXA;
        let livre = self.tabela.area.size.width.to_f64() - celula.x;
        let largura = celula.largura.max(escrito.min(LARGURA_DE_UM_TEXTO)).max(LARGURA_MINIMA);
        Some(Medidas {
            esquerda: celula.x + 8.,
            topo: celula.y,
            largura: largura.min(livre.max(LARGURA_MINIMA)) - 8.,
            zoom: 1.,
            linhas: 1,
        })
    }

    pub(super) fn campo_em_edicao(
        &self,
        visao: Visao,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let edicao = self.edicao.as_ref().filter(|edicao| edicao.visao == visao)?;
        let Medidas { esquerda, topo, largura, zoom, linhas } = match visao {
            Visao::Diagrama => self.medidas_no_diagrama(edicao, cx)?,
            Visao::Arvore => self.medidas_na_arvore(edicao)?,
            Visao::Tabela => self.medidas_na_tabela(edicao)?,
        };
        let altura = self.area_da_visao(visao).size.height;
        let nome = match (edicao.parte, &edicao.editado) {
            (Parte::Chave, Editado::Novo(_)) => t!("edicao.chave_nova"),
            (Parte::Chave, Editado::Item(_)) => t!("edicao.chave"),
            (Parte::Valor, Editado::Novo(_)) => t!("edicao.valor_novo"),
            (Parte::Valor, Editado::Item(_)) => t!("edicao.valor"),
        };
        let medida = |valor: f64| px(valor as f32);
        let tema = cx.theme();
        Some(
            div()
                .absolute()
                .left(medida(esquerda - RECUO_DA_CAIXA))
                .map(|lugar| {
                    let topo = topo - 1.;
                    if !edicao.para_cima {
                        return lugar.top(medida(topo));
                    }
                    let linhas = match edicao.parte {
                        Parte::Chave => 1,
                        Parte::Valor => linhas,
                    };
                    let fim = topo + linhas as f64 * ALTURA_DA_LINHA * zoom + 2.;
                    lugar.bottom(altura - medida(fim))
                })
                .w(medida(largura * zoom + RECUO_DA_CAIXA))
                // Um clique na caixa não é um clique no Diagrama.
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_action(cx.listener(|visao, _: &Escape, window, cx| {
                    visao.fechar_edicao(cx);
                    visao.focar(window, cx);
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

/// Na Árvore e na Tabela, sem zoom.
fn em_uma_linha(topo: f64) -> Abertura {
    Abertura { topo, altura_da_linha: ALTURA_DA_LINHA, exibidas: 1 }
}

/// O Nó e o Campo antes do qual a linha de um item novo aparece no Diagrama.
fn vaga_no_diagrama(diagrama: &Diagrama, lugar: Lugar) -> Option<(usize, usize)> {
    let projecao = diagrama.projecao();
    match lugar {
        Lugar::Antes(item) => projecao.campo_do_item(item),
        Lugar::Depois(item) => projecao.campo_do_item(item).map(|(no, campo)| (no, campo + 1)),
        Lugar::NoFim(item) => match projecao.no_do_item(item) {
            // A linha dos Campos ocultos continua no fim.
            Some(no) => {
                let campos = projecao.nos()[no].campos.clone();
                let ultima = campos.clone().next_back();
                let dos_ocultos = ultima.filter(|&campo| {
                    matches!(projecao.campos()[campo].linha, Linha::Ocultos { .. })
                });
                Some((no, dos_ocultos.unwrap_or(campos.end)))
            }
            // Sem Nó próprio, a linha fica logo abaixo do Campo.
            None => projecao.campo_do_item(item).map(|(no, campo)| (no, campo + 1)),
        },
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
