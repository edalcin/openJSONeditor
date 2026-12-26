//! Linhas da Visão em Árvore: uma por item, recuada, com os ramos que o usuário expandiu.

use crate::{
    analise::Tipo,
    conteudo::{Conteudo, Mudanca, acompanhar},
    projecao::so_de_objetos,
    selecao::Alvo,
};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Linha {
    pub item: usize,
    /// Quantos objetos e arrays contêm o item.
    pub nivel: usize,
    /// Posição entre os itens do mesmo objeto ou array.
    pub indice: usize,
}

/// O que a Árvore mostra de uma versão do Documento.
#[derive(Clone, Debug, Default)]
pub struct Arvore {
    expandidos: HashSet<usize>,
    /// Na ordem do Texto, que também é a dos itens.
    linhas: Vec<Linha>,
}

impl Arvore {
    /// Abre com o primeiro nível expandido.
    pub fn nova(conteudo: &Conteudo) -> Self {
        let mut arvore =
            Self { expandidos: conteudo.estrutura().raiz().into_iter().collect(), linhas: vec![] };
        arvore.refazer(conteudo);
        arvore
    }

    /// A mesma Árvore em outra versão do Documento.
    pub fn acompanhar(&self, antigo: &Conteudo, novo: &Conteudo, mudancas: &[Mudanca]) -> Self {
        let raiz_antiga = antigo.estrutura().raiz();
        if raiz_antiga.is_none() {
            return Self::nova(novo);
        }
        let expandidos = self.expandidos.iter();
        let mut expandidos: HashSet<usize> =
            expandidos.filter_map(|&item| acompanhar(item, antigo, novo, mudancas)).collect();
        // Um topo reescrito por inteiro continua sendo o topo.
        if raiz_antiga.is_some_and(|raiz| self.expandidos.contains(&raiz)) {
            expandidos.extend(novo.estrutura().raiz());
        }
        let mut arvore = Self { expandidos, linhas: vec![] };
        arvore.refazer(novo);
        arvore
    }

    pub fn linhas(&self) -> &[Linha] {
        &self.linhas
    }

    pub fn expandido(&self, item: usize) -> bool {
        self.expandidos.contains(&item)
    }

    /// Expande ou recolhe o item. Não faz nada se ele não contém outros.
    pub fn alternar(&mut self, conteudo: &Conteudo, item: usize) {
        if conteudo.estrutura().dentro(item).is_empty() {
            return;
        }
        if !self.expandidos.remove(&item) {
            self.expandidos.insert(item);
        }
        self.refazer(conteudo);
    }

    /// Expande só o que falta para a linha do item aparecer. Informa se mudou algo.
    pub fn abrir_caminho(&mut self, conteudo: &Conteudo, item: usize) -> bool {
        let acima = |&item: &usize| conteudo.estrutura().pai(item);
        let fechados = std::iter::successors(acima(&item), acima);
        let fechados: Vec<usize> = fechados.filter(|&item| !self.expandido(item)).collect();
        if fechados.is_empty() {
            return false;
        }
        self.expandidos.extend(fechados);
        self.refazer(conteudo);
        true
    }

    /// Linha do item ou, se ele não aparece, a do ramo recolhido que o contém.
    pub fn linha_de(&self, item: usize) -> Option<usize> {
        // Entre um ramo recolhido e o que ele contém não há outra linha.
        self.linhas.partition_point(|linha| linha.item <= item).checked_sub(1)
    }

    /// Linha mais interna que contém a posição do Texto, inclusive nas bordas.
    pub fn linha_da_posicao(&self, conteudo: &Conteudo, posicao: usize) -> Option<usize> {
        let trecho = |linha: &Linha| conteudo.item(linha.item).trecho();
        let ultima = self.linhas.partition_point(|linha| trecho(linha).start <= posicao);
        let ultima = ultima.checked_sub(1)?;
        let acima = std::iter::successors(Some(ultima), |&linha| self.pai(linha));
        { acima }.find(|&linha| posicao <= trecho(&self.linhas[linha]).end)
    }

    /// Linha do objeto ou array que contém o item desta. Ausente na primeira.
    pub fn pai(&self, linha: usize) -> Option<usize> {
        let nivel = self.linhas[linha].nivel;
        self.linhas[..linha].iter().rposition(|acima| acima.nivel < nivel)
    }

    /// Linha logo depois do item desta e de tudo o que ele mostra.
    pub fn depois_de(&self, linha: usize) -> usize {
        let nivel = self.linhas[linha].nivel;
        let abaixo = self.linhas[linha + 1..].iter();
        linha + 1 + abaixo.take_while(|abaixo| abaixo.nivel > nivel).count()
    }

    fn refazer(&mut self, conteudo: &Conteudo) {
        self.linhas.clear();
        let estrutura = conteudo.estrutura();
        let Some(raiz) = estrutura.raiz() else { return };
        self.linhas.push(Linha { item: raiz, nivel: 0, indice: 0 });
        let filhos = |item| estrutura.filhos(item).enumerate();
        // Sem recursão, porque o Documento pode ser muito profundo.
        let mut abertos = Vec::new();
        if self.expandidos.contains(&raiz) {
            abertos.push(filhos(raiz));
        }
        while let Some(aberto) = abertos.last_mut() {
            let Some((indice, item)) = aberto.next() else {
                abertos.pop();
                continue;
            };
            self.linhas.push(Linha { item, nivel: abertos.len(), indice });
            if self.expandidos.contains(&item) {
                abertos.push(filhos(item));
            }
        }
    }
}

/// O que selecionar para o item ser o mesmo nas outras Visões. No Diagrama, o topo e os objetos de um
/// array só deles são Nós, e os outros itens são Campos.
pub fn alvo_do_item(conteudo: &Conteudo, item: usize) -> Alvo {
    let estrutura = conteudo.estrutura();
    let e_no = estrutura
        .pai(item)
        .is_none_or(|pai| conteudo.item(pai).tipo == Tipo::Array && so_de_objetos(estrutura, pai));
    if e_no { Alvo::No(item) } else { Alvo::Campo(item) }
}

/// O item vizinho no mesmo objeto ou array, também se o Diagrama o oculta.
pub fn irmao(conteudo: &Conteudo, item: usize, adiante: bool) -> Option<usize> {
    let estrutura = conteudo.estrutura();
    let mut irmaos = estrutura.filhos(estrutura.pai(item)?);
    if adiante {
        irmaos.find(|&irmao| irmao > item)
    } else {
        irmaos.take_while(|&irmao| irmao < item).last()
    }
}
