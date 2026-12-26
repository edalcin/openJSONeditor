//! O que `Enter` insere, por exemplos. `|` marca o cursor.

use openjsoneditor_core::digitacao::{Linha, no_codigo, quebrar};

/// Tecla `Enter` em um Texto com CRLF.
fn enter(texto: &str) -> String {
    let (antes, depois) = texto.split_once('|').unwrap();
    let mut abaixo = depois.split("\r\n");
    let linha = Linha {
        antes: antes.rsplit("\r\n").next().unwrap(),
        depois: abaixo.next().unwrap(),
        seguinte: abaixo.next().unwrap_or_default(),
    };
    let mut quebra = quebrar(linha, "\r\n", true, || no_codigo([antes].into_iter()));
    quebra.novo.insert(quebra.cursor, '|');
    format!("{antes}{}{depois}", quebra.novo)
}

#[test]
fn enter_copia_o_fim_de_linha_e_o_recuo() {
    for (antes, depois) in [
        ("{\r\n  \"a\": 1,|\r\n}", "{\r\n  \"a\": 1,\r\n  |\r\n}"),
        ("{\r\n\t\"a\": 1,|\r\n}", "{\r\n\t\"a\": 1,\r\n\t|\r\n}"),
        // No meio do recuo, vale o recuo inteiro da linha.
        ("[\r\n | 1\r\n]", "[\r\n \r\n  | 1\r\n]"),
        // Depois de uma abertura, um nível a mais ou o recuo que já existe abaixo.
        ("{|", "{\r\n  |"),
        ("{|\r\n    \"a\": 1\r\n}", "{\r\n    |\r\n    \"a\": 1\r\n}"),
        ("{\r\n  \"a\": [|]\r\n}", "{\r\n  \"a\": [\r\n    |\r\n  ]\r\n}"),
        // Em texto e em comentário, a abertura não conta.
        ("[\"{|}\"]", "[\"{\r\n|}\"]"),
        ("// {|", "// {\r\n|"),
        ("/* \"\r\n {|} */", "/* \"\r\n {\r\n |} */"),
    ] {
        assert_eq!(enter(antes), depois, "{antes:?}");
    }
}

#[test]
fn o_codigo_volta_depois_de_textos_e_comentarios() {
    for (comeco, esperado) in [
        (r#"["\\", {"#, true),
        (r#"["\", {"#, false),
        (r#"["\\\", {"#, false),
        ("// \"\n{", true),
        ("[\"sem fim\n{", true),
        ("/* \" */{", true),
        ("/*/ {", false),
        ("/* // */{", true),
        ("[\"// \", {", true),
    ] {
        // Em pedaços de qualquer tamanho.
        for corte in 0..=comeco.len() {
            let (um, outro) = comeco.split_at(corte);
            assert_eq!(no_codigo([um, outro].into_iter()), esperado, "{comeco:?}");
        }
    }
}
