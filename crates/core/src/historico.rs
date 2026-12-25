//! Reconhece no editor de Texto o desfazer e o refazer das edições do Diagrama.

use crate::{conteudo::Mudanca, edicao::Troca};
use std::{
    collections::{VecDeque, hash_map::DefaultHasher},
    hash::{Hash as _, Hasher as _},
    ops::Range,
};

/// O histórico do editor guarda até este número de passos.
const PASSOS: usize = 1000;

/// Edições do Diagrama que o desfazer pode trazer de volta.
///
/// O editor informa o desfazer como uma troca qualquer, sem dizer para onde foi cada item. Depois de
/// mover um item, reconhecê-los pelo caminho confundiria os dois que trocaram de lugar.
#[derive(Debug, Default)]
pub struct Historico(VecDeque<Feita>);

#[derive(Debug)]
struct Feita {
    mudanca: Mudanca,
    /// Resumos do trecho antes e depois, no lugar de cópias que podem ser grandes.
    antes: u64,
    depois: u64,
}

impl Historico {
    /// Guarda uma troca feita em `texto`.
    pub fn registrar(&mut self, troca: &Troca, texto: &str) {
        if self.0.len() == PASSOS {
            self.0.pop_front();
        }
        self.0.push_back(Feita {
            mudanca: troca.mudanca(),
            antes: resumir(&texto[troca.trecho.clone()]),
            depois: resumir(&troca.novo),
        });
    }

    /// A mudança com o destino de cada item, se ela desfaz ou refaz uma das guardadas.
    ///
    /// `escrito` lê um trecho do Texto que a mudança deixou.
    pub fn reconhecer(
        &self,
        mudanca: &Mudanca,
        escrito: impl FnOnce(Range<usize>) -> String,
    ) -> Option<Mudanca> {
        let mut candidatas = self
            .0
            .iter()
            .rev()
            .flat_map(|feita| {
                [(feita.mudanca.invertida(), feita.antes), (feita.mudanca.clone(), feita.depois)]
            })
            .filter(|(candidata, _)| candidata.mesmo_trecho(mudanca))
            .peekable();
        candidatas.peek()?;
        let escrito = resumir(&escrito(mudanca.trecho_novo()));
        candidatas.find(|&(_, resumo)| resumo == escrito).map(|(candidata, _)| candidata)
    }
}

fn resumir(texto: &str) -> u64 {
    let mut resumo = DefaultHasher::new();
    texto.hash(&mut resumo);
    resumo.finish()
}
