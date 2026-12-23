//! Última versão sem Erro de um Documento, e como reconhecer nela os itens de outra versão.

use crate::analise::{Estrutura, Falha, Item, Tipo, analisar, caracteres, sem_escapes};
use std::{borrow::Cow, sync::atomic::AtomicBool};

/// Texto sem Erro, com a sua estrutura.
#[derive(Debug, Default)]
pub struct Conteudo {
    texto: String,
    estrutura: Estrutura,
}

impl Conteudo {
    pub fn analisar(texto: String, cancelar: &AtomicBool) -> Result<Self, Falha> {
        let estrutura = analisar(&texto, cancelar)?;
        Ok(Self { texto, estrutura })
    }

    pub fn texto(&self) -> &str {
        &self.texto
    }

    pub fn estrutura(&self) -> &Estrutura {
        &self.estrutura
    }

    pub fn item(&self, indice: usize) -> &Item {
        self.estrutura.item(indice)
    }

    /// Valor como foi escrito.
    pub fn valor(&self, indice: usize) -> &str {
        &self.texto[self.item(indice).valor.intervalo()]
    }

    /// Chave sem aspas nem escapes. Vazia se o item não está em um objeto.
    pub fn chave(&self, indice: usize) -> impl Iterator<Item = char> {
        self.chave_escrita(indice).into_iter().flat_map(caracteres)
    }

    fn chave_escrita(&self, indice: usize) -> Option<&str> {
        Some(&self.texto[self.item(indice).chave?.intervalo()])
    }

    fn chave_para_comparar(&self, indice: usize) -> Option<Cow<'_, [u8]>> {
        self.chave_escrita(indice).map(sem_escapes)
    }

    fn caminho(&self, alvo: usize) -> Vec<Passo<'_>> {
        let mut caminho = Vec::new();
        let Some(mut atual) = self.estrutura.raiz() else { return caminho };
        while atual != alvo {
            let antes = self.estrutura.filhos(atual).take_while(|&filho| filho <= alvo);
            let Some((indice, filho)) = antes.enumerate().last() else { break };
            caminho.push(match self.chave_para_comparar(filho) {
                Some(chave) => {
                    let iguais =
                        self.estrutura.filhos(atual).take(indice).filter(|&irmao| {
                            self.chave_para_comparar(irmao).as_ref() == Some(&chave)
                        });
                    Passo::Chave { ocorrencia: iguais.count(), chave }
                }
                None => Passo::Indice(indice),
            });
            atual = filho;
        }
        caminho
    }

    fn no_caminho(&self, caminho: &[Passo]) -> Option<usize> {
        caminho.iter().try_fold(self.estrutura.raiz()?, |atual, passo| {
            let tipo = self.item(atual).tipo;
            let mut filhos = self.estrutura.filhos(atual);
            match passo {
                Passo::Chave { chave, ocorrencia } if tipo == Tipo::Objeto => filhos
                    .filter(|&filho| self.chave_para_comparar(filho).as_ref() == Some(chave))
                    .nth(*ocorrencia),
                Passo::Indice(indice) if tipo == Tipo::Array => filhos.nth(*indice),
                _ => None,
            }
        })
    }
}

/// Passo do caminho da raiz até um item.
enum Passo<'a> {
    Chave {
        chave: Cow<'a, [u8]>,
        /// Quantas chaves iguais vêm antes no mesmo objeto.
        ocorrencia: usize,
    },
    Indice(usize),
}

/// Troca de um trecho do Texto, em bytes UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mudanca {
    pub inicio: usize,
    pub fim_antigo: usize,
    pub fim_novo: usize,
}

impl Mudanca {
    /// Nova posição de um byte do Texto. Ausente se ele estava no trecho trocado.
    fn mover(self, posicao: usize) -> Option<usize> {
        if posicao < self.inicio {
            Some(posicao)
        } else if posicao >= self.fim_antigo {
            Some(posicao - self.fim_antigo + self.fim_novo)
        } else {
            None
        }
    }

    fn invertida(self) -> Self {
        Self { inicio: self.inicio, fim_antigo: self.fim_novo, fim_novo: self.fim_antigo }
    }
}

/// Item de `novo` que era o item `indice` de `antigo`.
///
/// `mudancas` levam do Texto antigo ao novo, em ordem. O item é reconhecido pela posição e, se o
/// seu começo foi trocado, pelo caminho no Documento.
pub fn acompanhar(
    indice: usize,
    antigo: &Conteudo,
    novo: &Conteudo,
    mudancas: &[Mudanca],
) -> Option<usize> {
    seguir(indice, antigo, novo, mudancas.iter().copied())
}

/// Item de `antigo` que veio a ser o item `indice` de `novo`. Inverso de [`acompanhar`].
pub fn origem(
    indice: usize,
    antigo: &Conteudo,
    novo: &Conteudo,
    mudancas: &[Mudanca],
) -> Option<usize> {
    seguir(indice, novo, antigo, mudancas.iter().rev().map(|mudanca| mudanca.invertida()))
}

fn seguir(
    indice: usize,
    de: &Conteudo,
    para: &Conteudo,
    mut mudancas: impl Iterator<Item = Mudanca>,
) -> Option<usize> {
    let inicio = de.item(indice).valor.intervalo().start;
    match mudancas.try_fold(inicio, |posicao, mudanca| mudanca.mover(posicao)) {
        Some(posicao) => para.estrutura.item_em(posicao),
        None => para.no_caminho(&de.caminho(indice)),
    }
}
