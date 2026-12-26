//! Linhas, colunas e células da Visão em Tabela.

#[allow(dead_code)]
mod comum;

use comum::{escrever, separador, valor};
use openjsoneditor_core::{
    analise::Tipo,
    conteudo::Conteudo,
    edicao::{self, Lugar as Onde, Recusa},
    tabela::{DoItem, Lugar, Tabela, array_do_item, primeiro_array},
};
use proptest::prelude::*;
use std::sync::atomic::AtomicBool;

static NUNCA: AtomicBool = AtomicBool::new(false);

fn conteudo(texto: &str) -> Conteudo {
    Conteudo::analisar(texto.to_owned(), &NUNCA).expect("Texto sem Erro")
}

fn item(conteudo: &Conteudo, caminho: &str) -> usize {
    (0..conteudo.estrutura().quantos_itens())
        .find(|&item| conteudo.caminho_legivel(item) == caminho)
        .unwrap_or_else(|| panic!("{caminho} não existe"))
}

/// Nome e repetição de cada coluna.
fn colunas(tabela: &Tabela) -> Vec<(&str, usize)> {
    tabela.colunas().iter().map(|coluna| (&*coluna.nome, coluna.repeticao)).collect()
}

#[test]
fn colunas_na_ordem_em_que_aparecem_e_celulas_so_onde_ha_chave() {
    let conteudo = conteudo(r#"[{"b": 1, "a": null}, {"c": 2, "a": 3}, {}, {"\u0062": 4}]"#);
    let tabela = Tabela::nova(&conteudo, 0).unwrap();
    assert_eq!(colunas(&tabela), [("b", 0), ("a", 0), ("c", 0)]);
    assert_eq!(tabela.quantas_linhas(), 4);
    let valor = |linha, coluna| tabela.campo(linha, coluna).map(|item| conteudo.valor(item));
    assert_eq!([0, 1, 2].map(|coluna| valor(0, coluna)), [Some("1"), Some("null"), None]);
    assert_eq!([0, 1, 2].map(|coluna| valor(1, coluna)), [None, Some("3"), Some("2")]);
    assert_eq!([0, 1, 2].map(|coluna| valor(2, coluna)), [None; 3]);
    assert_eq!(valor(3, 0), Some("4"), "a mesma chave, escrita com escape");
}

#[test]
fn cada_chave_repetida_tem_a_sua_coluna_e_e_editada_sozinha() {
    let texto = r#"[{"a": 1}, {"a": 2, "b": 0, "a": 3}]"#;
    let conteudo = conteudo(texto);
    let tabela = Tabela::nova(&conteudo, 0).unwrap();
    assert_eq!(colunas(&tabela), [("a", 0), ("b", 0), ("a", 1)]);
    let segundo = tabela.campo(1, 2).unwrap();
    let troca = edicao::trocar_valor(&conteudo, segundo, "9").unwrap();
    let mut novo = texto.to_owned();
    novo.replace_range(troca.trecho, &troca.novo);
    assert_eq!(novo, r#"[{"a": 1}, {"a": 2, "b": 0, "a": 9}]"#);
}

#[test]
fn o_tipo_de_uma_coluna_e_o_mais_comum_entre_os_que_se_digitam() {
    let conteudo = conteudo(
        r#"[
            {"numero": 1, "empate": 1, "logico": true, "nulo": null, "resto": {}},
            {"numero": 2, "empate": "", "logico": false, "nulo": null, "resto": []},
            {"numero": "", "logico": 0, "nulo": null, "resto": 5}
        ]"#,
    );
    let tabela = Tabela::nova(&conteudo, 0).unwrap();
    let tipos: Vec<Tipo> = tabela.colunas().iter().map(|coluna| coluna.tipo).collect();
    let esperados = [Tipo::Numero, Tipo::Texto, Tipo::Booleano, Tipo::Texto, Tipo::Numero];
    assert_eq!(tipos, esperados);
    // O que se digita em uma célula ausente segue o tipo da coluna, e entra no fim do objeto.
    let linha = tabela.objeto(2).unwrap();
    assert_eq!(edicao::valor_do_tipo(Tipo::Numero, "x"), Err(Recusa::NumeroInvalido));
    let valor = edicao::valor_do_tipo(tipos[1], "7").unwrap();
    let nova = edicao::inserir(&conteudo, Onde::NoFim(linha), Some("empate"), &valor).unwrap();
    assert!(nova.troca.novo.contains(r#""empate": "7""#), "{:?}", nova.troca);
}

#[test]
fn a_tabela_segue_o_array_de_objetos_mais_proximo() {
    let conteudo = conteudo(
        r#"{"nome": "x", "listas": [1], "pessoas": [{"fones": ["1"], "filhos": [{"n": 1}]}],
            "vazio": [], "misto": [{}, 1]}"#,
    );
    let de = |caminho| array_do_item(&conteudo, item(&conteudo, caminho));
    let pessoas = DoItem::DeObjetos(item(&conteudo, "$.pessoas"));
    assert_eq!(de("$.pessoas"), pessoas);
    assert_eq!(de("$.pessoas[0].fones[0]"), pessoas, "um array de textos não é uma Tabela");
    let filhos = item(&conteudo, "$.pessoas[0].filhos");
    assert_eq!(de("$.pessoas[0].filhos[0].n"), DoItem::DeObjetos(filhos));
    assert_eq!(de("$.nome"), DoItem::ForaDeArrays);
    for caminho in ["$.listas[0]", "$.vazio", "$.misto[0]"] {
        assert_eq!(de(caminho), DoItem::DeOutros, "{caminho}");
    }
    assert_eq!(primeiro_array(&conteudo), Some(item(&conteudo, "$.pessoas")));
}

#[test]
fn o_cursor_do_texto_leva_a_sua_celula() {
    let texto = r#"{"x": 1, "l": [{"a": {"b": 10}} , {"c": 2 }]}"#;
    let conteudo = conteudo(texto);
    let tabela = Tabela::nova(&conteudo, item(&conteudo, "$.l")).unwrap();
    let em = |trecho: &str| tabela.lugar_da_posicao(&conteudo, texto.find(trecho).unwrap());
    assert_eq!(em("10"), Some(Lugar { linha: 0, coluna: Some(0) }));
    assert_eq!(em("2 }"), Some(Lugar { linha: 1, coluna: Some(1) }));
    assert_eq!(em("}]}"), Some(Lugar { linha: 1, coluna: None }));
    assert_eq!(em(", {\"c"), None);
    assert_eq!(em("\"x\""), None);
}

proptest! {
    /// Nenhum Campo some: cada um tem uma célula só sua, sob a sua chave.
    #[test]
    fn todo_campo_tem_a_sua_celula(
        valor in valor(),
        separadores in prop::collection::vec(separador(), 1..6),
    ) {
        let conteudo = conteudo(&escrever(&valor, &separadores, &[false]).0);
        let estrutura = conteudo.estrutura();
        for array in 0..estrutura.quantos_itens() {
            let Some(tabela) = Tabela::nova(&conteudo, array) else { continue };
            for (linha, objeto) in estrutura.filhos(array).enumerate() {
                prop_assert_eq!(tabela.objeto(linha), Some(objeto));
                let da_linha = Lugar { linha, coluna: None };
                prop_assert_eq!(tabela.lugar(&conteudo, objeto), Some(da_linha));
                for campo in estrutura.filhos(objeto) {
                    let lugar = tabela.lugar(&conteudo, campo).unwrap();
                    let coluna = lugar.coluna.unwrap();
                    prop_assert_eq!(lugar.linha, linha);
                    prop_assert_eq!(tabela.campo(linha, coluna), Some(campo));
                    let chave: String = conteudo.chave(campo).collect();
                    prop_assert_eq!(&tabela.colunas()[coluna].nome, &chave);
                    for dentro in estrutura.dentro(campo) {
                        prop_assert_eq!(tabela.lugar(&conteudo, dentro), Some(lugar));
                    }
                }
            }
        }
    }
}
