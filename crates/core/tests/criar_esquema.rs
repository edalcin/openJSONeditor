//! Gerar um schema de um Documento e resolver os `$ref` de um schema.

#[allow(dead_code)]
mod comum;

use openjsoneditor_core::{
    arquivo::{FalhaAoAbrir, Motivo},
    conteudo::Conteudo,
    esquema::{
        CRIADO_MAXIMO, Esquema, FalhaAoCriar, MotivoDoProblema, Origem, Resolvido, gerar, resolver,
    },
};
use proptest::prelude::*;
use serde_json::{Value, json};
use std::{path::Path, sync::atomic::AtomicBool};

static SEM_CANCELAR: AtomicBool = AtomicBool::new(false);

fn conteudo(texto: &str) -> Conteudo {
    Conteudo::analisar(texto.to_owned(), &SEM_CANCELAR).unwrap()
}

fn gerado(texto: &str) -> Value {
    serde_json::from_str(&gerar(&conteudo(texto), &SEM_CANCELAR).unwrap()).unwrap()
}

fn ler(arquivos: &[(&str, &str)], origem: &Origem) -> Result<String, FalhaAoAbrir> {
    let achado = arquivos.iter().find(
        |(caminho, _)| matches!(origem, Origem::Arquivo(arquivo) if arquivo == Path::new(caminho)),
    );
    let texto = achado.map(|(_, texto)| (*texto).to_owned());
    texto.ok_or(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado))
}

/// Resolve o primeiro dos arquivos.
fn resolvido(arquivos: &[(&str, &str)]) -> Result<Resolvido, FalhaAoCriar> {
    let origem = Origem::Arquivo(arquivos[0].0.into());
    resolver(&origem, &|origem| ler(arquivos, origem), &SEM_CANCELAR)
}

fn so_um(texto: &str) -> Value {
    serde_json::from_str(&resolvido(&[(r"C:\s.json", texto)]).unwrap().texto).unwrap()
}

/// Se o Documento cumpre o primeiro dos arquivos.
fn cumpre(arquivos: &[(&str, &str)], documento: &str) -> bool {
    let origem = Origem::Arquivo(arquivos[0].0.into());
    let carregado = Esquema::carregar(&origem, &|origem| ler(arquivos, origem));
    let esquema = carregado.esquema.unwrap_or_else(|problema| panic!("{problema:?}"));
    esquema.validar(&conteudo(documento), &SEM_CANCELAR).unwrap().lista().is_empty()
}

#[test]
fn itens_de_um_array_viram_um_so_schema() {
    let schema = gerado(
        r#"{"itens": [{"a": 1, "b": "x"}, {"a": 1.5, "c": null}, 7, {"a": 2, "b": true}], "v": [], "o": {}}"#,
    );
    let esperado = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "properties": {
            "itens": { "type": "array", "items": {
                "type": ["object", "integer"],
                "properties": {
                    "a": { "type": "number" },
                    "b": { "type": ["string", "boolean"] },
                    "c": { "type": "null" }
                },
                "required": ["a"]
            } },
            "v": { "type": "array" },
            "o": { "type": "object" }
        },
        "required": ["itens", "v", "o"]
    });
    assert_eq!(schema, esperado);
}

#[test]
fn schema_gerado_segue_a_ordem_das_chaves() {
    let texto = gerar(&conteudo(r#"{"z": 1, "a": 2}"#), &SEM_CANCELAR).unwrap();
    assert!(texto.find("\"z\"").unwrap() < texto.find("\"a\"").unwrap(), "{texto}");
    assert!(texto.contains(r#""required": ["z", "a"]"#), "{texto}");
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(256) })]

    #[test]
    fn documento_cumpre_o_schema_gerado(valor in comum::valor()) {
        let texto = comum::escrever(&valor, &[(String::new(), None)], &[false]).0;
        let schema = gerar(&conteudo(&texto), &SEM_CANCELAR).unwrap();
        prop_assert!(cumpre(&[(r"C:\s.json", &schema)], &texto), "{texto}\n{schema}");
    }
}

#[test]
fn embute_o_que_cada_referencia_aponta() {
    let arquivos = [
        (
            r"C:\s.json",
            r##"{"$id": "https://x.org/s.json", "properties": {
                "a": {"$ref": "#/$defs/n", "description": "daqui"},
                "b": {"$ref": "sub/p.json#ancora"},
                "c": {"$ref": "sub/p.json", "maxLength": 3},
                "$ref": {"const": {"$ref": "#/nada"}}
            }, "$defs": {"n": {"minimum": 1.10, "description": "de lá"}}}"##,
        ),
        (
            r"C:\sub\p.json",
            r##"{"type": "string", "$defs": {"x": {"$anchor": "ancora", "$ref": "../q.json"}}}"##,
        ),
        (r"C:\q.json", "true"),
    ];
    let Resolvido { texto, remotas } = resolvido(&arquivos).unwrap();
    assert_eq!(remotas, 0);
    // O número continua como foi escrito.
    assert!(texto.contains("1.10"), "{texto}");
    let esperado = json!({
        "$id": "https://x.org/s.json",
        "properties": {
            "a": { "minimum": 1.1, "description": "daqui" },
            "b": true,
            "c": { "maxLength": 3, "allOf": [{ "type": "string" }] },
            "$ref": { "const": { "$ref": "#/nada" } }
        },
        "$defs": { "n": { "minimum": 1.1, "description": "de lá" } }
    });
    assert_eq!(serde_json::from_str::<Value>(&texto).unwrap(), esperado);
}

#[test]
fn recursao_continua_como_referencia() {
    let no = r##"{"properties": {"filho": {"$ref": "#"}, "outro": {"$ref": "#/$defs/n"}},
        "$defs": {"n": {"items": {"$ref": "#/$defs/n"}}}}"##;
    assert_eq!(so_um(no), serde_json::from_str::<Value>(no).unwrap());

    // De outro arquivo, ela ganha um lugar no Documento, sem tomar o nome de quem já está lá.
    let arquivos = [
        (r"C:\s.json", r##"{"items": {"$ref": "no.json"}, "$defs": {"no": {"type": "null"}}}"##),
        (r"C:\no.json", r##"{"required": ["v"], "properties": {"f": {"$ref": "#"}}}"##),
    ];
    let Resolvido { texto, .. } = resolvido(&arquivos).unwrap();
    let esperado = json!({
        "items": { "$ref": "#/$defs/no2" },
        "$defs": {
            "no": { "type": "null" },
            "no2": { "required": ["v"], "properties": { "f": { "$ref": "#/$defs/no2" } } }
        }
    });
    assert_eq!(serde_json::from_str::<Value>(&texto).unwrap(), esperado);
}

#[test]
fn referencia_remota_fica_e_nao_e_procurada() {
    let schema = r##"{"$id": "https://x.org/a/s.json", "items": {"$ref": "../b.json#/x"},
        "not": {"$ref": "https://y.org/c.json"}, "if": {"$ref": "#/$defs/t"}, "$defs": {"t": {}}}"##;
    let fonte = |origem: &Origem| match origem {
        Origem::Arquivo(caminho) if caminho == Path::new(r"C:\s.json") => Ok(schema.to_owned()),
        outra => panic!("procurou {outra:?}"),
    };
    let origem = Origem::Arquivo(r"C:\s.json".into());
    let Resolvido { texto, remotas } = resolver(&origem, &fonte, &SEM_CANCELAR).unwrap();
    let resolvido: Value = serde_json::from_str(&texto).unwrap();
    assert_eq!(remotas, 2);
    assert_eq!(resolvido["items"], json!({ "$ref": "https://x.org/b.json#/x" }));
    assert_eq!(resolvido["not"], json!({ "$ref": "https://y.org/c.json" }));
    assert_eq!(resolvido["if"], json!({}));
}

#[test]
fn resolvido_aceita_e_recusa_o_mesmo() {
    let outro = (
        r"C:\o.json",
        r##"{"$id": "https://x.org/o.json", "definitions": {
            "par": {"type": "array", "items": {"$ref": "#/definitions/folha"}},
            "folha": {"anyOf": [{"type": "integer"}, {"$ref": "#/definitions/par"}]}}}"##,
    );
    let casos = [
        // No draft 7, o `$ref` anula `type`, mas as definições ao lado continuam servindo.
        r##"{"$schema": "http://json-schema.org/draft-07/schema#", "$ref": "#/definitions/a", "type": "null",
            "definitions": {"a": {"type": ["array", "integer"], "items": {"$ref": "#/definitions/a"}}}}"##,
        r##"{"$schema": "http://json-schema.org/draft-07/schema#", "$ref": "o.json#/definitions/par"}"##,
        // Uma regra que sai do texto, e para a qual uma recursão aponta.
        r##"{"$schema": "http://json-schema.org/draft-07/schema#", "$ref": "#/definitions/t",
            "not": {"type": ["array", "integer"], "items": {"$ref": "#/not"}},
            "definitions": {"t": {"items": {"$ref": "#/not"}}}}"##,
        r##"{"$ref": "o.json#/definitions/par", "maxItems": 1, "allOf": [{"$ref": "#/$defs/c"}],
            "$defs": {"c": {"minItems": 1}}}"##,
        r##"{"$dynamicAnchor": "n", "type": ["array", "integer"], "items": {"$dynamicRef": "#n"}}"##,
        r##"{"$schema": "https://json-schema.org/draft/2019-09/schema", "$recursiveAnchor": true,
            "type": ["array", "integer"], "items": {"$recursiveRef": "#"}}"##,
    ];
    let documentos = ["1", "null", "[]", "[1]", "[1, 2]", "[[1]]", "[[null]]", "[\"x\"]", "{}"];
    for caso in casos {
        let arquivos = [(r"C:\s.json", caso), outro];
        let texto = resolvido(&arquivos).unwrap().texto;
        // Sozinho: nada mais pode ser preciso.
        let sozinho = [(r"D:\r.json", texto.as_str())];
        for documento in documentos {
            let antes = cumpre(&arquivos, documento);
            assert_eq!(cumpre(&sozinho, documento), antes, "{documento} em {caso}\n{texto}");
        }
    }
}

#[test]
fn diz_por_que_nao_resolveu() {
    let falha = |texto: &str| resolvido(&[(r"C:\s.json", texto)]).unwrap_err();
    assert_eq!(falha(r#"{"type": "null"}"#), FalhaAoCriar::SemReferencia);
    let motivo = |texto: &str| match falha(texto) {
        FalhaAoCriar::Problema(problema) => problema.motivo,
        outra => panic!("{outra:?}"),
    };
    let sem_alvo = |escrita: &str| MotivoDoProblema::ReferenciaSemAlvo(escrita.into());
    assert_eq!(motivo(r##"{"$ref": "#/a/b"}"##), sem_alvo("#/a/b"));
    assert_eq!(motivo(r##"{"$ref": "#ancora"}"##), sem_alvo("#ancora"));
    let ausente = FalhaAoAbrir::Acesso(Motivo::NaoEncontrado);
    assert_eq!(
        motivo(r#"{"$ref": "x.json"}"#),
        MotivoDoProblema::ReferenciaInacessivel("x.json".into(), ausente)
    );
}

#[test]
fn para_quando_o_resultado_cresce_demais() {
    // Cada definição usa a seguinte duas vezes: 2^40 cópias.
    let mut definicoes = serde_json::Map::new();
    for numero in 0..40 {
        let proxima = json!({ "$ref": format!("#/$defs/d{}", numero + 1) });
        let duas = json!({ "properties": { "a": proxima, "b": proxima } });
        definicoes.insert(format!("d{numero}"), duas);
    }
    definicoes.insert("d40".into(), json!({}));
    let schema = json!({ "$ref": "#/$defs/d0", "$defs": definicoes }).to_string();
    assert_eq!(resolvido(&[(r"C:\s.json", &schema)]), Err(FalhaAoCriar::Grande));

    let chave = "x".repeat(CRIADO_MAXIMO / 2);
    let documento = format!(r#"{{"{chave}": 1}}"#);
    assert_eq!(gerar(&conteudo(&documento), &SEM_CANCELAR), Err(FalhaAoCriar::Grande));

    let cancelada = AtomicBool::new(true);
    assert_eq!(gerar(&conteudo("[1]"), &cancelada), Err(FalhaAoCriar::Cancelada));
}
