//! Linhas da Visão em Árvore.

#[allow(dead_code)]
mod comum;

use comum::{escrever, separador, valor};
use openjsoneditor_core::{
    arvore::{Arvore, alvo_do_item, irmao},
    conteudo::{Conteudo, Mudanca},
    projecao::{Cores, Dobras, Projecao},
};
use proptest::prelude::*;
use std::{
    collections::HashSet,
    sync::{Arc, atomic::AtomicBool},
};

static NUNCA: AtomicBool = AtomicBool::new(false);

fn conteudo(texto: &str) -> Arc<Conteudo> {
    Arc::new(Conteudo::analisar(texto.to_owned(), &NUNCA).expect("Texto sem Erro"))
}

/// Cada linha pelo caminho do seu item.
fn linhas(arvore: &Arvore, conteudo: &Conteudo) -> Vec<String> {
    arvore.linhas().iter().map(|linha| conteudo.caminho_legivel(linha.item)).collect()
}

fn item(conteudo: &Conteudo, caminho: &str) -> usize {
    (0..conteudo.estrutura().quantos_itens())
        .find(|&item| conteudo.caminho_legivel(item) == caminho)
        .unwrap_or_else(|| panic!("{caminho} não existe"))
}

#[test]
fn abre_com_o_primeiro_nivel_e_expande_so_o_caminho() {
    let conteudo = conteudo(r#"{"a": {"b": [1, {"c": 2}]}, "d": {"e": 3}}"#);
    let mut arvore = Arvore::nova(&conteudo);
    assert_eq!(linhas(&arvore, &conteudo), ["$", "$.a", "$.d"]);

    let fundo = item(&conteudo, "$.a.b[1].c");
    assert!(arvore.abrir_caminho(&conteudo, fundo));
    let abertas = ["$", "$.a", "$.a.b", "$.a.b[0]", "$.a.b[1]", "$.a.b[1].c", "$.d"];
    assert_eq!(linhas(&arvore, &conteudo), abertas);
    assert!(!arvore.abrir_caminho(&conteudo, fundo), "já aparece");

    // Ao recolher, o ramo responde pelo que esconde. Ao expandir, volta como estava.
    let a = item(&conteudo, "$.a");
    arvore.alternar(&conteudo, a);
    assert_eq!(linhas(&arvore, &conteudo), ["$", "$.a", "$.d"]);
    assert_eq!(arvore.linha_de(fundo), Some(1));
    arvore.alternar(&conteudo, a);
    assert_eq!(linhas(&arvore, &conteudo), abertas);
    assert_eq!(arvore.depois_de(1), 6);
    assert_eq!(arvore.pai(5), Some(4));
}

#[test]
fn a_posicao_do_texto_leva_a_linha_mais_interna_que_aparece() {
    let texto = r#"{"a": {"b": 10}, "c": 2 }"#;
    let conteudo = conteudo(texto);
    let mut arvore = Arvore::nova(&conteudo);
    let na_linha = |arvore: &Arvore, trecho: &str| {
        let linha = arvore.linha_da_posicao(&conteudo, texto.find(trecho).unwrap()).unwrap();
        conteudo.caminho_legivel(arvore.linhas()[linha].item)
    };
    assert_eq!(na_linha(&arvore, "10"), "$.a");
    assert_eq!(na_linha(&arvore, "2 }"), "$.c");
    assert_eq!(na_linha(&arvore, " \"c\""), "$");
    arvore.alternar(&conteudo, item(&conteudo, "$.a"));
    assert_eq!(na_linha(&arvore, "10"), "$.a.b");
}

#[test]
fn uma_edicao_mantem_o_que_estava_expandido() {
    let antigo = conteudo(r#"{"a": {"b": 1}, "c": {"d": 2}}"#);
    let mut arvore = Arvore::nova(&antigo);
    arvore.alternar(&antigo, item(&antigo, "$.c"));
    let novo = conteudo(r#"{"x": 0, "a": {"b": 1}, "c": {"d": 2}}"#);
    let arvore = arvore.acompanhar(&antigo, &novo, &[Mudanca::nova(1, 1, 9)]);
    assert_eq!(linhas(&arvore, &novo), ["$", "$.x", "$.a", "$.c", "$.c.d"]);
}

#[test]
fn um_documento_que_ganha_um_valor_abre_o_primeiro_nivel() {
    let vazio = conteudo("");
    let arvore = Arvore::nova(&vazio);
    assert!(arvore.linhas().is_empty());
    let novo = conteudo(r#"{"a": 1}"#);
    let arvore = arvore.acompanhar(&vazio, &novo, &[Mudanca::nova(0, 0, 8)]);
    assert_eq!(linhas(&arvore, &novo), ["$", "$.a"]);
}

proptest! {
    /// Cada item aparece uma vez ou é representado por um ramo recolhido que o contém.
    #[test]
    fn todo_item_tem_a_sua_linha(
        valor in valor(),
        separadores in prop::collection::vec(separador(), 1..6),
        alternados in prop::collection::vec(any::<prop::sample::Index>(), 0..12),
    ) {
        let conteudo = conteudo(&escrever(&valor, &separadores, &[false]).0);
        let estrutura = conteudo.estrutura();
        let mut arvore = Arvore::nova(&conteudo);
        for alternado in alternados {
            arvore.alternar(&conteudo, alternado.index(estrutura.quantos_itens()));
        }
        for item in 0..estrutura.quantos_itens() {
            let mut acima: Vec<usize> =
                std::iter::successors(Some(item), |&item| estrutura.pai(item)).collect();
            acima.reverse();
            let esperado = acima.iter().copied()
                .find(|&acima| acima == item || !arvore.expandido(acima)).unwrap();
            let linha = arvore.linha_de(item).unwrap();
            prop_assert_eq!(arvore.linhas()[linha].item, esperado);
            if esperado == item {
                prop_assert_eq!(arvore.linhas()[linha].nivel, acima.len() - 1);
                let pai = arvore.pai(linha).map(|pai| arvore.linhas()[pai].item);
                prop_assert_eq!(pai, estrutura.pai(item));
            }
        }
        let itens: HashSet<usize> = arvore.linhas().iter().map(|linha| linha.item).collect();
        prop_assert_eq!(itens.len(), arvore.linhas().len());
    }

    /// O alvo escolhido na Árvore existe no Diagrama com tudo aberto, e os irmãos são recíprocos.
    #[test]
    fn todo_item_tem_um_alvo_no_diagrama(valor in valor()) {
        let conteudo = conteudo(&escrever(&valor, &[(String::new(), None)], &[false]).0);
        let projecao =
            Projecao::nova(conteudo.clone(), &Dobras::default(), &mut Cores::default(), &NUNCA)
                .unwrap();
        for item in 0..conteudo.estrutura().quantos_itens() {
            let alvo = alvo_do_item(&conteudo, item);
            prop_assert!(alvo.posicao(&projecao).is_some(), "{alvo:?}");
            if let Some(seguinte) = irmao(&conteudo, item, true) {
                prop_assert_eq!(irmao(&conteudo, seguinte, false), Some(item));
            }
        }
    }
}
