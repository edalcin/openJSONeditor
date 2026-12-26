//! O que `Enter` insere no Texto, com as regras de recuo do editor do GPUI Kit.

use crate::analise::{Falha, TipoDeErro, analisar};
use std::sync::atomic::AtomicBool;

/// O que cada nível acrescenta ao recuo.
const NIVEL: &str = "  ";

/// A linha do cursor, sem o LF do fim. O CR pode vir em `depois`.
#[derive(Clone, Copy, Debug)]
pub struct Linha<'a> {
    pub antes: &'a str,
    pub depois: &'a str,
    /// A linha de baixo.
    pub seguinte: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quebra {
    pub novo: String,
    /// Onde o cursor fica dentro de `novo`.
    pub cursor: usize,
}

/// Quebra a linha no cursor com este fim de linha.
///
/// `abrir_par` separa em três linhas um `{}` ou `[]` com o cursor no meio. `no_codigo` diz se o
/// cursor está fora de texto e de comentário, e só é consultada depois de uma abertura.
pub fn quebrar(
    linha: Linha,
    fim_de_linha: &str,
    abrir_par: bool,
    no_codigo: impl FnOnce() -> bool,
) -> Quebra {
    let Linha { antes, depois, seguinte } = linha;
    let mut atual = recuo(antes).to_owned();
    if atual.len() == antes.len() {
        atual.push_str(recuo(depois));
    }
    let par = abrir_par
        && ((antes.ends_with('{') && depois.starts_with('}'))
            || (antes.ends_with('[') && depois.starts_with(']')));
    let maior = largura(recuo(seguinte)) > largura(&atual);
    let abre = antes.trim_end().ends_with(['{', '[']);
    let no_codigo = (par || (abre && !maior)) && no_codigo();

    let mut novo = fim_de_linha.to_owned();
    if par && no_codigo {
        novo.push_str(&atual);
        novo.push_str(NIVEL);
        let cursor = novo.len();
        novo.push_str(fim_de_linha);
        novo.push_str(&atual);
        return Quebra { novo, cursor };
    }
    if maior {
        novo.push_str(recuo(seguinte));
    } else {
        novo.push_str(&atual);
        if no_codigo {
            novo.push_str(NIVEL);
        }
    }
    Quebra { cursor: novo.len(), novo }
}

/// O cursor está logo depois de um valor, e a vírgula entre ele e o próximo item é o que falta.
///
/// Só vê o primeiro Erro do Texto: depois dele, não se sabe onde o cursor está.
pub fn falta_virgula(texto: &str, cursor: usize) -> bool {
    let (antes, depois) = texto.split_at(cursor);
    // Quase todo `Enter` acaba aqui, sem analisar o Texto.
    let apos_valor = antes.ends_with(|c: char| c.is_ascii_alphanumeric() || "\"]}".contains(c));
    let depois = depois.trim_start();
    if !apos_valor || depois.is_empty() || depois.starts_with([',', ':', ']', '}']) {
        return false;
    }
    let Err(Falha::Erro(erro)) = analisar(texto, &AtomicBool::new(false)) else { return false };
    erro.tipo == TipoDeErro::FaltaVirgula
        && erro.correcao.is_some_and(|correcao| correcao.trecho.intervalo().start == cursor)
}

fn recuo(linha: &str) -> &str {
    &linha[..linha.len() - linha.trim_start_matches([' ', '\t']).len()]
}

/// Colunas do recuo. Uma tabulação vai até a próxima parada.
fn largura(recuo: &str) -> usize {
    recuo.chars().fold(0, |colunas, letra| match letra {
        '\t' => colunas + NIVEL.len() - colunas % NIVEL.len(),
        _ => colunas + 1,
    })
}

/// O fim deste começo do Texto está fora de texto e de comentário. Vale também com Erro.
pub fn no_codigo<'a>(comeco: impl Iterator<Item = &'a str>) -> bool {
    #[derive(PartialEq)]
    enum Lugar {
        Codigo,
        Texto,
        ComentarioDeLinha,
        ComentarioDeBloco,
    }
    let mut lugar = Lugar::Codigo;
    // Zero depois do que não pode ser o começo de um par, como `\\`, `//` e `*/`.
    let mut anterior = 0;
    for byte in comeco.flat_map(str::bytes) {
        let novo = match (&lugar, anterior, byte) {
            (Lugar::Codigo, _, b'"') => Lugar::Texto,
            (Lugar::Codigo, b'/', b'/') => Lugar::ComentarioDeLinha,
            (Lugar::Codigo, b'/', b'*') => Lugar::ComentarioDeBloco,
            (Lugar::Texto, b'\\', b'\\') => {
                anterior = 0;
                continue;
            }
            // Um texto sem fechamento acaba com a linha.
            (Lugar::Texto, _, b'\n') | (Lugar::ComentarioDeLinha, _, b'\n') => Lugar::Codigo,
            (Lugar::Texto, anterior, b'"') if anterior != b'\\' => Lugar::Codigo,
            (Lugar::ComentarioDeBloco, b'*', b'/') => Lugar::Codigo,
            _ => {
                anterior = byte;
                continue;
            }
        };
        lugar = novo;
        anterior = 0;
    }
    lugar == Lugar::Codigo
}
