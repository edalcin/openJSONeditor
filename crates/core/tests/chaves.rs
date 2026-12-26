//! Nomes de chave do Documento.

use openjsoneditor_core::{
    chaves::{Chave, filtrar, listar},
    conteudo::Conteudo,
};
use std::{collections::BTreeSet, sync::atomic::AtomicBool};

fn listadas(texto: &str, ocultas: &[&str]) -> Vec<Chave> {
    let nunca = AtomicBool::new(false);
    let conteudo = Conteudo::analisar(texto.to_owned(), &nunca).unwrap();
    let ocultas: BTreeSet<String> = ocultas.iter().map(|&nome| nome.to_owned()).collect();
    listar(&conteudo, &ocultas, &nunca).unwrap()
}

#[test]
fn lista_cada_nome_uma_vez_em_ordem_alfabetica_com_a_contagem() {
    let texto = r#"[{"b": 1, "Ação": {"\u0062": 2}}, {"abc": "z", "Zero": [{"b": 3}]}, {"": 1}]"#;
    let chaves = listadas(texto, &["b", "sumiu"]);
    let resumo: Vec<_> = chaves.iter().map(|chave| (chave.nome.as_str(), chave.quantos)).collect();
    // Uma oculta que o Documento já não tem continua na lista, para poder voltar.
    let esperado = [("", 1), ("abc", 1), ("Ação", 1), ("b", 3), ("sumiu", 0), ("Zero", 1)];
    assert_eq!(resumo, esperado);
}

#[test]
fn a_busca_ignora_maiusculas_e_acentos() {
    let chaves = listadas(r#"{"Ação": 1, "reacao": 2, "outra": 3}"#, &[]);
    let achadas = |trecho| {
        filtrar(&chaves, trecho).into_iter().map(|i| chaves[i].nome.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(achadas("ACAO"), ["Ação", "reacao"]);
    assert_eq!(achadas("").len(), 3);
    assert_eq!(achadas("x").len(), 0);
}
