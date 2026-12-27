//! A Visão em Árvore: uma linha por item, em uma lista virtualizada.

use super::{
    Visao, Visoes,
    acoes::Sentido,
    busca::TOPO,
    diagrama::Revelar,
    edicao::{CHAVE_MOSTRADA, Parte},
    selecao::{com_violacoes, nome_do_tipo},
};
use crate::{documento::DiagramaTrocado, tema::CoresDoDiagrama};
use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme as _, Icon, Sizable as _, scroll::Scrollbar},
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    analise::Tipo,
    arvore::{Arvore, Linha, alvo_do_item, irmao},
    conteudo::Conteudo,
    edicao::Lugar,
    layout::{ALTURA_DA_LINHA, COLUNA, FONTE, Retangulo},
    selecao::{Alvo, Direcao},
};
use rust_i18n::t;
use std::{ops::Range, sync::Arc};

/// À esquerda das linhas do primeiro nível.
const MARGEM: f64 = 6.;
const RECUO_POR_NIVEL: f64 = 16.;
/// Parte da largura que o recuo pode ocupar. Os níveis além dela ficam alinhados.
const PARTE_DO_RECUO: f64 = 0.5;
const LARGURA_DO_BOTAO: f64 = 18.;
/// Quanto de uma chave aparece, em colunas.
const CHAVE_NA_LINHA: usize = 40;
/// Quanto de um valor vai para a linha, que o corta onde ela termina.
const VALOR_NA_LINHA: usize = 300;
/// Espaço mantido em volta da linha levada para a vista. Cabe a barra, se ela for ao rodapé.
const FOLGA: f64 = 2. * ALTURA_DA_LINHA;
const FAIXA_DO_ACHADO: f64 = 4.;
/// Espaço da faixa de aviso no alto da Árvore.
const ALTURA_DA_FAIXA: f64 = 32.;

/// Linha provisória de um item novo.
#[derive(Clone, Copy)]
struct Vaga {
    /// Quantas linhas ficam acima dela.
    linha: usize,
    nivel: usize,
}

pub(super) struct VisaoEmArvore {
    linhas: Arvore,
    /// A versão do Documento que as linhas mostram.
    conteudo: Option<Arc<Conteudo>>,
    vaga: Option<Vaga>,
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

impl VisaoEmArvore {
    pub fn nova(cx: &App) -> Self {
        Self {
            linhas: Arvore::default(),
            conteudo: None,
            vaga: None,
            cursor: None,
            area: Bounds::default(),
            altura_da_linha: ALTURA_DA_LINHA,
            foco: cx.focus_handle().tab_stop(true),
            foco_do_painel: cx.focus_handle(),
            rolagem: UniformListScrollHandle::new(),
        }
    }

    pub fn esquecer_cursor(&mut self) {
        self.cursor = None;
    }

    pub fn fechar_vaga(&mut self) {
        self.vaga = None;
    }

    /// Se o item está recolhido. Ausente se ele não contém outros.
    pub fn recolhido(&self, item: usize) -> Option<bool> {
        let vazio = self.conteudo.as_ref()?.estrutura().dentro(item).is_empty();
        (!vazio).then(|| !self.linhas.expandido(item))
    }

    fn largura(&self) -> f64 {
        self.area.size.width.to_f64()
    }

    /// Onde o conteúdo da linha começa, depois do botão.
    fn inicio(&self, nivel: usize) -> f64 {
        let recuo = nivel as f64 * RECUO_POR_NIVEL;
        let maximo = if self.largura() > 0. { self.largura() * PARTE_DO_RECUO } else { recuo };
        MARGEM + recuo.min(maximo) + LARGURA_DO_BOTAO
    }

    /// Distância da linha ao alto da área, também se ela está fora da vista.
    fn topo(&self, linha: usize) -> f64 {
        let rolado = self.rolagem.0.borrow().base_handle.offset().y.to_f64();
        linha as f64 * self.altura_da_linha + rolado
    }

    /// Posição na lista, que pode ter uma linha provisória.
    fn na_lista(&self, linha: usize) -> usize {
        linha + usize::from(self.vaga.is_some_and(|vaga| vaga.linha <= linha))
    }

    fn quantas_na_lista(&self) -> usize {
        self.linhas.linhas().len() + usize::from(self.vaga.is_some())
    }

    /// Rola só o necessário para a posição da lista aparecer.
    fn rolar_ate(&self, na_lista: usize) {
        let altura = self.area.size.height.to_f64();
        if altura <= 0. {
            return;
        }
        let rolagem = &self.rolagem.0.borrow().base_handle;
        let atual = rolagem.offset();
        let total = self.quantas_na_lista() as f64 * self.altura_da_linha;
        let topo = na_lista as f64 * self.altura_da_linha;
        let rolado = (-atual.y.to_f64())
            .max(topo + self.altura_da_linha + FOLGA - altura)
            .min(topo - FOLGA)
            .min(total - altura)
            .max(0.);
        rolagem.set_offset(point(atual.x, px(-rolado as f32)));
    }

    /// O que identifica o item no que o contém: a chave, a posição no array ou, no topo, `$`.
    fn nome(&self, conteudo: &Conteudo, linha: Linha) -> String {
        if conteudo.item(linha.item).chave.is_some() {
            cortada(conteudo.chave(linha.item), CHAVE_NA_LINHA)
        } else if linha.nivel == 0 {
            "$".to_owned()
        } else {
            linha.indice.to_string()
        }
    }

    /// Topo, começo da chave e começo do valor de uma linha.
    fn colunas(&self, linha: usize) -> Option<(f64, f64, f64)> {
        let mostrada = *self.linhas.linhas().get(linha)?;
        let nome = self.nome(self.conteudo.as_ref()?, mostrada);
        let inicio = self.inicio(mostrada.nivel);
        Some((self.topo(self.na_lista(linha)), inicio, depois_do_nome(inicio, &nome)))
    }

    /// A linha que mostra o próprio item.
    fn linha_do_item(&self, item: usize) -> Option<usize> {
        self.linhas.linha_de(item).filter(|&linha| self.linhas.linhas()[linha].item == item)
    }
}

/// Onde o valor começa, depois do nome e de `: `.
fn depois_do_nome(inicio: f64, nome: &str) -> f64 {
    inicio + (nome.chars().count() + 2) as f64 * COLUNA
}

fn cortada(mut letras: impl Iterator<Item = char>, maximo: usize) -> String {
    let mut cortada: String = letras.by_ref().take(maximo).collect();
    if letras.next().is_some() {
        cortada.pop();
        cortada.push('…');
    }
    cortada
}

/// O item com que o dado troca de lugar na Árvore, que mostra também os ocultos no Diagrama.
pub(super) fn vizinho_na_arvore(
    conteudo: &Conteudo,
    item: usize,
    sentido: Sentido,
) -> Option<usize> {
    irmao(conteudo, item, sentido == Sentido::Baixo)
}

impl Visoes {
    /// Leva a Árvore à versão nova do Documento, com os mesmos ramos expandidos.
    pub(super) fn acompanhar_arvore(&mut self, troca: &DiagramaTrocado, cx: &App) {
        let diagrama = self.documento.read(cx).diagrama();
        let novo = diagrama.map(|diagrama| diagrama.projecao().conteudo().clone());
        let arvore = &mut self.arvore;
        let Some(novo) = novo else {
            (arvore.linhas, arvore.conteudo, arvore.vaga) = (Arvore::default(), None, None);
            return;
        };
        let antigo = arvore.conteudo.replace(novo.clone());
        // Recolher e abrir Lotes no Diagrama não muda o Documento.
        if antigo.as_ref().is_some_and(|antigo| Arc::ptr_eq(antigo, &novo)) {
            return;
        }
        arvore.vaga = None;
        arvore.linhas = match antigo {
            Some(antigo) => arvore.linhas.acompanhar(&antigo, &novo, &troca.mudancas),
            None => Arvore::nova(&novo),
        };
    }

    /// Abre os ramos até a Seleção, se ela é uma só, e rola até ela.
    pub(super) fn mostrar_na_arvore(&mut self, cx: &mut Context<Self>) {
        if !self.ligada(Visao::Arvore) {
            return;
        }
        let &[alvo] = self.documento.read(cx).selecao() else { return };
        let arvore = &mut self.arvore;
        let Some(conteudo) = &arvore.conteudo else { return };
        if alvo.item() >= conteudo.estrutura().quantos_itens() {
            return;
        }
        arvore.linhas.abrir_caminho(conteudo, alvo.item());
        if let Some(linha) = arvore.linhas.linha_de(alvo.item()) {
            arvore.rolar_ate(arvore.na_lista(linha));
        }
        cx.notify();
    }

    /// Marca a linha com o cursor do Texto. Com `mover`, rola até ela, se é outra.
    pub(super) fn marcar_na_arvore(&mut self, posicao: usize, mover: bool, cx: &mut Context<Self>) {
        let anterior = self.linha_do_cursor();
        self.arvore.cursor = Some(posicao);
        let linha = self.linha_do_cursor();
        if linha != anterior {
            if let Some(linha) = linha.filter(|_| mover) {
                self.arvore.rolar_ate(self.arvore.na_lista(linha));
            }
            cx.notify();
        }
    }

    fn linha_do_cursor(&self) -> Option<usize> {
        let arvore = &self.arvore;
        arvore.linhas.linha_da_posicao(arvore.conteudo.as_ref()?, arvore.cursor?)
    }

    fn selecionar_a_linha(&mut self, linha: usize, cx: &mut Context<Self>) {
        let (Some(conteudo), Some(linha)) =
            (&self.arvore.conteudo, self.arvore.linhas.linhas().get(linha))
        else {
            return;
        };
        self.selecionar(alvo_do_item(conteudo, linha.item), cx);
    }

    /// Seleciona a linha com o cursor do Texto ou, se não há, a primeira.
    pub(super) fn selecionar_a_linha_do_cursor(&mut self, cx: &mut Context<Self>) {
        self.arvore.cursor = self.documento.read(cx).cursor(cx);
        self.selecionar_a_linha(self.linha_do_cursor().unwrap_or(0), cx);
    }

    /// `↑` e `↓` passam às linhas vizinhas. `→` expande ou entra, e `←` recolhe ou sai.
    pub(super) fn seta_na_arvore(&mut self, direcao: Direcao, cx: &mut Context<Self>) {
        if self.documento.read(cx).selecao().is_empty() {
            return self.selecionar_a_linha_do_cursor(cx);
        }
        let Some((_, alvo)) = self.alvo_da_visao(Visao::Arvore, cx) else { return };
        let item = alvo.item();
        let Some(linha) = self.arvore.linhas.linha_de(item) else { return };
        let recolhido = self.arvore.recolhido(item);
        let destino = match direcao {
            Direcao::Acima => linha.checked_sub(1),
            Direcao::Abaixo => Some(linha + 1),
            Direcao::Dentro if recolhido == Some(true) => {
                return self.recolher_na_arvore(item, cx);
            }
            Direcao::Dentro => recolhido.map(|_| linha + 1),
            Direcao::Fora if recolhido == Some(false) => {
                return self.recolher_na_arvore(item, cx);
            }
            Direcao::Fora => self.arvore.linhas.pai(linha),
        };
        if let Some(destino) = destino {
            self.selecionar_a_linha(destino, cx);
        }
    }

    /// Recolhe ou expande o item, só na Árvore. O que estava selecionado dentro dele dá lugar a ele.
    pub(super) fn recolher_na_arvore(&mut self, item: usize, cx: &mut Context<Self>) {
        let Some(conteudo) = self.arvore.conteudo.clone() else { return };
        self.arvore.linhas.alternar(&conteudo, item);
        let antes = self.documento.read(cx).selecao();
        let dentro = conteudo.estrutura().dentro(item);
        if !self.arvore.linhas.expandido(item)
            && antes.iter().any(|alvo| dentro.contains(&alvo.item()))
        {
            let mut depois: Vec<Alvo> = Vec::new();
            for &alvo in antes {
                let escondido = dentro.contains(&alvo.item());
                let alvo = if escondido { alvo_do_item(&conteudo, item) } else { alvo };
                if !depois.contains(&alvo) {
                    depois.push(alvo);
                }
            }
            self.documento.update(cx, |documento, cx| documento.selecionar(depois, cx));
        }
        cx.notify();
    }

    /// Lugar da linha do item, em pixels da tela a partir do canto da Árvore.
    pub(super) fn lugar_na_arvore(&self, item: usize) -> Option<Retangulo> {
        let arvore = &self.arvore;
        let linha = arvore.linha_do_item(item)?;
        let (topo, inicio, do_valor) = arvore.colunas(linha)?;
        let altura = arvore.area.size.height.to_f64();
        if topo <= -ALTURA_DA_LINHA || topo >= altura {
            return None;
        }
        let conteudo = arvore.conteudo.as_ref()?;
        // Um texto ocupa no máximo o que está escrito, e um resumo tem poucas colunas.
        let do_escrito = match conteudo.item(item).tipo {
            Tipo::Objeto | Tipo::Array => 14,
            _ => conteudo.valor(item).len().min(VALOR_NA_LINHA),
        };
        let fim = (do_valor + do_escrito as f64 * COLUNA).min(arvore.largura());
        Some(Retangulo { x: inicio, y: topo, largura: fim - inicio, altura: ALTURA_DA_LINHA })
    }

    /// Topo, começo da chave e começo do valor da linha do item, também fora da vista.
    pub(super) fn colunas_na_arvore(&self, item: usize) -> Option<(f64, f64, f64)> {
        self.arvore.colunas(self.arvore.linha_do_item(item)?)
    }

    /// O mesmo da linha provisória, com a chave já confirmada.
    pub(super) fn colunas_da_vaga(&self, chave: Option<&str>) -> Option<(f64, f64, f64)> {
        let vaga = self.arvore.vaga?;
        let inicio = self.arvore.inicio(vaga.nivel);
        let do_valor = chave.map_or(inicio, |chave| {
            depois_do_nome(inicio, &cortada(chave.chars(), CHAVE_MOSTRADA))
        });
        Some((self.arvore.topo(vaga.linha), inicio, do_valor))
    }

    /// Se o valor não cabe na linha, informa se ela está na metade de baixo da Árvore.
    pub(super) fn valor_cortado_na_arvore(&self, item: usize, cx: &App) -> Option<bool> {
        let (topo, _, do_valor) = self.colunas_na_arvore(item)?;
        let cabem = ((self.arvore.largura() - do_valor) / COLUNA).max(0.) as usize;
        let diagrama = self.documento.read(cx).diagrama()?;
        let conteudo = self.arvore.conteudo.as_ref()?;
        let mostrado = diagrama.em_uma_linha(conteudo, item, VALOR_NA_LINHA);
        let cortado = mostrado.chars().count() > cabem || mostrado.ends_with('…');
        cortado.then(|| topo > self.arvore.area.size.height.to_f64() / 2.)
    }

    /// Abre a linha provisória no lugar em que o item novo vai ficar.
    pub(super) fn abrir_vaga_na_arvore(&mut self, lugar: Lugar, cx: &mut Context<Self>) {
        let arvore = &mut self.arvore;
        let Some(conteudo) = &arvore.conteudo else { return };
        let (Lugar::Antes(item) | Lugar::Depois(item) | Lugar::NoFim(item)) = lugar;
        let no_fim = matches!(lugar, Lugar::NoFim(_));
        if no_fim && !arvore.linhas.expandido(item) {
            arvore.linhas.alternar(conteudo, item);
        }
        let Some(linha) = arvore.linha_do_item(item) else { return };
        let nivel = arvore.linhas.linhas()[linha].nivel + usize::from(no_fim);
        let linha = match lugar {
            Lugar::Antes(_) => linha,
            Lugar::Depois(_) | Lugar::NoFim(_) => arvore.linhas.depois_de(linha),
        };
        arvore.vaga = Some(Vaga { linha, nivel });
        cx.notify();
    }

    /// Rola até a linha provisória e informa onde ela ficou.
    pub(super) fn mostrar_vaga_na_arvore(&mut self, cx: &mut Context<Self>) -> Option<f64> {
        let vaga = self.arvore.vaga?;
        self.arvore.rolar_ate(vaga.linha);
        cx.notify();
        Some(self.arvore.topo(vaga.linha))
    }

    fn clicar_na_linha(
        &mut self,
        item: usize,
        evento: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focar_visao(Visao::Arvore, window, cx);
        let Some(conteudo) = &self.arvore.conteudo else { return };
        let alvo = alvo_do_item(conteudo, item);
        if evento.modifiers.shift {
            return self.somar_a_selecao(Some(alvo), true, cx);
        }
        if evento.click_count != 2 {
            return self.selecionar(alvo, cx);
        }
        let Some((_, _, do_valor)) = self.colunas_na_arvore(item) else { return };
        let na_chave = (evento.position.x - self.arvore.area.left()).to_f64() < do_valor;
        let parte = if na_chave { Parte::Chave } else { Parte::Valor };
        if let Some((diagrama, _)) = self.alvo_da_visao(Visao::Arvore, cx) {
            self.editar(&diagrama, item, parte, window, cx);
        }
    }

    fn clicar_com_o_direito_na_linha(
        &mut self,
        item: usize,
        evento: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focar_visao(Visao::Arvore, window, cx);
        // Sobre uma Seleção múltipla, o menu é o dela.
        let selecionado = |alvo: &Alvo| alvo.item() == item;
        if !self.documento.read(cx).selecao().iter().any(selecionado)
            && let Some(conteudo) = &self.arvore.conteudo
        {
            self.selecionar(alvo_do_item(conteudo, item), cx);
        }
        let posicao = evento.position;
        cx.defer_in(window, move |visao, window, cx| visao.abrir_menu(posicao, window, cx));
    }

    fn linha_da_vaga(&self, vaga: Vaga, cx: &App) -> AnyElement {
        let cores = CoresDoDiagrama::do_tema(cx);
        let chave = self.chave_do_novo();
        div()
            .id("linha-provisoria")
            .w_full()
            .h(px(ALTURA_DA_LINHA as f32))
            .pl(px(self.arvore.inicio(vaga.nivel) as f32))
            .bg(cx.theme().selection.opacity(0.5))
            .whitespace_nowrap()
            .text_color(cores.chave)
            .children(chave.map(|chave| cortada(chave.chars(), CHAVE_MOSTRADA) + ":"))
            .into_any_element()
    }

    fn linha_da_arvore(&self, na_lista: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let arvore = &self.arvore;
        let linha = match arvore.vaga {
            Some(vaga) if vaga.linha == na_lista => return Some(self.linha_da_vaga(vaga, cx)),
            Some(vaga) if vaga.linha < na_lista => na_lista - 1,
            _ => na_lista,
        };
        let mostrada = *arvore.linhas.linhas().get(linha)?;
        let Linha { item, nivel, .. } = mostrada;
        let conteudo = arvore.conteudo.as_ref()?;
        let documento = self.documento.read(cx);
        let cores = CoresDoDiagrama::do_tema(cx);

        let tipo = conteudo.item(item).tipo;
        let com_chave = conteudo.item(item).chave.is_some();
        let nome = arvore.nome(conteudo, mostrada);
        let recolhido = arvore.recolhido(item);
        let valor = documento.diagrama()?.em_uma_linha(conteudo, item, VALOR_NA_LINHA);
        let cor = match tipo {
            Tipo::Texto if conteudo.valor(item) == "\"\"" => cores.esmaecido,
            Tipo::Texto => cores.texto,
            Tipo::Numero => cores.numero,
            Tipo::Booleano => cores.booleano,
            Tipo::Nulo => cores.nulo,
            Tipo::Objeto | Tipo::Array => cores.resumo,
        };

        let resultados = self.resultados(cx).unwrap_or_default();
        let achado = resultados.posicao(item).is_some();
        let escondidos = match recolhido {
            Some(true) => resultados.quantos_em(conteudo.estrutura().dentro(item)),
            _ => 0,
        };
        let selecionado = documento.selecao().iter().any(|alvo| alvo.item() == item);
        let com_cursor = self.linha_do_cursor() == Some(linha);
        let fundo = if selecionado {
            Some(cores.destaque.opacity(0.22))
        } else if achado {
            Some(cores.fundo_do_achado)
        } else {
            com_cursor.then(|| cores.destaque.opacity(0.09))
        };

        let inicio = arvore.inicio(nivel);
        let botao = recolhido.map(|recolhido| {
            let icone = if recolhido { IconName::ChevronRight } else { IconName::ChevronDown };
            div()
                .id(("recolher", item))
                .absolute()
                .left(px((inicio - LARGURA_DO_BOTAO) as f32))
                .w(px(LARGURA_DO_BOTAO as f32))
                .h(px(ALTURA_DA_LINHA as f32))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(cores.resumo)
                .child(Icon::new(icone).xsmall())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |visao, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        visao.focar_visao(Visao::Arvore, window, cx);
                        visao.recolher_na_arvore(item, cx);
                    }),
                )
        });
        let violacoes = documento.violacoes().cloned().unwrap_or_default();
        let do_item = violacoes.do_item(item);
        let chave_violada = do_item.iter().any(|violacao| violacao.na_chave);
        // Um ramo recolhido também responde pelo que contém.
        let valor_violado = do_item.iter().any(|violacao| !violacao.na_chave)
            || recolhido == Some(true)
                && !violacoes.em(conteudo.estrutura().dentro(item)).is_empty();
        let sublinhar = |parte: Div, violada: bool| {
            parte.when(violada, |parte| com_sublinhado(parte, cores.violacao))
        };
        let descricao = t!("arvore.item", nome = nome, valor = valor, tipo = nome_do_tipo(tipo));
        let descricao = com_violacoes(descricao.into(), do_item);
        // O que está expandido já mostra o que contém.
        let valor = (recolhido != Some(false)).then_some(valor);
        let linha = div()
            .id(("linha", item))
            .role(Role::TreeItem)
            .aria_label(descricao)
            .aria_level(nivel + 1)
            .aria_selected(selecionado)
            .when_some(recolhido, |linha, recolhido| linha.aria_expanded(!recolhido))
            .when(selecionado && documento.selecao().len() == 1, |linha| {
                linha.aria_active_descendant()
            })
            .relative()
            .w_full()
            .h(px(ALTURA_DA_LINHA as f32))
            .pl(px(inicio as f32))
            .pr_2()
            .flex()
            .whitespace_nowrap()
            .when_some(fundo, |linha, fundo| linha.bg(fundo))
            .when(achado, |linha| {
                // A faixa distingue o resultado sem depender só da cor do fundo.
                let faixa = div().absolute().left_0().top_0().h_full();
                linha.child(faixa.w(px(FAIXA_DO_ACHADO as f32)).bg(cores.achado))
            })
            .children(botao)
            .child(sublinhar(
                div()
                    .flex_none()
                    .text_color(if com_chave { cores.chave } else { cores.esmaecido })
                    .child(nome + ":"),
                // O valor de um ramo expandido não aparece.
                chave_violada || (valor_violado && valor.is_none()),
            ))
            .children(valor.map(|valor| {
                let valor = div().min_w_0().truncate().text_color(cor).child(valor);
                div().pl(px(COLUNA as f32)).min_w_0().flex().child(sublinhar(valor, valor_violado))
            }))
            .when(escondidos > 0, |linha| {
                linha.child(
                    div()
                        .flex_none()
                        .ml_2()
                        .my(px(3.))
                        .px(px(5.))
                        .rounded_md()
                        .bg(cores.fundo_do_achado)
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(cores.texto_do_cabecalho)
                        .child(escondidos.to_string()),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |visao, evento, window, cx| {
                    // Senão a Árvore tomaria o foco da caixa de edição.
                    cx.stop_propagation();
                    window.prevent_default();
                    visao.clicar_na_linha(item, evento, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |visao, evento, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    visao.clicar_com_o_direito_na_linha(item, evento, window, cx);
                }),
            );
        Some(linha.into_any_element())
    }

    pub(super) fn painel_da_arvore(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let congelada = self.documento.read(cx).erro().is_some();
        let com_faixa = self.com_faixa(Visao::Arvore, cx);
        let coberto = match self.coberto(Visao::Arvore, cx) {
            0. if com_faixa => ALTURA_DA_FAIXA,
            0. => 0.,
            da_busca => da_busca + TOPO,
        };
        let quantas = self.arvore.quantas_na_lista();
        let visao = cx.entity();
        // Depois das linhas, para já conhecer a altura delas.
        let medida = canvas(
            move |area, window, cx| {
                visao.update(cx, |visao, cx| {
                    let arvore = &mut visao.arvore;
                    let medida = arvore.rolagem.0.borrow().last_item_size;
                    let altura = match medida {
                        Some(medida) if quantas > 0 => {
                            medida.contents.height.to_f64() / quantas as f64
                        }
                        _ => arvore.altura_da_linha,
                    };
                    let mudou = arvore.area.size != area.size
                        || (arvore.altura_da_linha - altura).abs() > 0.01;
                    (arvore.area, arvore.altura_da_linha) = (area, altura);
                    if mudou {
                        // A barra e a caixa de edição dependem do tamanho.
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full();
        let linhas = uniform_list(
            "linhas-da-arvore",
            quantas,
            cx.processor(|visao, visiveis: Range<usize>, _, cx| {
                visiveis.filter_map(|linha| visao.linha_da_arvore(linha, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.arvore.rolagem)
        .size_full()
        .font_family("Consolas")
        .text_size(px(FONTE as f32))
        .line_height(px(ALTURA_DA_LINHA as f32));
        let tela = div()
            .id("arvore")
            .role(Role::Tree)
            .aria_label(t!("arvore.nome"))
            // Na caixa de edição, as teclas são dela.
            .when(self.edicao.is_none(), |tela| tela.key_context(Visao::Arvore.contexto()))
            .track_focus(&self.arvore.foco)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            // Fora das linhas, o clique limpa a Seleção.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|visao, _, window, cx| {
                    visao.focar_visao(Visao::Arvore, window, cx);
                    visao.somar_a_selecao(None, false, cx);
                }),
            );
        let tela = Self::com_acoes(tela, cx)
            .child(linhas)
            .child(medida)
            .when(congelada, |tela| {
                tela.child(div().absolute().inset_0().bg(cx.theme().background.opacity(0.55)))
            })
            .child(Scrollbar::vertical(&self.arvore.rolagem))
            .children(self.valor_inteiro(Visao::Arvore, cx))
            .children(self.barra(Visao::Arvore, false, cx))
            .children(self.vazio(cx).then(|| {
                let botoes = Self::botoes_de_comecar(cx).on_any_mouse_down(|_, _, cx| {
                    cx.stop_propagation();
                });
                let centro = div().absolute().inset_0().flex().items_center().justify_center();
                centro.child(botoes)
            }))
            .children(self.campo_em_edicao(Visao::Arvore, cx))
            .children(self.menu_aberto(Visao::Arvore));
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .child(div().flex_none().h(px(coberto as f32)))
            .child(tela)
            .children(self.barra(Visao::Arvore, true, cx))
            .child(self.rodape(Visao::Arvore, window, cx))
            .children(com_faixa.then(|| self.faixa(cx)).flatten())
            .children(self.painel_da_busca(Visao::Arvore, cx))
    }

    /// Mostra a Seleção nas Visões que acabaram de mudar de tamanho.
    pub(super) fn mostrar_selecao(&mut self, cx: &mut Context<Self>) {
        self.revelar(Revelar::Selecao, cx);
        self.mostrar_na_arvore(cx);
        self.mostrar_na_tabela(cx);
    }
}

/// Marca o que não cumpre o schema, sem depender só da cor.
pub(super) fn com_sublinhado(parte: Div, cor: Hsla) -> Div {
    parte.underline().text_decoration_1().text_decoration_wavy().text_decoration_color(cor)
}
