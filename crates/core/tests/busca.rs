//! Busca do Diagrama: comparação, caminhos e o que os resultados abrem.

use openjsoneditor_core::{
    busca::{Falha, Resultados, procurar},
    conteudo::Conteudo,
    projecao::{Cores, Dobras, Linha, Projecao},
    selecao::Alvo,
};
use proptest::prelude::*;
use std::{
    collections::BTreeSet,
    sync::{Arc, atomic::AtomicBool},
};

static NUNCA: AtomicBool = AtomicBool::new(false);

fn conteudo(texto: &str) -> Arc<Conteudo> {
    Arc::new(Conteudo::analisar(texto.to_owned(), &NUNCA).expect("Texto sem Erro"))
}

fn achar(conteudo: &Conteudo, termo: &str) -> Resultados {
    procurar(conteudo, termo, &NUNCA).unwrap_or_else(|falha| panic!("{termo}: {falha:?}"))
}

/// Caminho de cada resultado. Os que são Nós levam um `#`.
fn caminhos(texto: &str, termo: &str) -> Vec<String> {
    let conteudo = conteudo(texto);
    let escrever = |alvo: &Alvo| {
        let marca = if matches!(alvo, Alvo::No(_)) { "#" } else { "" };
        conteudo.caminho_legivel(alvo.item()) + marca
    };
    achar(&conteudo, termo).alvos().iter().map(escrever).collect()
}

#[test]
fn trecho_ignora_maiusculas_e_acentos_em_chaves_e_valores() {
    let texto = r#"{
        "Ação": 1, "b": "REAÇÃO em cadeia", "c": "acao", "decomposto": "ac\u0327a\u0303o",
        "ação": "ação", "g": {"x": "nada"}, "rua": "Straße", "grego": "ΟΔΟΣ"
    }"#;
    let achados = ["$['Ação']", "$.b", "$.c", "$.decomposto", "$['ação']"];
    // As letras acentuadas são parte de um nome, e o caminho as mostra sem aspas.
    let achados = achados.map(|caminho| caminho.replace("['", ".").replace("']", ""));
    for termo in ["acao", "AÇÃO", "ac\u{327}a\u{303}o"] {
        assert_eq!(caminhos(texto, termo), achados, "{termo}");
    }
    assert_eq!(caminhos(texto, "STRASSE"), ["$.rua"]);
    assert_eq!(caminhos(texto, "οδος"), ["$.grego"]);
}

#[test]
fn trecho_compara_o_que_o_diagrama_mostra() {
    let longo = format!(r#"{{"longo": "{}fim"}}"#, "x".repeat(5000));
    assert_eq!(caminhos(&longo, "xfim"), ["$.longo"]);
    let texto = r#"{"n": 1.10, "s": "a\tb\"c", "u": "\u0041bc", "o": {}, "l": [true, null, "l"]}"#;
    let casos: [(&str, &[&str]); 8] = [
        ("1.10", &["$.n"]),
        ("a b\"", &["$.s"]),
        ("abc", &["$.u"]),
        ("\\u0041", &[]),
        // Nem os resumos nem os índices contam.
        ("0", &["$.n"]),
        ("{", &[]),
        ("true", &["$.l[0]"]),
        ("l", &["$.l", "$.l[1]", "$.l[2]"]),
    ];
    for (termo, esperado) in casos {
        assert_eq!(caminhos(texto, termo), esperado, "{termo}");
    }
    assert_eq!(caminhos("\"solto\"", "solto"), ["$"]);
    assert!(caminhos(texto, "").is_empty());
    assert!(caminhos("", "a").is_empty());
}

#[test]
fn caminho_aceita_ponto_colchetes_indice_curinga_e_profundidade() {
    let texto = r#"{
        "itens": [{"nome": "a", "sub": {"nome": "b"}}, {"nome": "c"}],
        "lista": [1, {"nome": "d"}, [2, 3]],
        "dwc:genus": 1, "it's \"x\"\n": 2, "a.b": 3, "@id": 4, "nome": 5, "nome": 6
    }"#;
    let casos: [(&str, &[&str]); 17] = [
        ("$", &["$#"]),
        ("$.itens[1].nome", &["$.itens[1].nome"]),
        ("$['itens'][0][\"sub\"]", &["$.itens[0].sub"]),
        ("$.itens[*]", &["$.itens[0]#", "$.itens[1]#"]),
        ("$.itens.*.nome", &["$.itens[0].nome", "$.itens[1].nome"]),
        ("$.itens[-1]", &["$.itens[1]#"]),
        ("$.itens[ 9 ]", &[]),
        ("$.lista[*]", &["$.lista[0]", "$.lista[1]", "$.lista[2]"]),
        ("$.lista[2][1]", &["$.lista[2][1]"]),
        // Cada resultado uma vez, na ordem do Documento, mesmo com um `..` dentro de outro.
        ("$..sub..nome", &["$.itens[0].sub.nome"]),
        ("$.itens..*..nome", &["$.itens[0].nome", "$.itens[0].sub.nome", "$.itens[1].nome"]),
        ("$..[1]", &["$.itens[1]#", "$.lista[1]", "$.lista[2][1]"]),
        ("$.dwc:genus", &["$['dwc:genus']"]),
        ("$.@id ", &["$['@id']"]),
        ("$['it\\'s \"x\"\\n']", &["$['it\\'s \"x\"\\n']"]),
        ("$['a.\\u0062']", &["$['a.b']"]),
        // Uma chave repetida vale por todas.
        ("$.nome", &["$.nome", "$.nome"]),
    ];
    for (termo, esperado) in casos {
        assert_eq!(caminhos(texto, termo), esperado, "{termo}");
    }
    assert_eq!(caminhos(texto, "$..nome").len(), 6);
    assert_eq!(caminhos("7", "$"), ["$"]);
}

#[test]
fn caminho_incompleto_ou_com_mais_recursos_e_invalido() {
    let conteudo = conteudo(r#"{"a": 1}"#);
    let invalidos = [
        "$.",
        "$..",
        "$a",
        "$[",
        "$[0",
        "$['a",
        "$['a'",
        "$[]",
        "$.[0]",
        "$...a",
        "$.a.",
        "$.a]",
        "$[1:2]",
        "$[?@.a]",
        "$['a','b']",
        "$.length()",
        "$[1-]",
        "$['\\x']",
        "$['\\ud800']",
        "$['\\u12']",
        "$['\\u+123']",
        "$.*a",
        "$100[",
    ];
    for termo in invalidos {
        let falha = procurar(&conteudo, termo, &NUNCA).unwrap_err();
        assert_eq!(falha, Falha::CaminhoInvalido, "{termo}");
    }
}

#[test]
fn anda_pelos_resultados_com_volta() {
    let conteudo = conteudo(r#"{"x1": 0, "a": 0, "x2": 0, "b": 0, "x3": 0}"#);
    let resultados = achar(&conteudo, "x");
    let [x1, x2, x3] = *resultados.alvos() else { panic!("{resultados:?}") };
    let entre = x2.item() + 1;
    assert_eq!(resultados.depois(None), Some(x1));
    assert_eq!(resultados.depois(Some(x1.item())), Some(x2));
    assert_eq!(resultados.depois(Some(entre)), Some(x3));
    assert_eq!(resultados.depois(Some(x3.item())), Some(x1));
    assert_eq!(resultados.antes(None), Some(x3));
    assert_eq!(resultados.antes(Some(entre)), Some(x2));
    assert_eq!(resultados.antes(Some(x1.item())), Some(x3));
    assert_eq!((resultados.posicao(x3.item()), resultados.posicao(entre)), (Some(2), None));
    assert_eq!(Resultados::default().depois(None), None);
}

#[test]
fn para_quando_e_cancelada() {
    let conteudo = conteudo(r#"{"a": 1}"#);
    for termo in ["a", "$..a"] {
        let resultado = procurar(&conteudo, termo, &AtomicBool::new(true));
        assert_eq!(resultado, Err(Falha::Cancelada));
    }
}

fn projetar(conteudo: &Arc<Conteudo>, dobras: &Dobras) -> Projecao {
    Projecao::nova(conteudo.clone(), dobras, &mut Cores::default(), &NUNCA).unwrap()
}

/// Quantos resultados cada linha esconde, sem as que não escondem nada.
fn escondidos(projecao: &Projecao, resultados: &Resultados) -> Vec<usize> {
    (0..projecao.campos().len())
        .map(|campo| {
            projecao.escondidos(campo).into_iter().map(|itens| resultados.quantos_em(itens)).sum()
        })
        .filter(|&quantos| quantos > 0)
        .collect()
}

#[test]
fn conta_o_que_recolher_e_os_lotes_escondem_e_abre_so_o_caminho() {
    let objetos: Vec<_> = (0..250).map(|i| format!(r#"{{"v": {{"x": {i}}}}}"#)).collect();
    let numeros: Vec<_> = (0..250).map(|i| i.to_string()).collect();
    let texto = format!(
        r#"{{"g": {{"x": 1, "h": {{"x": 2}}}}, "o": [{}], "n": [{}], "x": 0}}"#,
        objetos.join(","),
        numeros.join(",")
    );
    let conteudo = conteudo(&texto);
    let resultados = achar(&conteudo, "$..x");
    let do_caminho = |termo: &str| achar(&conteudo, termo).alvos()[0];

    let mut dobras = Dobras::default();
    dobras.alternar(do_caminho("$.g").item());
    dobras.alternar(do_caminho("$.o[3].v").item());
    let projecao = projetar(&conteudo, &dobras);
    assert_eq!(escondidos(&projecao, &resultados), [2, 1, 150]);
    let numeros = achar(&conteudo, "$.n[*]");
    assert_eq!(escondidos(&projecao, &numeros), [150]);

    let alvo = do_caminho("$.o[205].v.x");
    assert!(alvo.posicao(&projecao).is_none());
    assert!(dobras.abrir_caminho(&conteudo, alvo.item()));
    let projecao = projetar(&conteudo, &dobras);
    assert!(alvo.posicao(&projecao).is_some());
    // O que não estava no caminho continua escondido.
    assert_eq!(escondidos(&projecao, &resultados), [2, 1]);
    assert!(!dobras.abrir_caminho(&conteudo, alvo.item()));

    let dentro = do_caminho("$.g.h.x");
    assert!(dobras.abrir_caminho(&conteudo, dentro.item()));
    assert!(dentro.posicao(&projetar(&conteudo, &dobras)).is_some());
}

#[test]
fn os_ocultos_e_o_proximo_lote_contam_cada_resultado_uma_vez() {
    // A cada três, uma chave se repete e está oculta.
    let campos: Vec<_> =
        (0..300)
            .map(|i| {
                if i % 3 == 0 {
                    r#""o": {"x": 1}"#.into()
                } else {
                    format!(r#""v{i}": {{"x": 1}}"#)
                }
            })
            .collect();
    let conteudo = conteudo(&format!("{{{}}}", campos.join(",")));
    let mut dobras = Dobras::default();
    dobras.ocultar(BTreeSet::from(["o".to_owned()]).into());
    let resultados = achar(&conteudo, "$..x");
    // Dos 200 visíveis, 100 estão no próximo Lote.
    assert_eq!(escondidos(&projetar(&conteudo, &dobras), &resultados), [100, 100]);
}

fn json() -> impl Strategy<Value = String> {
    let chave = || {
        prop_oneof![
            "[a-c]",
            "[a-zé ]{0,3}",
            Just("it's".into()),
            Just("\\\"\\\\".into()),
            Just("\\n\\u0001'".into()),
            Just("$.x[0]".into()),
            Just("\\ud83d\\ude00".into()),
        ]
    };
    let simples = prop_oneof![Just("1".to_owned()), Just("\"t\"".into()), Just("null".into())];
    simples.prop_recursive(4, 40, 5, move |dentro| {
        let par =
            (chave(), dentro.clone()).prop_map(|(chave, valor)| format!("\"{chave}\":{valor}"));
        prop_oneof![
            prop::collection::vec(par, 0..5).prop_map(|pares| format!("{{{}}}", pares.join(","))),
            prop::collection::vec(dentro, 0..5).prop_map(|itens| format!("[{}]", itens.join(","))),
        ]
    })
}

proptest! {
    /// "Copiar caminho" acha o que foi copiado, e o alvo existe no Diagrama com tudo aberto.
    #[test]
    fn os_caminhos_escritos_acham_o_seu_item(texto in json()) {
        let conteudo = conteudo(&texto);
        let projecao = projetar(&conteudo, &Dobras::default());
        for item in 0..conteudo.estrutura().quantos_itens() {
            for caminho in [conteudo.jsonpath(item).unwrap(), conteudo.caminho_legivel(item)] {
                let resultados = achar(&conteudo, &caminho);
                let posicao = resultados.posicao(item);
                prop_assert!(posicao.is_some(), "{} em {}", caminho, texto);
                prop_assert!(resultados.alvos()[posicao.unwrap()].posicao(&projecao).is_some());
            }
        }
        // `$..*` acha tudo menos a raiz, uma vez cada.
        let tudo = achar(&conteudo, "$..*");
        let itens: Vec<_> = tudo.alvos().iter().map(|alvo| alvo.item()).collect();
        prop_assert_eq!(itens, (1..conteudo.estrutura().quantos_itens()).collect::<Vec<_>>());
        let sem_lotes = projecao.campos().iter().all(|c| !matches!(c.linha, Linha::Mais { .. }));
        prop_assert!(sem_lotes);
    }

    /// Com chaves ocultas, cada resultado aparece no Diagrama ou é contado em uma só linha.
    #[test]
    fn nenhum_resultado_se_perde_ao_ocultar(
        texto in json(),
        ocultas in prop::collection::btree_set("[a-c]", 1..3),
    ) {
        let conteudo = conteudo(&texto);
        let mut dobras = Dobras::default();
        dobras.ocultar(ocultas.into());
        let projecao = projetar(&conteudo, &dobras);
        let tudo = achar(&conteudo, "$..*");
        let aparecem = tudo.alvos().iter().filter(|alvo| alvo.visivel(&projecao) == **alvo);
        let contados: usize = escondidos(&projecao, &tudo).iter().sum();
        prop_assert_eq!(aparecem.count() + contados, tudo.alvos().len(), "{}", texto);
        prop_assert!(tudo.alvos().iter().all(|alvo| alvo.posicao(&projecao).is_some()));
    }
}
