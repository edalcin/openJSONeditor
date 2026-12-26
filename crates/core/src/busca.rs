//! Busca de Campos no Diagrama, por trecho ou por caminho.

mod caminho;

use crate::{
    analise::{Tipo, caracteres},
    conteudo::Conteudo,
    selecao::Alvo,
};
use caminho::Caminho;
use icu_normalizer::{DecomposingNormalizer, DecomposingNormalizerBorrowed};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

/// Quantos itens são lidos entre duas consultas ao sinal de cancelamento.
const ITENS_POR_CONSULTA: usize = 1024;

const DECOMPOR: DecomposingNormalizerBorrowed<'static> = DecomposingNormalizer::new_nfd();

/// Motivo de a busca não ter resultados, nem mesmo zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falha {
    Cancelada,
    /// O termo começa por `$`, mas não é um caminho completo.
    CaminhoInvalido,
}

/// O que a busca achou, na ordem do Documento e sem repetições.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resultados(Vec<Alvo>);

impl Resultados {
    pub fn alvos(&self) -> &[Alvo] {
        &self.0
    }

    /// Posição do resultado que é este item.
    pub fn posicao(&self, item: usize) -> Option<usize> {
        self.0.binary_search_by_key(&item, |alvo| alvo.item()).ok()
    }

    /// O primeiro resultado depois do item, com volta ao início. Sem item, o primeiro de todos.
    pub fn depois(&self, item: Option<usize>) -> Option<Alvo> {
        let seguinte = item.map_or(0, |item| self.0.partition_point(|alvo| alvo.item() <= item));
        self.0.get(seguinte).or(self.0.first()).copied()
    }

    /// O último resultado antes do item, com volta ao fim. Sem item, o último de todos.
    pub fn antes(&self, item: Option<usize>) -> Option<Alvo> {
        let quantos = item.map_or(0, |item| self.0.partition_point(|alvo| alvo.item() < item));
        self.0[..quantos].last().or(self.0.last()).copied()
    }

    /// Quantos resultados estão entre estes itens.
    pub fn quantos_em(&self, itens: Range<usize>) -> usize {
        let ate = |fim: usize| self.0.partition_point(|alvo| alvo.item() < fim);
        ate(itens.end).saturating_sub(ate(itens.start))
    }
}

/// Procura o termo no Documento. Se ele começa por `$`, é um caminho; senão, um trecho de chave ou
/// valor simples, sem diferenciar maiúsculas nem acentos. Um termo vazio não acha nada.
pub fn procurar(
    conteudo: &Conteudo,
    termo: &str,
    cancelar: &AtomicBool,
) -> Result<Resultados, Falha> {
    let alvos = if termo.starts_with('$') {
        let caminho = Caminho::ler(termo).ok_or(Falha::CaminhoInvalido)?;
        caminho.percorrer(conteudo, cancelar)?
    } else {
        com_trecho(conteudo, termo, cancelar)?
    };
    Ok(Resultados(alvos))
}

fn com_trecho(conteudo: &Conteudo, termo: &str, cancelar: &AtomicBool) -> Result<Vec<Alvo>, Falha> {
    let mut procurado = String::new();
    simplificar(termo.chars(), &mut procurado);
    let mut alvos = Vec::new();
    if procurado.is_empty() {
        return Ok(alvos);
    }
    let mut simples = String::new();
    let mut contem = |escrito: &str, com_aspas: bool| {
        simples.clear();
        // A maior parte dos Documentos só tem textos assim.
        if escrito.is_ascii() && !escrito.contains('\\') {
            let conteudo = if com_aspas { &escrito[1..escrito.len() - 1] } else { escrito };
            simples.push_str(conteudo);
            simples.make_ascii_lowercase();
        } else {
            simplificar(caracteres(escrito), &mut simples);
        }
        simples.contains(&procurado)
    };
    for item in 0..conteudo.estrutura().quantos_itens() {
        consultar(item, cancelar)?;
        let na_chave = conteudo.chave_escrita(item).is_some_and(|chave| contem(chave, true));
        let achou = na_chave
            || match conteudo.item(item).tipo {
                Tipo::Objeto | Tipo::Array => false,
                Tipo::Texto => contem(conteudo.valor(item), true),
                Tipo::Numero | Tipo::Booleano | Tipo::Nulo => contem(conteudo.valor(item), false),
            };
        if achou {
            alvos.push(Alvo::Campo(item));
        }
    }
    Ok(alvos)
}

/// Informa se é hora de parar.
fn consultar(contagem: usize, cancelar: &AtomicBool) -> Result<(), Falha> {
    if contagem.is_multiple_of(ITENS_POR_CONSULTA) && cancelar.load(Ordering::Relaxed) {
        return Err(Falha::Cancelada);
    }
    Ok(())
}

/// Tira o que a comparação ignora: maiúsculas, acentos e o tipo de espaço, que não se vê.
pub(crate) fn simplificar(texto: impl Iterator<Item = char>, saida: &mut String) {
    let acento = |letra: &char| ('\u{300}'..='\u{36f}').contains(letra);
    for letra in DECOMPOR.normalize_iter(texto).filter(|letra| !acento(letra)) {
        match letra {
            '\r' => {}
            _ if letra.is_control() => saida.push(' '),
            _ if letra.is_ascii() => saida.push(letra.to_ascii_lowercase()),
            // Só passando pela maiúscula `ß` fica igual a `ss`, e `ς` a `σ`.
            _ => saida
                .extend(letra.to_uppercase().flat_map(char::to_lowercase).filter(|l| !acento(l))),
        }
    }
}
