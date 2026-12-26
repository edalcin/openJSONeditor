//! Análise do Texto, por exemplos, pelo JSONTestSuite e por propriedades.

mod comum;

use comum::{escrever, reconstruir, separador, valor};
use openjsoneditor_core::analise::{
    self, Estrutura, Falha, PROFUNDIDADE_MAXIMA, TipoDeAviso, TipoDeErro, e_json_lines,
};
use proptest::prelude::*;
use std::{fs, path::Path, sync::atomic::AtomicBool, thread};

fn analisar(texto: &str) -> Result<Estrutura, Falha> {
    analise::analisar(texto, &AtomicBool::new(false))
}

/// Avisos do Texto, cada um com o trecho que aponta.
fn avisos(texto: &str) -> Vec<(TipoDeAviso, &str)> {
    let estrutura = analisar(texto).unwrap_or_else(|falha| panic!("{texto}: {falha:?}"));
    estrutura.avisos().iter().map(|aviso| (aviso.tipo, &texto[aviso.trecho.intervalo()])).collect()
}

#[test]
fn erros_apontam_o_ponto_do_problema() {
    use TipoDeErro::*;
    // O trecho apontado fica entre « e ».
    for (tipo, marcado) in [
        (FaltaValor, "{\"a\":«»\n\n"),
        (FaltaValor, "[«,»]"),
        (FaltaValor, "[1,«,»]"),
        (FaltaValor, "{\"a\": «}»"),
        (FaltaValor, "«é»"),
        (FaltaChave, "{«a»: 1}"),
        (FaltaChave, "{\"a\": 1,«,»}"),
        (FaltaDoisPontos, "{\"a\" «1»}"),
        (FaltaDoisPontos, "{\"a\"«»"),
        (FaltaVirgula, "[1 «2»]"),
        (FaltaVirgula, "{\"a\": 1\n«\"»b\": 2}"),
        (FaltaVirgula, "[1«}»"),
        (FaltaVirgula, "[1 «/»]"),
        (ObjetoAberto, "[«{»\"a\": 1"),
        (ArrayAberto, "{\"a\": «[»1,"),
        (TextoAberto, "[«\"abc»\n]"),
        (TextoAberto, "«\"abc\\»"),
        (ComentarioAberto, "[1] «/*» fim"),
        (CaractereDeControle, "\"a«\t»b\""),
        (EscapeInvalido, "\"«\\x»\""),
        (EscapeInvalido, "\"«\\é»\""),
        (EscapeInvalido, "\"«\\u»12g4\""),
        (NumeroInvalido, "[«01»]"),
        (NumeroInvalido, "[«1.»]"),
        (NumeroInvalido, "[«-»]"),
        (NumeroInvalido, "[«1e+»]"),
        (NumeroInvalido, "[«12abc»]"),
        (PalavraInvalida, "[«True»]"),
        (PalavraInvalida, "[«nulo»]"),
        (ConteudoExtra, "{} «{»}"),
    ] {
        let inicio = marcado.find('«').unwrap();
        let fim = marcado.find('»').unwrap() - '«'.len_utf8();
        let texto = marcado.replace(['«', '»'], "");
        match analisar(&texto) {
            Err(Falha::Erro(erro)) => {
                assert_eq!((erro.tipo, erro.trecho.intervalo()), (tipo, inicio..fim), "{marcado}");
            }
            outro => panic!("{marcado}: {outro:?}"),
        }
    }
}

#[test]
fn texto_sem_valor_nao_e_erro() {
    for texto in ["", " \r\n\t", "// nada", "/* nada */\n// mais nada\n"] {
        let estrutura = analisar(texto).unwrap();
        assert_eq!(estrutura.raiz(), None, "{texto:?}");
    }
    assert!(avisos(" \n").is_empty());
}

#[test]
fn json_estrito_nao_tem_aviso() {
    assert!(avisos(r#"{"a": [1.10, -0, 1e5, "//", "/* */", ",]"], "b": {"a": null}}"#).is_empty());
}

#[test]
fn extensoes_geram_um_so_aviso_no_primeiro_ponto() {
    use TipoDeAviso::NaoEstrito;
    assert_eq!(avisos("[1, /* um */ 2, // dois\n]"), [(NaoEstrito, "/* um */")]);
    assert_eq!(avisos("{\"a\": [1,], }"), [(NaoEstrito, ",")]);
    // A vírgula final vem antes do comentário.
    assert_eq!(avisos("[1, // fim\n]"), [(NaoEstrito, ",")]);
}

#[test]
fn chaves_repetidas_no_mesmo_objeto_geram_aviso() {
    use TipoDeAviso::ChaveDuplicada;
    assert_eq!(
        avisos(r#"{"a": {"a": 1}, "b": 2, "\u0061": 3, "a": 4}"#),
        [(ChaveDuplicada, r#""\u0061""#), (ChaveDuplicada, r#""a""#)],
    );
    // O mesmo caractere escrito direto e como par substituto.
    assert_eq!(avisos(r#"{"😀": 1, "\ud83d\ude00": 2}"#), [(ChaveDuplicada, r#""\ud83d\ude00""#)]);
    // Metades diferentes de um par não são a mesma chave.
    assert!(avisos(r#"{"\ud800": 1, "\ud801": 2, "a\\": 3, "a\/": 4}"#).is_empty());
}

#[test]
fn numero_que_mudaria_gera_aviso_e_fica_como_foi_escrito() {
    use TipoDeAviso::NumeroSemPrecisao;
    assert_eq!(
        avisos("[1234567890123456789, 1.10, 1E400]"),
        [(NumeroSemPrecisao, "1234567890123456789"), (NumeroSemPrecisao, "1E400")],
    );
}

#[test]
fn profundidade_e_detectada_sem_estourar_a_pilha() {
    let aninhado = |niveis: usize| "[".repeat(niveis) + &"]".repeat(niveis);

    assert!(avisos(&aninhado(PROFUNDIDADE_MAXIMA)).is_empty());
    let a_mais = aninhado(PROFUNDIDADE_MAXIMA + 1);
    let estrutura = analisar(&a_mais).unwrap();
    let [aviso] = estrutura.avisos() else { panic!("{:?}", estrutura.avisos()) };
    assert_eq!(aviso.tipo, TipoDeAviso::MuitoProfundo);
    assert_eq!(aviso.trecho.intervalo().start, PROFUNDIDADE_MAXIMA);

    let pilha_pequena = thread::Builder::new().stack_size(64 * 1024);
    let analise = pilha_pequena.spawn(move || {
        let estrutura = analisar(&aninhado(1_000_000)).unwrap();
        estrutura.avisos().len()
    });
    assert_eq!(analise.unwrap().join().unwrap(), 1);
}

#[test]
fn cancelamento_interrompe_a_analise() {
    let falha = analise::analisar("[1, 2, 3]", &AtomicBool::new(true)).unwrap_err();
    assert_eq!(falha, Falha::Cancelada);
}

/// Casos que o JSONTestSuite manda recusar e o openJSONeditor aceita de propósito.
const EXTENSOES: [&str; 6] = [
    // Vírgula final.
    "n_array_extra_comma.json",
    "n_array_number_and_comma.json",
    "n_object_trailing_comma.json",
    // Comentário.
    "n_object_trailing_comment.json",
    "n_object_trailing_comment_slash_open.json",
    "n_structure_object_with_comment.json",
];

/// Texto vazio também não é Erro, e não usa nenhuma extensão.
const VAZIOS: [&str; 2] = ["n_single_space.json", "n_structure_no_data.json"];

#[test]
fn json_test_suite() {
    let pasta = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/json_test_suite/test_parsing");
    let (mut aceitos, mut recusados) = (0, 0);
    for arquivo in fs::read_dir(pasta).unwrap() {
        let arquivo = arquivo.unwrap();
        let nome = arquivo.file_name().into_string().unwrap();
        let bytes = fs::read(arquivo.path()).unwrap();
        // A codificação é conferida na leitura do arquivo, antes da análise.
        let Ok(texto) = str::from_utf8(&bytes) else {
            assert!(!nome.starts_with("y_"), "{nome}");
            continue;
        };
        let resultado = analisar(texto);
        let nao_estrito = resultado.as_ref().is_ok_and(|estrutura| {
            estrutura.avisos().iter().any(|aviso| aviso.tipo == TipoDeAviso::NaoEstrito)
        });

        if nome.starts_with("y_") || VAZIOS.contains(&nome.as_str()) {
            assert!(resultado.is_ok() && !nao_estrito, "{nome}: {resultado:?}");
            aceitos += 1;
        } else if EXTENSOES.contains(&nome.as_str()) {
            assert!(nao_estrito, "{nome}: {resultado:?}");
        } else if nome.starts_with("n_") {
            assert!(resultado.is_err(), "{nome}: {resultado:?}");
            recusados += 1;
        }
    }
    // Garante que os arquivos foram encontrados.
    assert!(aceitos > 90 && recusados > 150, "{aceitos} aceitos, {recusados} recusados");
}

proptest! {
    // Falhas viram exemplos nos testes acima, não arquivos de regressão.
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(512) })]

    #[test]
    fn posicoes_reconstroem_o_texto_original(
        valor in valor(),
        separadores in prop::collection::vec(separador(), 1..40),
        virgulas_finais in prop::collection::vec(any::<bool>(), 1..10),
    ) {
        let (texto, comentarios) = escrever(&valor, &separadores, &virgulas_finais);
        let estrutura = analisar(&texto).unwrap();
        prop_assert_eq!(reconstruir(&texto, &estrutura, estrutura.raiz().unwrap()), valor);
        let lidos: Vec<_> =
            estrutura.comentarios().iter().map(|trecho| &texto[trecho.intervalo()]).collect();
        prop_assert_eq!(lidos, comentarios);
    }

    /// Sem as extensões, a análise aceita exatamente o que o `serde_json` aceita.
    #[test]
    fn json_estrito_coincide_com_o_serde_json(
        partes in prop::collection::vec(
            prop::sample::select(vec![
                "{", "}", "[", "]", ",", ":", "\"a\"", "\"", "\\", "\\u00e9", "1", "-", "0", ".",
                "e", "+", "true", "null", " ", "\n", "\t", "é", "/", "*",
            ]),
            0..9,
        ),
    ) {
        let texto = partes.concat();
        let estrito = analisar(&texto).is_ok_and(|estrutura| {
            estrutura.raiz().is_some()
                && estrutura.avisos().iter().all(|aviso| aviso.tipo != TipoDeAviso::NaoEstrito)
        });
        let aceito = serde_json::from_str::<serde::de::IgnoredAny>(&texto).is_ok();
        prop_assert_eq!(estrito, aceito, "{}", texto);
    }
}

#[test]
fn json_lines_e_reconhecido_pelo_conteudo() {
    for (texto, esperado) in [
        ("{\"a\": 1}\n{\"a\": 2}\n", true),
        ("[1, 2]\r\n[3, 4]", true),
        ("\n{\"a\": 1}\n\n  {\"b\": 2}\n", true),
        // Uma linha com Erro mais adiante.
        ("{}\n{}\n{\"a\":\n", true),
        // Um só JSON, em uma ou em várias linhas.
        ("", false),
        ("{\"a\": 1}\n", false),
        ("[\n{\"a\": 1},\n{\"a\": 2}\n]", false),
        ("[\n[1]\n]", false),
        // JSON comum com Erro depois do fim ou entre itens.
        ("{\"a\": 1}\n}", false),
        ("{\"a\": 1}\nresto", false),
        ("{\"a\": 1}\n{", false),
        ("{\n\"a\": 1\n}\n{\n\"a\": 2\n}", false),
        ("{\"a\": 1},\n{\"a\": 2}", false),
        ("{\"a\": 1}\n// fim", false),
        ("1\n2", false),
    ] {
        assert_eq!(e_json_lines(texto), esperado, "{texto:?}");
    }
}

/// Texto com o conserto do Erro, se houver um.
fn corrigido(texto: &str) -> Option<String> {
    let Err(Falha::Erro(erro)) = analisar(texto) else { panic!("{texto:?} não tem Erro") };
    let correcao = erro.correcao?;
    let mut novo = texto.to_owned();
    novo.replace_range(correcao.trecho.intervalo(), correcao.novo);
    Some(novo)
}

#[test]
fn erros_com_um_so_conserto_sao_corrigidos() {
    for (texto, esperado) in [
        // A vírgula fica junto ao valor, antes dos espaços e do comentário.
        ("[1 2]", "[1, 2]"),
        ("[\"a\"\"b\"]", "[\"a\",\"b\"]"),
        ("{\r\n  \"a\": {} // um\r\n  \"b\": 2\r\n}", "{\r\n  \"a\": {}, // um\r\n  \"b\": 2\r\n}"),
        ("[[1]\n/* dois */ [2]]", "[[1],\n/* dois */ [2]]"),
        ("[1 None]", "[1, None]"),
        ("{\"a\": 1 \"b\" 2}", "{\"a\": 1, \"b\" 2}"),
        ("{\"a\" 1}", "{\"a\": 1}"),
        ("{\"a\" /* um */ [1]}", "{\"a\": /* um */ [1]}"),
        ("{\"a\" \"b\"}", "{\"a\": \"b\"}"),
        ("[1,,2]", "[1,2]"),
        ("[1, , 2]", "[1, 2]"),
        ("{\"a\": 1,\r\n  ,\r\n  \"b\": 2}", "{\"a\": 1,\r\n  \"b\": 2}"),
        ("[1, /* um */, 2]", "[1, /* um */ 2]"),
        // Um Erro de cada vez.
        ("[1,,,2]", "[1,,2]"),
        ("[True, False]", "[true, False]"),
        ("{\"a\": None}", "{\"a\": null}"),
        ("False", "false"),
    ] {
        assert_eq!(corrigido(texto).as_deref(), Some(esperado), "{texto:?}");
    }
}

#[test]
fn erros_ambiguos_nao_tem_conserto() {
    for texto in [
        "[\"abc",
        "[1",
        "{\"a\": 1",
        "[1}",
        "{\"a\": 1]",
        "[1 /",
        "[,1]",
        "{,}",
        "[nulo]",
        "[TRUE]",
        "{\"a\"}",
        "{\"a\", \"b\": 1}",
        "{\"a\" \"b\": 1}",
        "{True: 1}",
        "{} {}",
        "{\"a\": 1 2}",
        // Aspas sem escape dentro de um texto.
        "{\"a\": \"diz \"oi\" a todos\"}",
        "[\"diz \"oi\"\"]",
        "{\"a\": \"b\"\", \"c\": 1}",
    ] {
        assert_eq!(corrigido(texto), None, "{texto:?}");
    }
}
