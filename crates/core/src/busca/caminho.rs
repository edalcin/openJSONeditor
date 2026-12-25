//! Caminho no formato do JSONPath, só com nomes, índices, `*` e `..`.

use super::{Falha, consultar};
use crate::{
    analise::{Tipo, sem_escapes},
    conteudo::Conteudo,
    projecao::so_de_objetos,
    selecao::Alvo,
};
use std::sync::atomic::AtomicBool;

pub(super) struct Caminho(Vec<Passo>);

struct Passo {
    /// Veio depois de `..`: vale em qualquer profundidade.
    em_todos: bool,
    seletor: Seletor,
}

enum Seletor {
    Nome(String),
    /// Negativo a partir do fim.
    Indice(isize),
    Todos,
}

impl Caminho {
    /// Ausente se o termo está incompleto ou usa algo mais do JSONPath, como filtros e fatias.
    pub fn ler(termo: &str) -> Option<Self> {
        let mut resto = termo.trim_end().strip_prefix('$')?;
        let mut passos = Vec::new();
        while !resto.is_empty() {
            let depois_do_ponto = resto.strip_prefix('.');
            let em_todos = resto.starts_with("..");
            resto = depois_do_ponto.unwrap_or(resto);
            resto = resto.strip_prefix('.').filter(|_| em_todos).unwrap_or(resto);
            let com_colchete = resto.strip_prefix('[').filter(|_| {
                // `$.[0]` não existe; `$[0]` e `$..[0]`, sim.
                em_todos || depois_do_ponto.is_none()
            });
            let (seletor, seguinte) = if let Some(dentro) = com_colchete {
                entre_colchetes(dentro)?
            } else {
                depois_do_ponto?;
                match resto.strip_prefix('*') {
                    Some(seguinte) => (Seletor::Todos, seguinte),
                    None => nome(resto)?,
                }
            };
            passos.push(Passo { em_todos, seletor });
            resto = seguinte;
        }
        Some(Self(passos))
    }

    pub fn percorrer(
        &self,
        conteudo: &Conteudo,
        cancelar: &AtomicBool,
    ) -> Result<Vec<Alvo>, Falha> {
        let estrutura = conteudo.estrutura();
        let Some(raiz) = estrutura.raiz() else { return Ok(Vec::new()) };
        let composta = matches!(conteudo.item(raiz).tipo, Tipo::Objeto | Tipo::Array);
        let mut atuais = vec![if composta { Alvo::No(raiz) } else { Alvo::Campo(raiz) }];
        for Passo { em_todos, seletor } in &self.0 {
            let mut novos = Vec::new();
            let mut lidos = 0;
            let mut ler = |pai| {
                consultar(lidos, cancelar)?;
                lidos += 1;
                seletor.escolher(conteudo, pai, &mut novos);
                Ok(())
            };
            // Onde termina o que já foi lido, porque um item pode estar dentro de outro.
            let mut fim = 0;
            for alvo in &atuais {
                let item = alvo.item();
                if *em_todos {
                    let dentro = item.max(fim)..estrutura.dentro(item).end.max(fim);
                    fim = dentro.end;
                    dentro.into_iter().try_for_each(&mut ler)?;
                } else {
                    ler(item)?;
                }
            }
            novos.sort_unstable_by_key(|alvo| alvo.item());
            atuais = novos;
        }
        Ok(atuais)
    }
}

impl Seletor {
    /// Acrescenta os itens escolhidos entre os que o `pai` contém.
    fn escolher(&self, conteudo: &Conteudo, pai: usize, escolhidos: &mut Vec<Alvo>) {
        let estrutura = conteudo.estrutura();
        let tipo = conteudo.item(pai).tipo;
        let mut filhos = estrutura.filhos(pai);
        // Um objeto em um array só de objetos não tem Campo.
        let alvo = |sem_campo: bool| if sem_campo { Alvo::No } else { Alvo::Campo };
        let sem_campo = || tipo == Tipo::Array && so_de_objetos(estrutura, pai);
        match self {
            Self::Nome(nome) if tipo == Tipo::Objeto => escolhidos
                .extend(filhos.filter(|&filho| conteudo.chave_igual(filho, nome)).map(Alvo::Campo)),
            Self::Indice(indice) if tipo == Tipo::Array => {
                let posicao = match usize::try_from(*indice) {
                    Ok(posicao) => Some(posicao),
                    Err(_) => estrutura.filhos(pai).count().checked_add_signed(*indice),
                };
                let filho = posicao.and_then(|posicao| filhos.nth(posicao));
                escolhidos.extend(filho.map(|filho| alvo(sem_campo())(filho)));
            }
            Self::Todos => escolhidos.extend(filhos.map(alvo(sem_campo()))),
            _ => {}
        }
    }
}

/// Nome depois de um ponto. Aceita mais que o RFC 9535, como em `$.dwc:genus` e `$.@id`.
fn nome(texto: &str) -> Option<(Seletor, &str)> {
    let fim = texto.find(['.', '[', ']', '*', '\'', '"', '(', ')']).unwrap_or(texto.len());
    let (nome, resto) = texto.split_at(fim);
    // O que vem depois precisa começar outro passo.
    let completo = !nome.trim().is_empty() && (resto.is_empty() || resto.starts_with(['.', '[']));
    completo.then(|| (Seletor::Nome(nome.trim().to_owned()), resto))
}

fn entre_colchetes(texto: &str) -> Option<(Seletor, &str)> {
    let texto = texto.trim_start();
    let (seletor, resto) = if let Some(resto) = texto.strip_prefix('*') {
        (Seletor::Todos, resto)
    } else if let Some(aspas @ ('\'' | '"')) = texto.chars().next() {
        let (nome, resto) = entre_aspas(&texto[1..], aspas)?;
        (Seletor::Nome(nome), resto)
    } else {
        let fim = texto.find(|c: char| c != '-' && !c.is_ascii_digit())?;
        (Seletor::Indice(texto[..fim].parse().ok()?), &texto[fim..])
    };
    Some((seletor, resto.trim_start().strip_prefix(']')?))
}

/// Lê até as aspas que fecham o nome e decodifica os seus escapes.
fn entre_aspas(texto: &str, aspas: char) -> Option<(String, &str)> {
    let mut em_json = "\"".to_owned();
    let mut letras = texto.char_indices();
    while let Some((posicao, letra)) = letras.next() {
        match letra {
            _ if letra == aspas => {
                em_json.push('"');
                // Metade de um par substituto não é um nome.
                let nome = String::from_utf8(sem_escapes(&em_json).into_owned()).ok()?;
                return Some((nome, &texto[posicao + 1..]));
            }
            // A outra aspa pode vir sem escape, mas não em um texto do JSON.
            '"' => em_json.push_str("\\\""),
            '\\' => match letras.next()?.1 {
                '\'' => em_json.push('\''),
                'u' => {
                    let codigo = texto.get(posicao + 2..posicao + 6)?;
                    if !codigo.bytes().all(|letra| letra.is_ascii_hexdigit()) {
                        return None;
                    }
                    em_json.push_str("\\u");
                }
                escape @ ('"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't') => {
                    em_json.extend(['\\', escape]);
                }
                _ => return None,
            },
            _ => em_json.push(letra),
        }
    }
    None
}
