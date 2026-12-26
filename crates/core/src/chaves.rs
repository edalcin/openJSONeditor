//! Nomes de chave do Documento, para escolher quais o Diagrama mostra.

use crate::{busca::simplificar, conteudo::Conteudo};
use std::{
    collections::{BTreeSet, HashMap},
    sync::atomic::{AtomicBool, Ordering},
};

/// Quantos itens são lidos entre duas consultas ao sinal de cancelamento.
const ITENS_POR_CONSULTA: usize = 1024;

/// Um nome de chave, sem escapes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chave {
    pub nome: String,
    /// Quantos Campos do Documento a têm.
    pub quantos: usize,
    /// O nome sem o que a ordem e a busca ignoram.
    simples: String,
}

impl Chave {
    fn nova(nome: String, quantos: usize) -> Self {
        let mut simples = String::new();
        simplificar(nome.chars(), &mut simples);
        Self { nome, quantos, simples }
    }
}

/// Todas as chaves do Documento, em ordem alfabética, e as ocultas que ele não tem. Maiúsculas e
/// acentos não contam na ordem. Devolve `None` se for cancelada.
pub fn listar(
    conteudo: &Conteudo,
    ocultas: &BTreeSet<String>,
    cancelar: &AtomicBool,
) -> Option<Vec<Chave>> {
    let mut contagem: HashMap<String, usize> =
        ocultas.iter().map(|nome| (nome.clone(), 0)).collect();
    for item in 0..conteudo.estrutura().quantos_itens() {
        if item.is_multiple_of(ITENS_POR_CONSULTA) && cancelar.load(Ordering::Relaxed) {
            return None;
        }
        if conteudo.item(item).chave.is_some() {
            *contagem.entry(conteudo.chave(item).collect()).or_default() += 1;
        }
    }
    let chaves = contagem.into_iter().map(|(nome, quantos)| Chave::nova(nome, quantos));
    let mut chaves: Vec<Chave> = chaves.collect();
    chaves.sort_unstable_by(|a, b| (&a.simples, &a.nome).cmp(&(&b.simples, &b.nome)));
    Some(chaves)
}

/// Posição das chaves que têm o trecho, sem diferenciar maiúsculas nem acentos. Um trecho vazio acha
/// todas.
pub fn filtrar(chaves: &[Chave], trecho: &str) -> Vec<usize> {
    let mut procurado = String::new();
    simplificar(trecho.chars(), &mut procurado);
    let achadas = chaves.iter().enumerate().filter(|(_, chave)| chave.simples.contains(&procurado));
    achadas.map(|(posicao, _)| posicao).collect()
}
