//! A Seleção comum às Visões, navegação por teclado e o cursor do Texto.

use super::{
    Visao, Visoes,
    campos::LARGURA_DO_BOTAO,
    desenho::Destaques,
    diagrama::{PASSO_DA_SETA, Revelar},
    edicao::Parte,
};
use crate::documento::DiagramaTrocado;
use crate::{preferencias::em_uso, violacoes::explicar_todas};
use gpui_kit::{component::ActiveTheme as _, prelude::FluentBuilder as _, *};
use openjsoneditor_core::{
    analise::Tipo,
    conteudo::acompanhar,
    esquema::Violacao,
    layout::{ALTURA_DO_CABECALHO, Diagrama, Retangulo},
    projecao::Linha,
    selecao::{Alvo, Direcao},
};
use rust_i18n::t;
use std::sync::Arc;

/// Espaço mantido em volta do que é levado para a vista, em pixels da tela. Cabem as dicas.
const FOLGA: f64 = 40.;
/// Menor largura do Diagrama em que as dicas aparecem.
const LARGURA_COM_DICAS: Pixels = px(340.);
/// Quanto de um valor longo é mostrado ao selecionar, em caracteres.
const VALOR_MOSTRADO: usize = 5000;

impl Visoes {
    /// O que se pode selecionar no ponto da janela.
    fn alvo_em(&self, diagrama: &Diagrama, na_tela: Point<Pixels>) -> Option<Alvo> {
        let (x, y) = self.vista?.ponto(na_tela, self.area);
        let (no, campo) = diagrama.em(x, y)?;
        Alvo::em(diagrama.projecao(), no, campo)
    }

    pub(super) fn selecionado_em(
        &self,
        diagrama: &Diagrama,
        na_tela: Point<Pixels>,
        cx: &App,
    ) -> bool {
        let alvo = self.alvo_em(diagrama, na_tela);
        alvo.is_some_and(|alvo| self.documento.read(cx).selecao().contains(&alvo))
    }

    /// Seleciona o que está no ponto ou, com `somar`, o acrescenta à Seleção ou o tira dela.
    pub(super) fn selecionar_em(
        &mut self,
        diagrama: &Diagrama,
        na_tela: Point<Pixels>,
        somar: bool,
        cx: &mut Context<Self>,
    ) {
        if self.vista.is_none() {
            return;
        }
        let alvo = self.alvo_em(diagrama, na_tela);
        self.somar_a_selecao(alvo, somar, cx);
    }

    /// Seleciona só o alvo ou, com `somar`, o acrescenta à Seleção ou o tira dela.
    pub(super) fn somar_a_selecao(
        &mut self,
        alvo: Option<Alvo>,
        somar: bool,
        cx: &mut Context<Self>,
    ) {
        self.esquecer_cursor();
        self.documento.update(cx, |documento, cx| {
            let mut selecao = documento.selecao().to_vec();
            match alvo {
                Some(alvo) if somar => match selecao.iter().position(|&outro| outro == alvo) {
                    Some(indice) => drop(selecao.remove(indice)),
                    None => selecao.push(alvo),
                },
                None if somar => {}
                alvo => selecao = alvo.into_iter().collect(),
            }
            documento.selecionar(selecao, cx);
        });
        self.mostrar_na_arvore(cx);
        self.mostrar_na_tabela(cx);
    }

    /// A única coisa selecionada, como a Visão das ações a vê, com o Diagrama em que ela está.
    pub(super) fn alvo(&self, cx: &App) -> Option<(Arc<Diagrama>, Alvo)> {
        self.alvo_da_visao(self.em_uso(), cx)
    }

    /// A única coisa selecionada, como a Visão a mostra. No Diagrama, se ela está oculta, vale a
    /// linha que a conta. A Árvore mostra tudo, sempre como Campo, e a Tabela, só os seus objetos e as
    /// células deles.
    pub(super) fn alvo_da_visao(&self, visao: Visao, cx: &App) -> Option<(Arc<Diagrama>, Alvo)> {
        let documento = self.documento.read(cx);
        let &[alvo] = documento.selecao() else { return None };
        let diagrama = documento.diagrama()?.clone();
        let alvo = match visao {
            Visao::Diagrama => alvo.visivel(diagrama.projecao()),
            Visao::Arvore => Alvo::Campo(alvo.item()),
            Visao::Tabela if !self.tabela.mostra(alvo.item()) => return None,
            Visao::Tabela => Alvo::Campo(alvo.item()),
        };
        Some((diagrama, alvo))
    }

    /// Selecionar em uma Visão leva o cursor do Texto junto, e a marca dele perde o sentido.
    pub(super) fn esquecer_cursor(&mut self) {
        self.marca = None;
        self.no_do_cursor = None;
        self.arvore.esquecer_cursor();
        self.tabela.esquecer_cursor();
    }

    /// Seleciona o alvo e o leva para a vista em todas as Visões, abrindo o caminho até ele.
    pub fn selecionar(&mut self, alvo: Alvo, cx: &mut Context<Self>) {
        self.esquecer_cursor();
        if self.documento.update(cx, |documento, cx| documento.abrir_caminho(alvo, cx)) {
            self.a_revelar = Some(Revelar::Selecao);
        } else {
            self.revelar(Revelar::Selecao, cx);
        }
        self.mostrar_na_arvore(cx);
        self.mostrar_na_tabela(cx);
        self.rolar_a_lista(cx);
        cx.notify();
    }

    /// Passa ao vizinho ou, sem Seleção, move o canvas.
    pub(super) fn seta(&mut self, direcao: Direcao, window: &mut Window, cx: &mut Context<Self>) {
        match self.em_uso() {
            Visao::Diagrama => {}
            Visao::Arvore => return self.seta_na_arvore(direcao, cx),
            Visao::Tabela => return self.seta_na_tabela(direcao, cx),
        }
        if self.documento.read(cx).selecao().is_empty() {
            let (x, y) = match direcao {
                Direcao::Acima => (0., -PASSO_DA_SETA),
                Direcao::Abaixo => (0., PASSO_DA_SETA),
                Direcao::Fora => (-PASSO_DA_SETA, 0.),
                Direcao::Dentro => (PASSO_DA_SETA, 0.),
            };
            return self.mover(x, y, cx);
        }
        let Some((diagrama, alvo)) = self.alvo(cx) else { return };
        let projecao = diagrama.projecao();
        if let Some(vizinho) = alvo.vizinho(projecao, direcao) {
            self.selecionar(vizinho, cx);
        } else if direcao == Direcao::Dentro
            && let Some((_, Some(campo))) = alvo.posicao(projecao)
            && projecao.campos()[campo].recolhido
        {
            self.alternar(window, cx);
        }
    }

    /// Recolhe ou expande o Campo selecionado, ou abre o Lote ou a lista de chaves da linha
    /// selecionada.
    pub(super) fn alternar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((diagrama, alvo)) = self.alvo(cx) else { return };
        match self.em_uso() {
            Visao::Diagrama => {}
            Visao::Arvore => return self.recolher_na_arvore(alvo.item(), cx),
            // Nada nela se recolhe.
            Visao::Tabela => return,
        }
        if let Alvo::Ocultos(_) = alvo {
            return self.abrir_campos(window, cx);
        }
        let Some((no, campo)) = alvo.posicao(diagrama.projecao()) else { return };
        self.documento.update(cx, |documento, cx| match (alvo, campo) {
            (Alvo::Mais(item), _) => {
                self.a_revelar = Some(Revelar::Selecao);
                documento.abrir_lote(&diagrama, item, cx);
            }
            (Alvo::Campo(item), Some(campo)) if diagrama.botao(no, campo).is_some() => {
                documento.recolher(&diagrama, item, cx);
            }
            _ => {}
        });
    }

    /// Seleciona o que tem o cursor do Texto: o Campo ou, fora de um, o Nó.
    fn selecionar_no_cursor(&mut self, cx: &mut Context<Self>) {
        if self.em_uso() == Visao::Arvore {
            return self.selecionar_a_linha_do_cursor(cx);
        }
        let documento = self.documento.read(cx);
        let Some(diagrama) = documento.diagrama().cloned() else { return };
        let projecao = diagrama.projecao();
        let posicao = documento.cursor(cx).unwrap_or_default();
        let no = projecao.no_da_posicao(posicao);
        let campo = projecao.campo_da_posicao(no, posicao);
        if let Some(alvo) = Alvo::em(projecao, no, campo) {
            self.selecionar(alvo, cx);
        }
    }

    /// Edita o valor selecionado, ou abre o Lote ou a lista de chaves da linha selecionada. Sem Seleção, começa uma.
    pub(super) fn entrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.em_uso() == Visao::Tabela {
            return self.entrar_na_tabela(window, cx);
        }
        if self.documento.read(cx).selecao().is_empty() {
            return self.selecionar_no_cursor(cx);
        }
        match self.alvo(cx) {
            Some((_, Alvo::Mais(_) | Alvo::Ocultos(_))) => self.alternar(window, cx),
            Some((diagrama, Alvo::Campo(item))) => {
                self.revelar_se_preciso(self.em_uso(), cx);
                self.editar(&diagrama, item, Parte::Valor, window, cx);
            }
            _ => {}
        }
    }

    /// Edita a chave do Campo selecionado.
    pub(super) fn editar_chave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Renomear uma coluna mudaria só um dos objetos.
        if self.em_uso() == Visao::Tabela {
            return;
        }
        if let Some((diagrama, Alvo::Campo(item))) = self.alvo(cx) {
            self.revelar_se_preciso(self.em_uso(), cx);
            self.editar(&diagrama, item, Parte::Chave, window, cx);
        }
    }

    /// Fecha a busca ou, sem ela, passa do Campo ao seu Nó, e do Nó a nada. Na Tabela, da
    /// célula à linha. Na Árvore, só limpa.
    pub(super) fn subir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fechar_busca(window, cx) {
            return;
        }
        if self.em_uso() == Visao::Tabela && self.subir_na_tabela(cx) {
            return;
        }
        let no_diagrama = self.alvo(cx).filter(|_| self.em_uso() == Visao::Diagrama);
        let no = no_diagrama.and_then(|(diagrama, alvo)| {
            let (no, _) = alvo.posicao(diagrama.projecao())?;
            matches!(alvo, Alvo::Campo(_)).then(|| Alvo::em(diagrama.projecao(), no, None))?
        });
        match no {
            Some(no) => self.selecionar(no, cx),
            None => self.documento.update(cx, |documento, cx| documento.selecionar(vec![], cx)),
        }
    }

    /// Marca o Campo com o cursor do Texto. Com `mover`, leva a vista ao Nó dele, se é outro.
    pub(super) fn seguir_cursor(&mut self, mover: bool, cx: &mut Context<Self>) {
        let mover = mover && !self.vista_restaurada;
        let documento = self.documento.read(cx);
        let Some(diagrama) = documento.diagrama().cloned() else { return };
        let em_dia = documento.mudancas().is_empty();
        let Some(posicao) = documento.cursor(cx) else { return };
        self.marcar_na_arvore(posicao, mover, cx);
        self.marcar_na_tabela(posicao, mover, cx);
        if mover
            && em_dia
            && self.documento.update(cx, |documento, cx| documento.abrir_ate(posicao, cx))
        {
            self.a_revelar = Some(Revelar::Cursor);
            return;
        }
        let projecao = diagrama.projecao();
        let no = projecao.no_da_posicao(posicao);
        let marca = projecao.campo_da_posicao(no, posicao);
        if marca != self.marca {
            self.marca = marca;
            cx.notify();
        }
        let item = projecao.nos()[no].item;
        if mover && item != self.no_do_cursor {
            self.revelar(Revelar::Cursor, cx);
        }
        self.no_do_cursor = item;
    }

    /// Refaz o que depende do cursor e da Seleção em um Diagrama novo.
    pub(super) fn acompanhar_cursor(
        &mut self,
        troca: &DiagramaTrocado,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let documento = self.documento.read(cx);
        let novo = documento.diagrama().map(|diagrama| diagrama.projecao().conteudo().clone());
        let antigo = troca.anterior.as_ref().map(|anterior| anterior.projecao().conteudo());
        self.no_do_cursor = self.no_do_cursor.and_then(|item| {
            let (antigo, novo) = (antigo?, novo.as_ref()?);
            if Arc::ptr_eq(antigo, novo) {
                return Some(item);
            }
            acompanhar(item, antigo, novo, &troca.mudancas)
        });
        self.marca = None;
        let no_texto = documento.texto().focus_handle(cx).is_focused(window);
        let segue = no_texto && em_uso(cx).seguir_cursor;
        let a_revelar = self.a_revelar.take();
        self.seguir_cursor(segue || a_revelar == Some(Revelar::Cursor), cx);
        self.vista_restaurada = false;
        match a_revelar {
            Some(Revelar::Selecao) => {
                let selecionado = self.alvo_da_visao(Visao::Diagrama, cx);
                // O que foi inserido pode ainda esperar pelo seu Lote.
                if selecionado
                    .is_some_and(|(diagrama, alvo)| alvo.posicao(diagrama.projecao()).is_none())
                {
                    self.a_revelar = a_revelar;
                }
                self.revelar_se_preciso(Visao::Diagrama, cx);
                self.mostrar_na_arvore(cx);
                self.mostrar_na_tabela(cx);
            }
            Some(Revelar::Cursor) => self.revelar(Revelar::Cursor, cx),
            None => {}
        }
    }

    /// Move a vista só o necessário para mostrar a Seleção ou o Campo com o cursor.
    pub(super) fn revelar(&mut self, o_que: Revelar, cx: &mut Context<Self>) {
        let documento = self.documento.read(cx);
        let Some(diagrama) = documento.diagrama() else { return };
        let projecao = diagrama.projecao();
        let posicao = match o_que {
            Revelar::Selecao => {
                let &[alvo] = documento.selecao() else { return };
                alvo.posicao(projecao)
            }
            Revelar::Cursor => documento.cursor(cx).map(|posicao| {
                let no = projecao.no_da_posicao(posicao);
                (no, projecao.campo_da_posicao(no, posicao))
            }),
        };
        let (Some((no, campo)), Some(vista)) = (posicao, self.vista) else { return };
        let caixa = diagrama.caixa(no);
        let folga = FOLGA / vista.zoom;
        let visivel = vista.visivel(self.area);
        // O Nó inteiro, se ele cabe. Senão, a linha.
        let coberto = self.coberto(Visao::Diagrama, cx) / vista.zoom;
        let cabe = caixa.altura + 2. * folga + coberto <= visivel.altura;
        let area = match campo {
            _ if cabe => caixa,
            Some(campo) => diagrama.linha_do_campo(no, campo),
            None => Retangulo { altura: ALTURA_DO_CABECALHO, ..caixa },
        };
        self.mostrar(area, cx);
    }

    /// Move a vista só o necessário para mostrar a área do Diagrama.
    pub(super) fn mostrar(&mut self, area: Retangulo, cx: &mut Context<Self>) {
        let coberto = self.coberto(Visao::Diagrama, cx);
        let Some(vista) = &mut self.vista else { return };
        let folga = FOLGA / vista.zoom;
        let coberto = coberto / vista.zoom;
        let visivel = vista.visivel(self.area);
        let ajustar = |inicio: f64, tamanho: f64, da_vista: f64, na_vista: f64| {
            let (primeiro, ultimo) = (inicio - folga, inicio + tamanho + folga);
            da_vista.max(ultimo - na_vista).min(primeiro)
        };
        vista.x = ajustar(area.x, area.largura, vista.x, visivel.largura);
        // O painel da busca cobre o alto da vista.
        let (topo, altura) = (vista.y + coberto, visivel.altura - coberto);
        vista.y = ajustar(area.y, area.altura, topo, altura) - coberto;
        cx.notify();
    }

    pub(super) fn destaques(&self, diagrama: &Diagrama, cx: &App) -> Destaques {
        let projecao = diagrama.projecao();
        let selecao: Vec<_> = self
            .documento
            .read(cx)
            .selecao()
            .iter()
            .filter_map(|alvo| alvo.posicao(projecao))
            .collect();
        let relacionados = match *selecao {
            // Com a busca aberta, nada esmaece.
            [(no, campo)] if !self.buscando() => Some(projecao.relacionados(no, campo)),
            _ => None,
        };
        let resultados = self.resultados(cx).unwrap_or_default();
        let violacoes = self.documento.read(cx).violacoes().cloned().unwrap_or_default();
        Destaques { selecao, relacionados, marca: self.marca, resultados, violacoes }
    }

    /// O que está selecionado, para o leitor de tela. Não aparece na tela.
    pub(super) fn para_o_leitor(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (diagrama, alvo) = self.alvo_da_visao(Visao::Diagrama, cx)?;
        let projecao = diagrama.projecao();
        let (no, campo) = alvo.posicao(projecao)?;
        let campos = projecao.nos()[no].campos.clone();
        let nome = match (alvo, campo) {
            (Alvo::Campo(item), Some(campo)) => {
                let exibido = diagrama.exibido(no, campo);
                let valor = exibido.valor.join(" ");
                let valor = match exibido.chave {
                    Some(chave) => format!("{chave}: {valor}"),
                    None => valor,
                };
                let tipo = nome_do_tipo(projecao.conteudo().item(item).tipo);
                let (posicao, total) = (campo - campos.start + 1, campos.len());
                t!("diagrama.campo", valor = valor, tipo = tipo, posicao = posicao, total = total)
                    .to_string()
            }
            (Alvo::Mais(_) | Alvo::Ocultos(_), Some(campo)) => {
                diagrama.exibido(no, campo).valor.join(" ")
            }
            _ => {
                let nome = diagrama.cabecalho(no).unwrap_or_default();
                t!("diagrama.no", nome = nome, campos = campos.len()).to_string()
            }
        };
        let violacoes = self.documento.read(cx).violacoes();
        let nome = match (alvo, violacoes) {
            (Alvo::No(item) | Alvo::Campo(item), Some(violacoes)) => {
                com_violacoes(nome, violacoes.do_item(item))
            }
            _ => nome,
        };
        Some(
            div()
                .id(("selecionado", alvo.item()))
                .absolute()
                .size_full()
                .role(Role::TreeItem)
                .aria_label(nome)
                .aria_selected(true)
                .aria_active_descendant()
                .when_some(
                    campo.filter(|&campo| diagrama.botao(no, campo).is_some()),
                    |item, campo| item.aria_expanded(!projecao.campos()[campo].recolhido),
                ),
        )
    }

    /// O valor selecionado por inteiro, se ele não cabe na linha da Visão.
    pub(super) fn valor_inteiro(&self, visao: Visao, cx: &App) -> Option<impl IntoElement + use<>> {
        if self.edicao.is_some() {
            return None;
        }
        let (diagrama, alvo) = self.alvo_da_visao(visao, cx)?;
        let Alvo::Campo(item) = alvo else { return None };
        let conteudo = diagrama.projecao().conteudo();
        if !matches!(conteudo.item(item).tipo, Tipo::Texto | Tipo::Numero) {
            return None;
        }
        // Na borda mais distante da linha, para não cobrir os Campos vizinhos.
        let em_cima = match visao {
            Visao::Diagrama => {
                let (no, campo) = alvo.posicao(diagrama.projecao())?;
                let campo = campo?;
                if !diagrama.exibido(no, campo).valor.last()?.ends_with('…') {
                    return None;
                }
                let visivel = self.vista?.visivel(self.area);
                diagrama.linha_do_campo(no, campo).y > visivel.y + visivel.altura / 2.
            }
            Visao::Arvore => self.valor_cortado_na_arvore(item, cx)?,
            Visao::Tabela => self.valor_cortado_na_tabela(item, cx)?,
        };
        let valor: String = conteudo.valor_editavel(item)?.chars().take(VALOR_MOSTRADO).collect();
        // As linhas das outras já começam abaixo do que cobre o alto delas.
        let topo = match visao {
            Visao::Diagrama => self.coberto(visao, cx) + 8.,
            Visao::Arvore | Visao::Tabela => 8.,
        };
        // Em uma Visão baixa, não cobre a própria linha.
        let altura = px(160.).min(self.area_da_visao(visao).size.height / 2. - px(30.));
        let tema = cx.theme();
        Some(
            div()
                .id("valor-inteiro")
                .absolute()
                .left_2()
                .right_2()
                .map(|painel| if em_cima { painel.top(px(topo as f32)) } else { painel.bottom_8() })
                .max_h(altura.max(px(40.)))
                .overflow_y_scroll()
                .occlude()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(tema.border)
                .bg(tema.popover)
                .text_color(tema.popover_foreground)
                .text_sm()
                .shadow_md()
                .child(valor),
        )
    }

    /// Teclas úteis para o que está selecionado.
    fn dica(&self, visao: Visao, window: &Window, cx: &App) -> SharedString {
        let selecao = self.documento.read(cx).selecao();
        let alvo = self.alvo_da_visao(visao, cx);
        let editavel =
            !selecao.is_empty() && !matches!(alvo, Some((_, Alvo::Mais(_) | Alvo::Ocultos(_))));
        let bloqueio = self.bloqueio(cx).filter(|_| editavel);
        let na_arvore = visao == Visao::Arvore;
        match alvo {
            _ if self.digitando_a_busca(window, cx) && self.lugar_da_busca() == visao => {
                t!("diagrama.dicas_da_busca")
            }
            _ if self.escolhendo_campos(window, cx) && visao == Visao::Diagrama => {
                t!("campos.dicas")
            }
            _ if bloqueio.is_some() => bloqueio.unwrap_or_default().to_string().into(),
            None if selecao.is_empty() && na_arvore => t!("arvore.dicas_sem_selecao"),
            _ if visao == Visao::Tabela && selecao.len() <= 1 => self.dica_da_tabela(cx),
            None if selecao.is_empty() => t!("diagrama.dicas_sem_selecao"),
            None => t!("diagrama.dicas_de_varios", quantos = selecao.len()),
            Some((diagrama, alvo)) if na_arvore => {
                let estrutura = diagrama.projecao().conteudo().estrutura();
                if estrutura.dentro(alvo.item()).is_empty() {
                    t!("arvore.dicas_do_valor")
                } else {
                    t!("arvore.dicas_do_grupo")
                }
            }
            Some((_, Alvo::No(_))) => t!("diagrama.dicas_do_no"),
            Some((_, Alvo::Mais(_))) => t!("diagrama.dicas_do_lote"),
            Some((_, Alvo::Ocultos(_))) => t!("diagrama.dicas_dos_ocultos"),
            Some((diagrama, Alvo::Campo(item))) => {
                let projecao = diagrama.projecao();
                let com_botao = projecao.campo_do_item(item).is_some_and(|(_, campo)| {
                    matches!(projecao.campos()[campo].linha, Linha::Valor { quantos: 1.., .. })
                });
                if com_botao {
                    t!("diagrama.dicas_do_grupo")
                } else {
                    t!("diagrama.dicas_do_valor")
                }
            }
        }
        .to_string()
        .into()
    }

    /// As dicas da Árvore ou da Tabela, em uma linha abaixo dela.
    pub(super) fn rodape(
        &self,
        visao: Visao,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let tema = cx.theme();
        div()
            .flex_none()
            .px_2()
            .py_1()
            .text_xs()
            .text_color(tema.muted_foreground)
            .child(self.dica(visao, window, cx))
    }

    /// As dicas do Diagrama, sobre ele. Ausentes se ele está estreito demais para elas.
    pub(super) fn dicas(&self, window: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
        if self.area.size.width < LARGURA_COM_DICAS {
            return None;
        }
        let dica = self.dica(Visao::Diagrama, window, cx);
        let tema = cx.theme();
        let dica = div()
            .min_w_0()
            .px_2()
            .rounded_md()
            .bg(tema.background.opacity(0.85))
            .text_xs()
            .text_color(tema.muted_foreground)
            .child(dica);
        let lugar = div().absolute().bottom_2().left_2();
        // O canto é do botão dos Campos.
        Some(lugar.right(LARGURA_DO_BOTAO).flex().child(dica))
    }
}

pub(super) fn nome_do_tipo(tipo: Tipo) -> SharedString {
    match tipo {
        Tipo::Objeto => t!("tipo.objeto"),
        Tipo::Array => t!("tipo.array"),
        Tipo::Texto => t!("tipo.texto"),
        Tipo::Numero => t!("tipo.numero"),
        Tipo::Booleano => t!("tipo.booleano"),
        Tipo::Nulo => t!("tipo.nulo"),
    }
    .into()
}

/// O nome para o leitor de tela, com o que o item não cumpre do schema.
pub(super) fn com_violacoes(nome: String, violacoes: &[Violacao]) -> String {
    if violacoes.is_empty() {
        return nome;
    }
    t!("violacao.no_nome", nome = nome, violacoes = explicar_todas(violacoes)).into()
}
