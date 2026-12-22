//! Análise do Texto, por exemplos, pelo JSONTestSuite e por propriedades.

use openjsoneditor_core::analise::{
    self, Estrutura, Falha, PROFUNDIDADE_MAXIMA, Tipo, TipoDeAviso, TipoDeErro,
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

/// Documento gerado, com cada parte como deve aparecer no Texto.
#[derive(Clone, Debug, PartialEq)]
enum Valor {
    Simples(Tipo, String),
    Array(Vec<Valor>),
    Objeto(Vec<(String, Valor)>),
}

fn texto_json() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(r#""""#.to_owned()),
        Just(r#""\ud800 \"/*\\""#.to_owned()),
        "[a-c]{1,2}".prop_map(|texto| format!("\"{texto}\"")),
        any::<String>().prop_map(|texto| serde_json::to_string(&texto).unwrap()),
    ]
}

fn valor() -> impl Strategy<Value = Valor> {
    let simples = prop_oneof![
        texto_json().prop_map(|texto| Valor::Simples(Tipo::Texto, texto)),
        "-?(0|[1-9][0-9]{0,20})(\\.[0-9]{1,5})?([eE][+-]?[0-9]{1,3})?"
            .prop_map(|numero| Valor::Simples(Tipo::Numero, numero)),
        any::<bool>().prop_map(|valor| Valor::Simples(Tipo::Booleano, valor.to_string())),
        Just(Valor::Simples(Tipo::Nulo, "null".to_owned())),
    ];
    simples.prop_recursive(5, 60, 6, |interno| {
        prop_oneof![
            prop::collection::vec(interno.clone(), 0..6).prop_map(Valor::Array),
            prop::collection::vec((texto_json(), interno), 0..6).prop_map(Valor::Objeto),
        ]
    })
}

/// O que separa duas partes do Texto: espaços e, às vezes, um comentário.
fn separador() -> impl Strategy<Value = (String, Option<String>)> {
    let comentario = prop_oneof![
        8 => Just(None),
        1 => "//[a-z\"{},é ]{0,8}".prop_map(Some),
        1 => "/\\*[a-z\"{},é\n]{0,8}\\*/".prop_map(Some),
    ];
    ("[ \t\r\n]{0,3}", comentario)
}

/// Escreve o Documento gerado, com os separadores e as vírgulas finais sorteados.
struct Escritor<'a> {
    texto: String,
    comentarios: Vec<String>,
    separadores: std::iter::Cycle<std::slice::Iter<'a, (String, Option<String>)>>,
    virgulas_finais: std::iter::Cycle<std::slice::Iter<'a, bool>>,
}

impl Escritor<'_> {
    fn separar(&mut self) {
        let (espacos, comentario) = self.separadores.next().unwrap();
        self.texto += espacos;
        if let Some(comentario) = comentario {
            self.texto += comentario;
            self.comentarios.push(comentario.clone());
            if comentario.starts_with("//") {
                self.texto += "\n";
            }
        }
    }

    fn parte(&mut self, parte: &str) {
        self.texto += parte;
        self.separar();
    }

    fn valor(&mut self, valor: &Valor) {
        match valor {
            Valor::Simples(_, literal) => self.parte(literal),
            Valor::Array(itens) => {
                self.parte("[");
                for (i, item) in itens.iter().enumerate() {
                    self.valor(item);
                    self.virgula(i + 1 == itens.len());
                }
                self.parte("]");
            }
            Valor::Objeto(campos) => {
                self.parte("{");
                for (i, (chave, valor)) in campos.iter().enumerate() {
                    self.parte(chave);
                    self.parte(":");
                    self.valor(valor);
                    self.virgula(i + 1 == campos.len());
                }
                self.parte("}");
            }
        }
    }

    fn virgula(&mut self, ultimo: bool) {
        if !ultimo || *self.virgulas_finais.next().unwrap() {
            self.parte(",");
        }
    }
}

/// Refaz o Documento só a partir das posições.
fn reconstruir(texto: &str, estrutura: &Estrutura, indice: usize) -> Valor {
    let item = estrutura.item(indice);
    let escrito = &texto[item.valor.intervalo()];
    let filhos = estrutura.filhos(indice);
    match item.tipo {
        Tipo::Array => {
            assert!(escrito.starts_with('[') && escrito.ends_with(']'), "{escrito}");
            Valor::Array(filhos.map(|filho| reconstruir(texto, estrutura, filho)).collect())
        }
        Tipo::Objeto => {
            assert!(escrito.starts_with('{') && escrito.ends_with('}'), "{escrito}");
            let campo = |filho| {
                let chave = estrutura.item(filho).chave.unwrap();
                (texto[chave.intervalo()].to_owned(), reconstruir(texto, estrutura, filho))
            };
            Valor::Objeto(filhos.map(campo).collect())
        }
        tipo => Valor::Simples(tipo, escrito.to_owned()),
    }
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
        let mut escritor = Escritor {
            texto: String::new(),
            comentarios: Vec::new(),
            separadores: separadores.iter().cycle(),
            virgulas_finais: virgulas_finais.iter().cycle(),
        };
        escritor.separar();
        escritor.valor(&valor);
        let Escritor { texto, comentarios, .. } = escritor;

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
