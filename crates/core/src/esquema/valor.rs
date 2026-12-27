//! O Conteudo como o validador o recebe, e a volta do que ele aponta aos itens.

use crate::{
    analise::{Tipo, sem_escapes},
    conteudo::Conteudo,
};
use serde_json::{Map, Number, Value};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
};

const ITENS_POR_CONSULTA: usize = 1024;

/// Texto sem aspas nem escapes. Metade de um par substituto vira o caractere de substituição.
fn texto(escrito: &str) -> String {
    String::from_utf8_lossy(&sem_escapes(escrito)).into_owned()
}

pub(super) fn chave(conteudo: &Conteudo, item: usize) -> String {
    texto(conteudo.chave_escrita(item).expect("todo item de um objeto tem chave"))
}

fn numero(escrito: &str) -> Number {
    // Um número grande demais fica no limite do que o validador compara.
    escrito.parse().unwrap_or_else(|_| {
        let limite = if escrito.starts_with('-') { f64::MIN } else { f64::MAX };
        Number::from_f64(limite).expect("o limite é finito")
    })
}

/// Quantos níveis de objetos e arrays há, sem recursão.
pub(super) fn profundidade(conteudo: &Conteudo) -> usize {
    let estrutura = conteudo.estrutura();
    let mut abertos: Vec<usize> = Vec::new();
    let mut maior = 0;
    for item in 0..estrutura.quantos_itens() {
        while abertos.last().is_some_and(|&fim| fim <= item) {
            abertos.pop();
        }
        if matches!(conteudo.item(item).tipo, Tipo::Objeto | Tipo::Array) {
            abertos.push(estrutura.dentro(item).end);
            maior = maior.max(abertos.len());
        }
    }
    maior
}

/// `None` se for cancelada. É recursiva: a profundidade precisa ser conferida antes.
pub(super) fn converter(conteudo: &Conteudo, item: usize, cancelar: &AtomicBool) -> Option<Value> {
    if item.is_multiple_of(ITENS_POR_CONSULTA) && cancelar.load(Ordering::Relaxed) {
        return None;
    }
    let escrito = conteudo.valor(item);
    let mut filhos = conteudo.estrutura().filhos(item);
    Some(match conteudo.item(item).tipo {
        Tipo::Nulo => Value::Null,
        Tipo::Booleano => Value::Bool(escrito == "true"),
        Tipo::Numero => Value::Number(numero(escrito)),
        Tipo::Texto => Value::String(texto(escrito)),
        Tipo::Array => {
            Value::Array(filhos.map(|f| converter(conteudo, f, cancelar)).collect::<Option<_>>()?)
        }
        // Em uma chave duplicada, vale a última, como na maior parte dos programas.
        Tipo::Objeto => Value::Object(filhos.try_fold(Map::new(), |mut mapa, filho| {
            mapa.insert(chave(conteudo, filho), converter(conteudo, filho, cancelar)?);
            Some(mapa)
        })?),
    })
}

enum Filhos {
    PorChave(HashMap<String, usize>),
    PorIndice(Vec<usize>),
}

/// Acha itens por JSON Pointer. Lembra os filhos do que já percorreu.
pub(super) struct Localizador<'a> {
    conteudo: &'a Conteudo,
    filhos: HashMap<usize, Filhos>,
}

impl<'a> Localizador<'a> {
    pub(super) fn novo(conteudo: &'a Conteudo) -> Self {
        Self { conteudo, filhos: HashMap::new() }
    }

    pub(super) fn filho(&mut self, item: usize, passo: &str) -> Option<usize> {
        let conteudo = self.conteudo;
        let filhos = self.filhos.entry(item).or_insert_with(|| {
            let filhos = conteudo.estrutura().filhos(item);
            if conteudo.item(item).tipo == Tipo::Objeto {
                Filhos::PorChave(filhos.map(|filho| (chave(conteudo, filho), filho)).collect())
            } else {
                Filhos::PorIndice(filhos.collect())
            }
        });
        match filhos {
            Filhos::PorChave(filhos) => filhos.get(passo).copied(),
            Filhos::PorIndice(filhos) => filhos.get(passo.parse::<usize>().ok()?).copied(),
        }
    }

    /// O item apontado, se ele existe.
    pub(super) fn exato(&mut self, ponteiro: &str) -> Option<usize> {
        let mut atual = self.conteudo.estrutura().raiz()?;
        for passo in ponteiro.split('/').skip(1) {
            atual = self.filho(atual, &passo.replace("~1", "/").replace("~0", "~"))?;
        }
        Some(atual)
    }

    /// O item apontado ou, se ele não existe, o mais próximo que o conteria.
    pub(super) fn item(&mut self, ponteiro: &str) -> Option<usize> {
        let mut atual = self.conteudo.estrutura().raiz()?;
        for passo in ponteiro.split('/').skip(1) {
            let passo = passo.replace("~1", "/").replace("~0", "~");
            let Some(filho) = self.filho(atual, &passo) else { break };
            atual = filho;
        }
        Some(atual)
    }
}
