//! A Visão em Tabela: um array de objetos, com uma linha por objeto e uma coluna por chave.

use super::{
    Visao, Visoes,
    arvore::com_sublinhado,
    busca::TOPO,
    selecao::{com_violacoes, nome_do_tipo},
};
use crate::{documento::DiagramaTrocado, tema::CoresDoDiagrama};
use gpui_kit::{
    component::{ActiveTheme as _, live_region::LiveRegion, scroll::Scrollbar},
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    analise::Tipo,
    arvore::alvo_do_item,
    busca::Resultados,
    conteudo::{Conteudo, acompanhar},
    layout::{ALTURA_DA_LINHA, COLUNA, FONTE, Retangulo},
    selecao::{Alvo, Direcao},
    tabela::{Coluna, DoItem, Lugar, Tabela, array_do_item, primeiro_array},
};
use rust_i18n::t;
use std::{collections::HashMap, ops::Range, sync::Arc};

/// De cada lado do texto de uma célula.
const MARGEM: f64 = 8.;
/// O que uma coluna tem além do maior valor: as margens, a borda e a sobra do arredondamento.
const FORA_DO_VALOR: f64 = 2. * MARGEM + 3.;
const ALTURA_DO_CABECALHO: f64 = 26.;
/// Quanto de um valor vai para a célula, que o corta onde ela termina.
const VALOR_NA_CELULA: usize = 100;
const FAIXA_DO_ACHADO: f64 = 4.;
/// Espaço da faixa de aviso no alto da Tabela.
const ALTURA_DA_FAIXA: f64 = 32.;
const ALTURA_DO_RODAPE: f32 = 38.;

pub(super) struct VisaoEmTabela {
    /// Ausente se a Visão está desligada, ou se não há um array de objetos.
    tabela: Option<Tabela>,
    /// Onde cada coluna começa, em pixels, e onde a última termina.
    inicios: Vec<f64>,
    /// Largura de cada coluna do array mostrado, em caracteres. Só cresce, para uma edição não
    /// deslocar as colunas que estão sendo usadas.
    larguras: HashMap<String, usize>,
    /// A versão do Documento que as linhas mostram.
    conteudo: Option<Arc<Conteudo>>,
    /// O último array mostrado, também se agora ele não pode ser.
    array: Option<usize>,
    /// A Seleção está em um array que a Tabela não mostra.
    em_outro_array: bool,
    /// Coluna da célula selecionada, quando o objeto selecionado não tem a chave dela.
    ausente: Option<String>,
    /// Cursor do Texto, em uma posição dessa versão.
    cursor: Option<usize>,
    /// Onde as linhas foram desenhadas na janela.
    pub area: Bounds<Pixels>,
    /// Altura de uma linha na tela, que a escala do Windows arredonda para pixels inteiros.
    altura_da_linha: f64,
    pub foco: FocusHandle,
    pub foco_do_painel: FocusHandle,
    rolagem: UniformListScrollHandle,
}

impl VisaoEmTabela {
    pub fn nova(cx: &App) -> Self {
        Self {
            tabela: None,
            inicios: vec![],
            larguras: HashMap::new(),
            conteudo: None,
            array: None,
            em_outro_array: false,
            ausente: None,
            cursor: None,
            area: Bounds::default(),
            altura_da_linha: ALTURA_DA_LINHA,
            foco: cx.focus_handle().tab_stop(true),
            foco_do_painel: cx.focus_handle(),
            rolagem: UniformListScrollHandle::new(),
        }
    }

    /// A célula sem chave e o cursor só valem até a próxima Seleção.
    pub fn esquecer_cursor(&mut self) {
        self.cursor = None;
        self.ausente = None;
    }

    fn largura(&self) -> f64 {
        self.area.size.width.to_f64()
    }

    /// Largura da coluna com o número da linha, que não rola.
    fn largura_do_numero(&self) -> f64 {
        self.inicios.first().copied().unwrap_or_default()
    }

    fn largura_total(&self) -> f64 {
        self.inicios.last().copied().unwrap_or_default()
    }

    /// Quanto as linhas estão deslocadas, para a esquerda e para cima.
    fn rolado(&self) -> (f64, f64) {
        let rolado = self.rolagem.0.borrow().base_handle.offset();
        (-rolado.x.to_f64(), -rolado.y.to_f64())
    }

    /// As colunas que aparecem, ao menos em parte.
    fn colunas_a_vista(&self) -> Range<usize> {
        let quantas = self.inicios.len().saturating_sub(1);
        let x = self.rolado().0;
        let primeira = self.inicios.partition_point(|&inicio| inicio <= x).saturating_sub(1);
        // Antes de conhecer a largura, nenhuma linha está na tela.
        let depois = self.inicios.partition_point(|&inicio| inicio < x + self.largura());
        primeira.min(quantas)..depois.min(quantas)
    }

    fn mostrar_array(&mut self) {
        self.tabela = match (&self.conteudo, self.array) {
            (Some(conteudo), Some(array)) => Tabela::nova(conteudo, array),
            _ => None,
        };
        self.inicios.clear();
        let Some(tabela) = &self.tabela else { return };
        let algarismos = tabela.quantas_linhas().to_string().len();
        let mut inicio = algarismos.max(2) as f64 * COLUNA + FORA_DO_VALOR;
        for coluna in tabela.colunas() {
            self.inicios.push(inicio);
            let largura = self.larguras.entry(titulo(coluna)).or_default();
            *largura = coluna.largura.max(*largura);
            inicio += *largura as f64 * COLUNA + FORA_DO_VALOR;
        }
        self.inicios.push(inicio.ceil());
    }

    /// Rola só o necessário para a célula aparecer.
    fn rolar_ate(&self, lugar: Lugar) {
        let (largura, altura) = (self.largura(), self.area.size.height.to_f64());
        let Some(tabela) = self.tabela.as_ref().filter(|_| altura > 0.) else { return };
        let (x, y) = self.rolado();
        let ajustar = |rolado: f64, inicio: f64, fim: f64, a_vista: f64, total: f64| {
            rolado.max(fim - a_vista).min(inicio).min(total - a_vista).max(0.)
        };
        let folga = self.altura_da_linha;
        let topo = lugar.linha as f64 * self.altura_da_linha;
        let total = tabela.quantas_linhas() as f64 * self.altura_da_linha;
        let y = ajustar(y, topo - folga, topo + 2. * folga, altura, total);
        let x = lugar.coluna.map_or(x, |coluna| {
            // O número da linha cobre o começo da vista.
            let inicio = self.inicios[coluna] - self.largura_do_numero();
            ajustar(x, inicio, self.inicios[coluna + 1], largura, self.largura_total())
        });
        let rolagem = &self.rolagem.0.borrow().base_handle;
        rolagem.set_offset(point(px(-x as f32), px(-y as f32)));
    }

    /// Lugar da célula ou da linha em pixels, a partir do canto das linhas, também fora da vista.
    fn area_do_lugar(&self, lugar: Lugar) -> Retangulo {
        let (x, y) = self.rolado();
        let (inicio, fim) = match lugar.coluna {
            Some(coluna) => (self.inicios[coluna] - x, self.inicios[coluna + 1] - x),
            None => (0., self.largura().min(self.largura_total())),
        };
        Retangulo {
            x: inicio,
            y: lugar.linha as f64 * self.altura_da_linha - y,
            largura: fim - inicio,
            altura: ALTURA_DA_LINHA,
        }
    }

    /// Onde está o item, se ele é um objeto ou um Campo da Tabela, e não algo dentro dele.
    fn lugar_exato(&self, item: usize) -> Option<Lugar> {
        let tabela = self.tabela.as_ref()?;
        let lugar = tabela.lugar(self.conteudo.as_ref()?, item)?;
        let mostrado = match lugar.coluna {
            Some(coluna) => tabela.campo(lugar.linha, coluna),
            None => tabela.objeto(lugar.linha),
        };
        (mostrado == Some(item)).then_some(lugar)
    }

    pub fn mostra(&self, item: usize) -> bool {
        self.lugar_exato(item).is_some()
    }

    /// O objeto da linha em que o item está.
    pub fn objeto_do_item(&self, item: usize) -> Option<usize> {
        let tabela = self.tabela.as_ref()?;
        tabela.objeto(tabela.lugar(self.conteudo.as_ref()?, item)?.linha)
    }
}

/// O nome da coluna, com o número da repetição.
fn titulo(coluna: &Coluna) -> String {
    match coluna.repeticao {
        0 => coluna.nome.clone(),
        repeticao => format!("{} ({})", coluna.nome, repeticao + 1),
    }
}

impl Visoes {
    /// Leva a Tabela à versão nova do Documento, com o mesmo array.
    pub(super) fn acompanhar_tabela(&mut self, troca: &DiagramaTrocado, cx: &App) {
        let diagrama = self.documento.read(cx).diagrama();
        let novo = diagrama.map(|diagrama| diagrama.projecao().conteudo().clone());
        let tabela = &mut self.tabela;
        let antigo = std::mem::replace(&mut tabela.conteudo, novo);
        match (&antigo, &tabela.conteudo) {
            // Recolher e abrir Lotes no Diagrama não muda o Documento.
            (Some(antigo), Some(novo)) if Arc::ptr_eq(antigo, novo) => return,
            (Some(antigo), Some(novo)) => {
                tabela.array =
                    tabela.array.and_then(|array| acompanhar(array, antigo, novo, &troca.mudancas));
            }
            _ => tabela.array = None,
        }
        self.refazer_tabela(cx);
    }

    /// Monta a Tabela, se ela está ligada. Desligada, ela não ocupa memória.
    pub(super) fn refazer_tabela(&mut self, cx: &App) {
        self.tabela.tabela = None;
        if self.ligada(Visao::Tabela) {
            self.tabela.mostrar_array();
            self.escolher_array(cx);
        }
    }

    /// Passa ao array que contém a Seleção.
    fn escolher_array(&mut self, cx: &App) {
        let selecionado = match *self.documento.read(cx).selecao() {
            [alvo] => Some(alvo.item()),
            _ => None,
        };
        let na_tabela = self.em_uso() == Visao::Tabela;
        let tabela = &mut self.tabela;
        let Some(conteudo) = tabela.conteudo.clone() else { return };
        let selecionado = selecionado.filter(|&item| item < conteudo.estrutura().quantos_itens());
        if let Some(item) = selecionado {
            // Selecionar na Tabela uma célula com outro array não troca a Tabela por ele.
            let ja_mostra = |mostrada: &Tabela| mostrada.lugar(&conteudo, item).is_some();
            if na_tabela && tabela.tabela.as_ref().is_some_and(ja_mostra) {
                tabela.em_outro_array = false;
                return;
            }
            let do_item = array_do_item(&conteudo, item);
            tabela.em_outro_array = do_item == DoItem::DeOutros;
            if let DoItem::DeObjetos(array) = do_item
                && tabela.array != Some(array)
            {
                tabela.array = Some(array);
                tabela.larguras.clear();
            }
        }
        if tabela.array.is_none() {
            tabela.array = primeiro_array(&conteudo);
            tabela.larguras.clear();
        }
        if tabela.tabela.as_ref().map(Tabela::array) != tabela.array {
            tabela.mostrar_array();
            tabela.rolagem.0.borrow().base_handle.set_offset(Point::default());
        }
    }

    /// Mostra o array que contém a Seleção, se ela é uma só, e rola até ela.
    pub(super) fn mostrar_na_tabela(&mut self, cx: &mut Context<Self>) {
        if !self.ligada(Visao::Tabela) {
            return;
        }
        self.escolher_array(cx);
        if let Some(lugar) = self.lugar_na_tabela(cx) {
            self.tabela.rolar_ate(lugar);
        }
        cx.notify();
    }

    /// A célula ou a linha com a Seleção, se ela é uma só.
    fn lugar_na_tabela(&self, cx: &App) -> Option<Lugar> {
        let &[alvo] = self.documento.read(cx).selecao() else { return None };
        if self.tabela.em_outro_array {
            return None;
        }
        let mostrada = self.tabela.tabela.as_ref()?;
        let lugar = mostrada.lugar(self.tabela.conteudo.as_ref()?, alvo.item())?;
        let coluna = lugar.coluna.or_else(|| self.coluna_ausente(lugar.linha));
        Some(Lugar { coluna, ..lugar })
    }

    /// A coluna da célula sem chave que está selecionada na linha.
    fn coluna_ausente(&self, linha: usize) -> Option<usize> {
        let (mostrada, nome) = (self.tabela.tabela.as_ref()?, self.tabela.ausente.as_ref()?);
        let coluna = mostrada.colunas().iter().position(|coluna| titulo(coluna) == *nome)?;
        mostrada.campo(linha, coluna).is_none().then_some(coluna)
    }

    /// A célula selecionada na Tabela, quando o objeto dela não tem a chave.
    pub(super) fn celula_ausente(&self, cx: &App) -> Option<(usize, &Coluna)> {
        let Lugar { linha, coluna } = self.lugar_na_tabela(cx)?;
        let mostrada = self.tabela.tabela.as_ref()?;
        let coluna = coluna.filter(|&coluna| mostrada.campo(linha, coluna).is_none())?;
        Some((mostrada.objeto(linha)?, &mostrada.colunas()[coluna]))
    }

    /// Depois de apagar o Campo, a célula dele continua selecionada.
    pub(super) fn deixar_ausente(&mut self, item: usize) {
        let lugar = self.tabela.lugar_exato(item);
        let coluna = lugar.and_then(|lugar| lugar.coluna);
        let mostrada = self.tabela.tabela.as_ref();
        self.tabela.ausente =
            coluna.zip(mostrada).map(|(coluna, mostrada)| titulo(&mostrada.colunas()[coluna]));
    }

    /// Marca a célula com o cursor do Texto. Com `mover`, rola até ela, se é outra.
    pub(super) fn marcar_na_tabela(&mut self, posicao: usize, mover: bool, cx: &mut Context<Self>) {
        let anterior = self.lugar_do_cursor();
        self.tabela.cursor = Some(posicao);
        let lugar = self.lugar_do_cursor();
        if lugar != anterior {
            if let Some(lugar) = lugar.filter(|_| mover) {
                self.tabela.rolar_ate(lugar);
            }
            cx.notify();
        }
    }

    fn lugar_do_cursor(&self) -> Option<Lugar> {
        let VisaoEmTabela { tabela, conteudo, cursor, .. } = &self.tabela;
        tabela.as_ref()?.lugar_da_posicao(conteudo.as_ref()?, (*cursor)?)
    }

    fn selecionar_o_lugar(&mut self, lugar: Lugar, cx: &mut Context<Self>) {
        let (Some(mostrada), Some(conteudo)) = (&self.tabela.tabela, &self.tabela.conteudo) else {
            return;
        };
        let Some(objeto) = mostrada.objeto(lugar.linha) else { return };
        let campo = lugar.coluna.and_then(|coluna| mostrada.campo(lugar.linha, coluna));
        let alvo = alvo_do_item(conteudo, campo.unwrap_or(objeto));
        let coluna = lugar.coluna.filter(|_| campo.is_none());
        let ausente = coluna.map(|coluna| titulo(&mostrada.colunas()[coluna]));
        self.selecionar(alvo, cx);
        if ausente.is_some() {
            self.tabela.ausente = ausente;
            self.tabela.rolar_ate(lugar);
        }
    }

    /// Seleciona a linha com o cursor do Texto ou, se não há, a primeira.
    pub(super) fn selecionar_na_tabela(&mut self, cx: &mut Context<Self>) {
        self.tabela.cursor = self.documento.read(cx).cursor(cx);
        let lugar = self.lugar_do_cursor().unwrap_or(Lugar { linha: 0, coluna: None });
        self.selecionar_o_lugar(lugar, cx);
    }

    /// `↑` e `↓` passam às linhas vizinhas, e `←` e `→`, às colunas. Antes da primeira coluna está
    /// a linha inteira.
    pub(super) fn seta_na_tabela(&mut self, direcao: Direcao, cx: &mut Context<Self>) {
        let Some(Lugar { linha, coluna }) = self.lugar_na_tabela(cx) else {
            if self.documento.read(cx).selecao().len() <= 1 {
                self.selecionar_na_tabela(cx);
            }
            return;
        };
        let Some(mostrada) = &self.tabela.tabela else { return };
        let (linhas, colunas) = (mostrada.quantas_linhas(), mostrada.colunas().len());
        let destino = match direcao {
            Direcao::Acima if linha > 0 => Lugar { linha: linha - 1, coluna },
            Direcao::Abaixo if linha + 1 < linhas => Lugar { linha: linha + 1, coluna },
            Direcao::Fora if coluna.is_some() => {
                Lugar { linha, coluna: coluna.and_then(|coluna| coluna.checked_sub(1)) }
            }
            Direcao::Dentro => {
                let seguinte = coluna.map_or(0, |coluna| coluna + 1);
                if seguinte >= colunas {
                    return;
                }
                Lugar { linha, coluna: Some(seguinte) }
            }
            _ => return,
        };
        self.selecionar_o_lugar(destino, cx);
    }

    /// Da célula, passa à linha. Informa se havia uma célula.
    pub(super) fn subir_na_tabela(&mut self, cx: &mut Context<Self>) -> bool {
        let lugar = self.lugar_na_tabela(cx).filter(|lugar| lugar.coluna.is_some());
        if let Some(lugar) = lugar {
            self.selecionar_o_lugar(Lugar { coluna: None, ..lugar }, cx);
        }
        lugar.is_some()
    }

    /// Teclas úteis para a célula ou a linha selecionada.
    pub(super) fn dica_da_tabela(&self, cx: &App) -> std::borrow::Cow<'static, str> {
        let Some(lugar) = self.lugar_na_tabela(cx) else {
            return t!("tabela.dicas_sem_selecao");
        };
        match (self.celula_ausente(cx), lugar.coluna) {
            (Some((_, coluna)), _) if !coluna.criavel => t!("tabela.dicas_da_repetida"),
            (Some(_), _) => t!("tabela.dicas_da_ausente"),
            (None, Some(_)) => t!("tabela.dicas_da_celula"),
            (None, None) => t!("tabela.dicas_da_linha"),
        }
    }

    /// `Enter` edita a célula, também uma sem chave.
    pub(super) fn entrar_na_tabela(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.lugar_na_tabela(cx) {
            Some(lugar) => self.editar_celula(lugar, window, cx),
            None if self.documento.read(cx).selecao().len() <= 1 => self.selecionar_na_tabela(cx),
            None => {}
        }
    }

    fn editar_celula(&mut self, lugar: Lugar, window: &mut Window, cx: &mut Context<Self>) {
        self.tabela.rolar_ate(lugar);
        let Some(mostrada) = &self.tabela.tabela else { return };
        let Some(coluna) = lugar.coluna else { return };
        match mostrada.campo(lugar.linha, coluna) {
            // De algo dentro da célula, `Enter` nada edita.
            Some(item) => {
                if let Some((diagrama, alvo)) = self.alvo_da_visao(Visao::Tabela, cx)
                    && alvo.item() == item
                {
                    self.editar(&diagrama, item, super::edicao::Parte::Valor, window, cx);
                }
            }
            None => self.criar_na_celula(window, cx),
        }
    }

    /// Topo da linha do item, também fora da vista.
    pub(super) fn topo_na_tabela(&self, item: usize) -> Option<f64> {
        Some(self.tabela.area_do_lugar(self.tabela.lugar_exato(item)?).y)
    }

    /// Lugar da célula em edição: a de um Campo ou, no objeto, a da chave que ele não tem.
    pub(super) fn celula_na_tabela(&self, item: usize, chave: Option<&str>) -> Option<Retangulo> {
        let mut lugar = self.tabela.lugar_exato(item)?;
        if let Some(chave) = chave {
            let colunas = self.tabela.tabela.as_ref()?.colunas();
            let da_chave = |coluna: &Coluna| coluna.repeticao == 0 && coluna.nome == chave;
            lugar.coluna = Some(colunas.iter().position(da_chave)?);
        }
        Some(self.tabela.area_do_lugar(lugar))
    }

    /// Lugar da Seleção. Ausente se ela está fora da vista.
    pub(super) fn area_da_selecao_na_tabela(&self, cx: &App) -> Option<Retangulo> {
        let lugar = self.tabela.area_do_lugar(self.lugar_na_tabela(cx)?);
        let area = Retangulo {
            x: 0.,
            y: 0.,
            largura: self.tabela.largura(),
            altura: self.tabela.area.size.height.to_f64(),
        };
        lugar.encosta(area).then_some(lugar)
    }

    /// Se o valor não cabe na célula, informa se ela está na metade de baixo da Tabela.
    pub(super) fn valor_cortado_na_tabela(&self, item: usize, cx: &App) -> Option<bool> {
        let lugar = self.tabela.area_do_lugar(self.tabela.lugar_exato(item)?);
        let cabem = ((lugar.largura - FORA_DO_VALOR) / COLUNA).round() as usize;
        let diagrama = self.documento.read(cx).diagrama()?;
        let conteudo = self.tabela.conteudo.as_ref()?;
        let mostrado = diagrama.em_uma_linha(conteudo, item, VALOR_NA_CELULA);
        let cortado = mostrado.chars().count() > cabem;
        cortado.then(|| lugar.y > self.tabela.area.size.height.to_f64() / 2.)
    }

    fn clicar_na_celula(
        &mut self,
        lugar: Lugar,
        evento: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focar_visao(Visao::Tabela, window, cx);
        if evento.modifiers.shift {
            // Uma chave que não existe não entra em uma Seleção de vários.
            if let Some(alvo) = self.alvo_do_lugar(lugar) {
                self.somar_a_selecao(Some(alvo), true, cx);
            }
        } else if evento.click_count == 2 {
            self.editar_celula(lugar, window, cx);
        } else {
            self.selecionar_o_lugar(lugar, cx);
        }
    }

    /// O que está no lugar. Ausente se o objeto não tem a chave.
    fn alvo_do_lugar(&self, Lugar { linha, coluna }: Lugar) -> Option<Alvo> {
        let mostrada = self.tabela.tabela.as_ref()?;
        let item = match coluna {
            Some(coluna) => mostrada.campo(linha, coluna)?,
            None => mostrada.objeto(linha)?,
        };
        Some(alvo_do_item(self.tabela.conteudo.as_ref()?, item))
    }

    fn clicar_com_o_direito_na_celula(
        &mut self,
        lugar: Lugar,
        evento: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focar_visao(Visao::Tabela, window, cx);
        // Sobre uma Seleção múltipla, o menu é o dela.
        let selecao = self.documento.read(cx).selecao();
        let na_selecao = selecao.len() > 1
            && self
                .alvo_do_lugar(lugar)
                .is_some_and(|alvo| selecao.iter().any(|outro| outro.item() == alvo.item()));
        if !na_selecao {
            self.selecionar_o_lugar(lugar, cx);
        }
        let posicao = evento.position;
        cx.defer_in(window, move |visao, window, cx| visao.abrir_menu(posicao, window, cx));
    }

    /// Uma parte da linha que se pode clicar.
    fn celula(
        &self,
        id: impl Into<ElementId>,
        lugar: Lugar,
        x: f64,
        largura: f64,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .absolute()
            .top_0()
            .left(px(x as f32))
            .w(px(largura as f32))
            .h(px(ALTURA_DA_LINHA as f32))
            .px(px(MARGEM as f32))
            .border_r_1()
            .border_color(cx.theme().border)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |visao, evento, window, cx| {
                    // Senão a Tabela tomaria o foco da caixa de edição.
                    cx.stop_propagation();
                    window.prevent_default();
                    visao.clicar_na_celula(lugar, evento, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |visao, evento, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    visao.clicar_com_o_direito_na_celula(lugar, evento, window, cx);
                }),
            )
    }

    fn linha_da_tabela(
        &self,
        linha: usize,
        resultados: &Resultados,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let estado = &self.tabela;
        let (mostrada, conteudo) = (estado.tabela.as_ref()?, estado.conteudo.as_ref()?);
        let objeto = mostrada.objeto(linha)?;
        let documento = self.documento.read(cx);
        let diagrama = documento.diagrama()?;
        let (cores, tema) = (CoresDoDiagrama::do_tema(cx), cx.theme());
        let violacoes = documento.violacoes().cloned().unwrap_or_default();
        let selecionado = |item: usize| documento.selecao().iter().any(|alvo| alvo.item() == item);
        let atual = self.lugar_na_tabela(cx).filter(|atual| atual.linha == linha);
        let cursor = self.lugar_do_cursor().filter(|cursor| cursor.linha == linha);
        let coluna_atual = atual.and_then(|atual| atual.coluna);
        let inteira = selecionado(objeto) && coluna_atual.is_none();
        let faixa = || {
            // A faixa distingue o resultado sem depender só da cor do fundo.
            let faixa = div().absolute().left_0().top_0().h_full();
            faixa.w(px(FAIXA_DO_ACHADO as f32)).bg(cores.achado)
        };

        let a_vista = estado.colunas_a_vista();
        let mut campos = vec![None; a_vista.len()];
        for celula in mostrada.celulas(linha) {
            if a_vista.contains(&celula.coluna) {
                campos[celula.coluna - a_vista.start] = Some(celula.item);
            }
        }
        let celulas = a_vista.zip(campos).map(|(coluna, campo)| {
            let (inicio, fim) = (estado.inicios[coluna], estado.inicios[coluna + 1]);
            let lugar = Lugar { linha, coluna: Some(coluna) };
            let nome = titulo(&mostrada.colunas()[coluna]);
            let atual = coluna_atual == Some(coluna);
            let com_cursor = cursor.is_some_and(|cursor| cursor.coluna == Some(coluna));
            let achado = campo.is_some_and(|campo| resultados.posicao(campo).is_some());
            let marcada = campo.is_some_and(selecionado) || (atual && campo.is_none());
            let fundo = if marcada {
                Some(cores.destaque.opacity(0.22))
            } else if achado {
                Some(cores.fundo_do_achado)
            } else if atual || com_cursor {
                Some(cores.destaque.opacity(0.09))
            } else {
                campo.is_none().then(|| tema.muted.opacity(0.5))
            };
            let id: ElementId = match campo {
                Some(campo) => ("celula", campo).into(),
                None => SharedString::from(format!("ausente-{linha}-{coluna}")).into(),
            };
            let celula = self
                .celula(id, lugar, inicio, fim - inicio, cx)
                .role(Role::GridCell)
                .aria_column_index(coluna + 2)
                .aria_selected(marcada)
                .when(atual, |celula| celula.aria_active_descendant())
                .when_some(fundo, |celula, fundo| celula.bg(fundo))
                .when(achado, |celula| celula.child(faixa()));
            let celula = match campo {
                None => celula.aria_label(t!("tabela.ausente", nome = nome).to_string()),
                Some(campo) => {
                    let tipo = conteudo.item(campo).tipo;
                    let cor = match tipo {
                        Tipo::Texto if conteudo.valor(campo) == "\"\"" => cores.esmaecido,
                        Tipo::Texto => cores.texto,
                        Tipo::Numero => cores.numero,
                        Tipo::Booleano => cores.booleano,
                        Tipo::Nulo => cores.nulo,
                        Tipo::Objeto | Tipo::Array => cores.resumo,
                    };
                    let valor = diagrama.em_uma_linha(conteudo, campo, VALOR_NA_CELULA);
                    let descricao =
                        t!("tabela.celula", nome = nome, valor = valor, tipo = nome_do_tipo(tipo));
                    let escondidos = resultados.quantos_em(conteudo.estrutura().dentro(campo));
                    let do_item = violacoes.do_item(campo);
                    let dentro = conteudo.estrutura().dentro(campo);
                    let violada = !do_item.is_empty() || !violacoes.em(dentro).is_empty();
                    let quantos = (escondidos > 0).then(|| {
                        div()
                            .flex_none()
                            .ml_1()
                            .my(px(3.))
                            .px(px(4.))
                            .rounded_md()
                            .bg(cores.fundo_do_achado)
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(cores.texto_do_cabecalho)
                            .child(escondidos.to_string())
                    });
                    celula
                        .aria_label(com_violacoes(descricao.into(), do_item))
                        .flex()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(cor)
                                .when(violada, |valor| com_sublinhado(valor, cores.violacao))
                                .child(valor),
                        )
                        .children(quantos)
                }
            };
            if !atual || self.edicao.is_some() {
                return celula;
            }
            // O contorno distingue a célula atual da linha, também sem distinguir as cores.
            celula.child(div().absolute().inset_0().border_1().border_color(cores.destaque))
        });
        let celulas: Vec<_> = celulas.collect();

        let achado = resultados.posicao(objeto).is_some();
        let numero = self
            .celula(
                ("linha", objeto),
                Lugar { linha, coluna: None },
                estado.rolado().0,
                estado.largura_do_numero(),
                cx,
            )
            .role(Role::RowHeader)
            .aria_label(com_violacoes(
                t!("tabela.linha", numero = linha, total = mostrada.quantas_linhas()).into(),
                violacoes.do_item(objeto),
            ))
            .aria_selected(inteira)
            .when(inteira && atual.is_some(), |numero| numero.aria_active_descendant())
            // Cobre as células que passam por trás dele.
            .bg(if achado { cores.fundo_do_achado } else { tema.muted })
            .text_color(if inteira || atual.is_some() { cores.chave } else { cores.esmaecido })
            .text_right()
            .when(achado, |numero| numero.child(faixa()))
            .child(
                div()
                    .when(!violacoes.do_item(objeto).is_empty(), |numero| {
                        com_sublinhado(numero, cores.violacao)
                    })
                    .child(linha.to_string()),
            );
        let fundo = if inteira {
            Some(cores.destaque.opacity(0.22))
        } else {
            let com_cursor = cursor.is_some_and(|cursor| cursor.coluna.is_none());
            (atual.is_some() || com_cursor).then(|| cores.destaque.opacity(0.05))
        };
        Some(
            div()
                .id(("objeto", objeto))
                .role(Role::Row)
                .aria_row_index(linha + 2)
                .relative()
                .w(px(estado.largura_total() as f32))
                .h(px(ALTURA_DA_LINHA as f32))
                .whitespace_nowrap()
                .border_b_1()
                .border_color(tema.border.opacity(0.5))
                .when_some(fundo, |linha, fundo| linha.bg(fundo))
                .children(celulas)
                .child(numero)
                .into_any_element(),
        )
    }

    fn cabecalho_da_tabela(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let estado = &self.tabela;
        let mostrada = estado.tabela.as_ref()?;
        let (cores, tema) = (CoresDoDiagrama::do_tema(cx), cx.theme());
        let x = estado.rolado().0;
        let titulo_em = |id: ElementId, inicio: f64, fim: f64| {
            div()
                .id(id)
                .role(Role::ColumnHeader)
                .absolute()
                .top_0()
                .left(px(inicio as f32))
                .w(px((fim - inicio) as f32))
                .h_full()
                .px(px(MARGEM as f32))
                .border_r_1()
                .border_color(tema.border)
                .bg(tema.muted)
                .truncate()
        };
        let colunas = estado.colunas_a_vista().map(|indice| {
            let coluna = &mostrada.colunas()[indice];
            let (inicio, fim) = (estado.inicios[indice] - x, estado.inicios[indice + 1] - x);
            titulo_em(("coluna", indice).into(), inicio, fim)
                .aria_label(titulo(coluna))
                .aria_column_index(indice + 2)
                .text_color(cores.chave)
                .child(titulo(coluna))
        });
        let colunas: Vec<_> = colunas.collect();
        let do_numero = titulo_em("coluna-do-numero".into(), 0., estado.largura_do_numero());
        Some(
            div()
                .id("cabecalho-da-tabela")
                .role(Role::Row)
                .aria_row_index(1)
                .relative()
                .flex_none()
                .w_full()
                .h(px(ALTURA_DO_CABECALHO as f32))
                .overflow_hidden()
                .border_b_1()
                .border_color(tema.border)
                .bg(tema.muted)
                .font_family("Consolas")
                .text_size(px(FONTE as f32))
                .line_height(px(ALTURA_DO_CABECALHO as f32))
                .whitespace_nowrap()
                .children(colunas)
                .child(
                    do_numero
                        .aria_label(t!("tabela.numero"))
                        .aria_column_index(1)
                        .text_right()
                        .text_color(cores.esmaecido)
                        .child("#"),
                ),
        )
    }

    /// Na falta de um array de objetos, o que fazer para ver um.
    fn sem_tabela(&self, cx: &Context<Self>) -> Div {
        let centro = div().absolute().inset_0().flex().items_center().justify_center();
        if self.vazio(cx) {
            let botoes = Self::botoes_de_comecar(cx);
            return centro.child(botoes.on_any_mouse_down(|_, _, cx| cx.stop_propagation()));
        }
        let aviso = LiveRegion::new("sem-array", t!("tabela.sem_array").to_string());
        centro.text_color(cx.theme().muted_foreground).child(aviso)
    }

    pub(super) fn painel_da_tabela(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let congelada = self.documento.read(cx).erro().is_some();
        let com_faixa = self.com_faixa(Visao::Tabela, cx);
        let coberto = match self.coberto(Visao::Tabela, cx) {
            0. if com_faixa => ALTURA_DA_FAIXA,
            0. => 0.,
            da_busca => da_busca + TOPO,
        };
        let mostrada = self.tabela.tabela.as_ref().filter(|_| !self.tabela.em_outro_array);
        let quantas = mostrada.map_or(0, Tabela::quantas_linhas);
        let (linhas, colunas) = (quantas + 1, mostrada.map_or(0, |t| t.colunas().len()) + 1);
        let com_tabela = mostrada.is_some();
        let visao = cx.entity();
        // Depois das linhas, para já conhecer a altura delas.
        let medida = canvas(
            move |area, window, cx| {
                visao.update(cx, |visao, cx| {
                    let tabela = &mut visao.tabela;
                    let medida = tabela.rolagem.0.borrow().last_item_size;
                    let altura = match medida {
                        Some(medida) if quantas > 0 => {
                            medida.contents.height.to_f64() / quantas as f64
                        }
                        _ => tabela.altura_da_linha,
                    };
                    let mudou = tabela.area.size != area.size
                        || (tabela.altura_da_linha - altura).abs() > 0.01;
                    (tabela.area, tabela.altura_da_linha) = (area, altura);
                    if mudou {
                        // As colunas à vista e a caixa de edição dependem do tamanho.
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full();
        let lista = com_tabela.then(|| {
            uniform_list(
                "linhas-da-tabela",
                quantas,
                cx.processor(|visao, visiveis: Range<usize>, _, cx| {
                    let resultados = visao.resultados(cx).unwrap_or_default();
                    visiveis
                        .filter_map(|linha| visao.linha_da_tabela(linha, &resultados, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.tabela.rolagem)
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .size_full()
            .font_family("Consolas")
            .text_size(px(FONTE as f32))
            .line_height(px(ALTURA_DA_LINHA as f32))
        });
        let tela = div()
            .id("tabela")
            .role(Role::Grid)
            .aria_label(t!("tabela.nome"))
            .aria_row_count(linhas)
            .aria_column_count(colunas)
            // Na caixa de edição, as teclas são dela.
            .when(self.edicao.is_none(), |tela| tela.key_context(Visao::Tabela.contexto()))
            .track_focus(&self.tabela.foco)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            // Fora das células, o clique limpa a Seleção.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|visao, _, window, cx| {
                    visao.focar_visao(Visao::Tabela, window, cx);
                    visao.somar_a_selecao(None, false, cx);
                }),
            );
        let tela = Self::com_acoes(tela, cx)
            .children(lista)
            .child(medida)
            .when(congelada, |tela| {
                tela.child(div().absolute().inset_0().bg(cx.theme().background.opacity(0.55)))
            })
            .when(com_tabela, |tela| {
                tela.child(Scrollbar::vertical(&self.tabela.rolagem))
                    .child(Scrollbar::horizontal(&self.tabela.rolagem))
            })
            .children((!com_tabela).then(|| self.sem_tabela(cx)))
            .children(self.valor_inteiro(Visao::Tabela, cx))
            .children(self.campo_em_edicao(Visao::Tabela, cx))
            .children(self.menu_aberto(Visao::Tabela));
        let rodape = div()
            .flex_none()
            .h(px(ALTURA_DO_RODAPE))
            .w_full()
            .flex()
            .items_center()
            .overflow_hidden()
            .child(div().flex_1().min_w_0().child(self.rodape(Visao::Tabela, window, cx)))
            .children(self.barra(Visao::Tabela, true, cx));
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .child(div().flex_none().h(px(coberto as f32)))
            .children(com_tabela.then(|| self.cabecalho_da_tabela(cx)).flatten())
            .child(tela)
            .child(rodape)
            .children(com_faixa.then(|| self.faixa(cx)).flatten())
            .children(self.painel_da_busca(Visao::Tabela, cx))
    }
}
