//! Validação com JSON Schema, sem disco nem rede: os arquivos vêm de um mapa.

use openjsoneditor_core::{
    analise::TipoDeErro,
    arquivo::{FalhaAoAbrir, Motivo},
    conteudo::{Conteudo, Mudanca},
    esquema::{
        Carregado, Esquema, EsquemaDeclarado, FalhaAoValidar, MotivoDoProblema, Origem,
        PROFUNDIDADE, Problema, Regra, TipoDeAvisoDoEsquema, TipoPedido, VIOLACOES, Violacoes,
    },
};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
};

const PRINCIPAL: &str = r"C:\esquemas\principal.json";

fn conteudo(texto: &str) -> Conteudo {
    Conteudo::analisar(texto.to_owned(), &AtomicBool::new(false)).unwrap()
}

/// Carrega o primeiro dos arquivos, que pode referenciar os outros.
fn carregar(arquivos: &[(&str, &str)]) -> Carregado {
    let fonte = |origem: &Origem| {
        let achado = arquivos.iter().find(|(caminho, _)| {
            matches!(origem, Origem::Arquivo(arquivo) if arquivo == Path::new(caminho))
        });
        achado
            .map(|(_, texto)| (*texto).to_owned())
            .ok_or(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado))
    };
    Esquema::carregar(&Origem::Arquivo(arquivos[0].0.into()), &fonte)
}

fn esquema(arquivos: &[(&str, &str)]) -> Esquema {
    carregar(arquivos).esquema.unwrap_or_else(|problema| panic!("{problema:?}"))
}

fn problema(arquivos: &[(&str, &str)]) -> Problema {
    carregar(arquivos).esquema.err().expect("o schema não deveria servir")
}

fn validar(esquema: &Esquema, documento: &Conteudo) -> Violacoes {
    esquema.validar(documento, &AtomicBool::new(false)).unwrap()
}

/// O caminho, o trecho sublinhado e a regra de cada Violação.
fn violacoes(esquema: &Esquema, texto: &str) -> Vec<(String, String, Regra)> {
    let documento = conteudo(texto);
    let descrever = |violacao: &openjsoneditor_core::esquema::Violacao| {
        (
            documento.caminho_legivel(violacao.item),
            texto[violacao.trecho(&documento)].to_owned(),
            violacao.regra.clone(),
        )
    };
    validar(esquema, &documento).lista().iter().map(descrever).collect()
}

fn violacao(caminho: &str, trecho: &str, regra: Regra) -> (String, String, Regra) {
    (caminho.into(), trecho.into(), regra)
}

fn do_problema<'a>(texto: &'a str, problema: &Problema) -> &'a str {
    &texto[problema.trecho.expect("o problema tem lugar").intervalo()]
}

#[test]
fn cada_draft_segue_as_suas_regras() {
    // `exclusiveMinimum` é booleano no draft 4 e número depois dele.
    let draft4 = r#"{"$schema": "http://json-schema.org/draft-04/schema#",
        "properties": {"n": {"minimum": 3, "exclusiveMinimum": true}}}"#;
    let esquema_do_4 = esquema(&[(PRINCIPAL, draft4)]);
    assert_eq!(
        violacoes(&esquema_do_4, r#"{"n": 3}"#),
        [violacao("$.n", "3", Regra::MaiorQue("3".into()))]
    );
    for versao in
        ["http://json-schema.org/draft-06/schema#", "http://json-schema.org/draft-07/schema"]
    {
        let texto = format!(
            r#"{{"$schema": "{versao}", "properties": {{"n": {{"exclusiveMinimum": 3}}}},
                "dependencies": {{"n": ["m"]}}}}"#
        );
        let achadas = violacoes(&esquema(&[(PRINCIPAL, &texto)]), r#"{"n": 3}"#);
        assert_eq!(
            achadas,
            [
                violacao("$", "{", Regra::Obrigatorio("m".into())),
                violacao("$.n", "3", Regra::MaiorQue("3".into())),
            ],
            "{versao}"
        );
    }
    // `if` só existe a partir do draft 7.
    let condicional = |versao: &str| {
        format!(
            r#"{{"$schema": "{versao}", "if": {{"type": "integer"}}, "then": {{"minimum": 5}}}}"#
        )
    };
    let no_6 = condicional("http://json-schema.org/draft-06/schema#");
    assert_eq!(violacoes(&esquema(&[(PRINCIPAL, &no_6)]), "3"), []);
    let no_7 = condicional("http://json-schema.org/draft-07/schema#");
    assert_eq!(violacoes(&esquema(&[(PRINCIPAL, &no_7)]), "3").len(), 1);

    // Itens por posição: `items` com um array em 2019-09, `prefixItems` em 2020-12.
    let no_2019 = r#"{"$schema": "https://json-schema.org/draft/2019-09/schema",
        "items": [{"type": "string"}], "unevaluatedItems": false}"#;
    let no_2020 = r#"{"$schema": "https://json-schema.org/draft/2020-12/schema",
        "prefixItems": [{"type": "string"}]}"#;
    let sem_versao = r#"{"prefixItems": [{"type": "string"}]}"#;
    let tipo = || violacao("$[0]", "1", Regra::Tipo(vec![TipoPedido::Texto]));
    assert!(violacoes(&esquema(&[(PRINCIPAL, no_2019)]), "[1]").contains(&tipo()));
    assert_eq!(violacoes(&esquema(&[(PRINCIPAL, no_2020)]), "[1]"), [tipo()]);
    assert_eq!(violacoes(&esquema(&[(PRINCIPAL, sem_versao)]), "[1]"), [tipo()]);
}

#[test]
fn marca_o_que_deve_mudar_no_documento() {
    let esquema = esquema(&[(
        PRINCIPAL,
        r#"{"properties": {
                "nome": {"type": "string", "maxLength": 3},
                "itens": {"items": {"required": ["id"], "additionalProperties": false,
                    "properties": {"id": {"type": ["integer", "null"]}}}},
                "cor": {"enum": ["azul", 1]}
            },
            "propertyNames": {"maxLength": 5}}"#,
    )]);
    let documento = r#"{
        // comentários e vírgulas finais são aceitos
        "nome": "Ana Maria",
        "itens": [{"id": 1}, {"outro": {}}, {"id": "x"},],
        "cor": "verde",
        "comprida": 1,
    }"#;
    assert_eq!(
        violacoes(&esquema, documento),
        [
            violacao("$.nome", r#""Ana Maria""#, Regra::MaximoDeCaracteres(3)),
            violacao("$.itens[1]", "{", Regra::Obrigatorio("id".into())),
            violacao("$.itens[1].outro", r#""outro""#, Regra::ChaveNaoAceita),
            violacao(
                "$.itens[2].id",
                r#""x""#,
                Regra::Tipo(vec![TipoPedido::Nulo, TipoPedido::Inteiro])
            ),
            violacao(
                "$.cor",
                r#""verde""#,
                Regra::Opcoes { opcoes: vec![r#""azul""#.into(), "1".into()], mais: false }
            ),
            violacao(
                "$.comprida",
                r#""comprida""#,
                Regra::NomeDaChave {
                    chave: "comprida".into(),
                    regra: Box::new(Regra::MaximoDeCaracteres(5))
                }
            ),
        ]
    );
}

#[test]
fn acha_o_item_por_chaves_com_escapes_e_repetidas() {
    let esquema = esquema(&[(PRINCIPAL, r#"{"additionalProperties": {"type": "number"}}"#)]);
    let numero = || Regra::Tipo(vec![TipoPedido::Numero]);
    let documento = r#"{"a/b~c": "1", "\u00e9 0": "2", "r": "3", "r": "4"}"#;
    let trechos: Vec<_> = violacoes(&esquema, documento)
        .into_iter()
        .map(|(_, trecho, regra)| (trecho, regra))
        .collect();
    // Em uma chave repetida vale a última.
    assert_eq!(trechos, [r#""1""#, r#""2""#, r#""4""#].map(|trecho| (trecho.into(), numero())));
}

#[test]
fn numeros_grandes_continuam_sendo_numeros() {
    for versao in
        ["http://json-schema.org/draft-04/schema#", "http://json-schema.org/draft-07/schema#"]
    {
        let texto = format!(r#"{{"$schema": "{versao}", "items": {{"type": "integer"}}}}"#);
        let documento = "[123456789012345678901234567890, 18446744073709551615]";
        assert_eq!(violacoes(&esquema(&[(PRINCIPAL, &texto)]), documento), [], "{versao}");
    }
    let esquema = esquema(&[(PRINCIPAL, r#"{"items": {"type": "number"}}"#)]);
    assert_eq!(violacoes(&esquema, "[1e999, -1e999]"), []);
}

#[test]
fn referencia_local_vem_da_fonte_em_qualquer_pasta() {
    let carregado = carregar(&[
        (
            PRINCIPAL,
            r##"{"properties": {
                "a": {"$ref": "../comum/tipos.json#/$defs/curto"},
                "b": {"$ref": "partes/endereço novo.json"},
                "c": {"$ref": "#/$defs/número"}
            }, "$defs": {"número": {"type": "number"}}}"##,
        ),
        (r"C:\comum\tipos.json", r#"{"$defs": {"curto": {"maxLength": 1}}}"#),
        (r"C:\esquemas\partes\endereço novo.json", r#"{"$ref": "rua.json"}"#),
        (r"C:\esquemas\partes\rua.json", r#"{"type": "string"}"#),
    ]);
    let esquema = carregado.esquema.unwrap_or_else(|problema| panic!("{problema:?}"));
    assert_eq!(
        violacoes(&esquema, r#"{"a": "ab", "b": 1, "c": ""}"#),
        [
            violacao("$.a", r#""ab""#, Regra::MaximoDeCaracteres(1)),
            violacao("$.b", "1", Regra::Tipo(vec![TipoPedido::Texto])),
            violacao("$.c", r#""""#, Regra::Tipo(vec![TipoPedido::Numero])),
        ]
    );
    assert_eq!(carregado.lidos.len(), 4);
    assert_eq!(esquema.avisos(), []);
}

#[test]
fn caminho_de_rede_tambem_serve() {
    let esquema = esquema(&[
        (r"\\servidor\dados\a b.json", r#"{"$ref": "c.json"}"#),
        (r"\\servidor\dados\c.json", r#"{"type": "string"}"#),
    ]);
    assert_eq!(violacoes(&esquema, "1").len(), 1);
}

#[test]
fn id_remoto_nao_impede_a_referencia_ao_arquivo_vizinho() {
    let esquema = esquema(&[
        (
            PRINCIPAL,
            r##"{"$id": "https://exemplo.com/esquemas/principal.json",
                "properties": {"a": {"$ref": "partes/a.json"}, "b": {"$ref": "#/$defs/b"},
                    "c": {"$ref": "https://exemplo.com/embutido"}},
                "$defs": {"b": {"type": "null"},
                    "c": {"$id": "https://exemplo.com/embutido", "type": "boolean"}}}"##,
        ),
        (
            r"C:\esquemas\partes\a.json",
            r#"{"$id": "https://exemplo.com/esquemas/partes/a.json", "type": "string"}"#,
        ),
    ]);
    assert_eq!(violacoes(&esquema, r#"{"a": 1, "b": 1, "c": 1}"#).len(), 3);
    assert_eq!(esquema.avisos(), []);
}

#[test]
fn referencia_remota_aceita_tudo_e_vira_aviso() {
    for versao in
        ["http://json-schema.org/draft-07/schema#", "https://json-schema.org/draft/2020-12/schema"]
    {
        let texto = format!(
            r#"{{"$schema": "{versao}", "properties": {{
                "a": {{"$ref": "https://exemplo.com/x.json#/definitions/y", "type": "string"}},
                "b": {{"type": "string"}}
            }}, "default": {{"$ref": "https://exemplo.com/dado"}}}}"#
        );
        let pedidos = Mutex::new(Vec::new());
        let fonte = |origem: &Origem| {
            pedidos.lock().unwrap().push(origem.clone());
            Ok(texto.clone())
        };
        let origem = Origem::Arquivo(PRINCIPAL.into());
        let esquema = Esquema::carregar(&origem, &fonte).esquema.ok().unwrap();
        // Só o próprio schema foi lido.
        assert_eq!(*pedidos.lock().unwrap(), [origem]);
        let [aviso] = esquema.avisos() else { panic!("{:?}", esquema.avisos()) };
        assert_eq!(
            aviso.tipo,
            TipoDeAvisoDoEsquema::ReferenciaRemota("https://exemplo.com/x.json".into())
        );
        assert!(texto[aviso.trecho.unwrap().intervalo()].contains("definitions/y"));
        // Até o draft 7, o `$ref` anula o `type` ao lado dele.
        let ao_lado = usize::from(versao.contains("2020"));
        assert_eq!(violacoes(&esquema, r#"{"a": 1, "b": 1}"#).len(), 1 + ao_lado, "{versao}");
    }
}

#[test]
fn versao_desconhecida_vale_como_a_mais_nova_e_vira_aviso() {
    let texto = r#"{"$schema": "https://exemplo.com/meta", "prefixItems": [{"type": "string"}]}"#;
    let esquema = esquema(&[(PRINCIPAL, texto)]);
    assert!(matches!(
        &esquema.avisos()[0].tipo,
        TipoDeAvisoDoEsquema::VersaoDesconhecida(versao) if versao == "https://exemplo.com/meta"
    ));
    assert_eq!(violacoes(&esquema, "[1]").len(), 1);
}

#[test]
fn schema_de_aba_sem_arquivo_valida_mas_nao_acha_vizinhos() {
    let carregar = |texto: &str| {
        let fonte = |origem: &Origem| {
            assert_eq!(*origem, Origem::Aba(3));
            Ok(texto.to_owned())
        };
        Esquema::carregar(&Origem::Aba(3), &fonte).esquema
    };
    let sozinho = carregar(r##"{"$ref": "#/$defs/a", "$defs": {"a": {"type": "null"}}}"##);
    assert_eq!(violacoes(&sozinho.ok().unwrap(), "1").len(), 1);
    let problema = carregar(r#"{"$ref": "vizinho.json"}"#).err().unwrap();
    assert_eq!(problema.motivo, MotivoDoProblema::ReferenciaSemPasta("vizinho.json".into()));
}

#[test]
fn problema_diz_o_arquivo_e_o_lugar() {
    let com_erro = r#"{"type": }"#;
    let achado = problema(&[(PRINCIPAL, com_erro)]);
    assert!(
        matches!(achado.motivo, MotivoDoProblema::Erro(erro) if erro.tipo == TipoDeErro::FaltaValor)
    );

    let invalido = r#"{"properties": {"a": {"type": "texto"}}}"#;
    let achado = problema(&[(PRINCIPAL, invalido)]);
    assert!(matches!(achado.motivo, MotivoDoProblema::Invalido(_)));
    assert_eq!(do_problema(invalido, &achado), r#""texto""#);

    let nao_encontrado = FalhaAoAbrir::Acesso(Motivo::NaoEncontrado);
    let sem_vizinho = r#"{"items": {"$ref": "falta.json"}}"#;
    let achado = problema(&[(PRINCIPAL, sem_vizinho)]);
    let motivo = MotivoDoProblema::ReferenciaInacessivel("falta.json".into(), nao_encontrado);
    assert_eq!(achado.motivo, motivo);
    assert_eq!(do_problema(sem_vizinho, &achado), r#""falta.json""#);

    let sem_alvo = r##"{"items": {"$ref": "#/$defs/falta"}}"##;
    let achado = problema(&[(PRINCIPAL, sem_alvo)]);
    assert_eq!(achado.motivo, MotivoDoProblema::ReferenciaSemAlvo("#/$defs/falta".into()));
    assert_eq!(do_problema(sem_alvo, &achado), r##""#/$defs/falta""##);

    let vizinho = r"C:\esquemas\vizinho.json";
    let achado =
        problema(&[(PRINCIPAL, r#"{"$ref": "vizinho.json"}"#), (vizinho, r#"{"minimum": "1"}"#)]);
    assert_eq!(achado.origem, Origem::Arquivo(vizinho.into()));
    assert!(matches!(achado.motivo, MotivoDoProblema::Invalido(_)));

    assert_eq!(problema(&[(PRINCIPAL, " ")]).motivo, MotivoDoProblema::Vazio);
}

#[test]
fn problema_tambem_diz_o_que_foi_procurado() {
    let carregado = carregar(&[(PRINCIPAL, r#"{"$ref": "falta.json"}"#)]);
    let procurados = [PRINCIPAL, r"C:\esquemas\falta.json"].map(|c| Origem::Arquivo(c.into()));
    assert_eq!(carregado.lidos, procurados);
}

#[test]
fn profundidade_e_recursao_nao_estouram_a_pilha() {
    let recursivo = esquema(&[(
        PRINCIPAL,
        r##"{"anyOf": [{"type": "integer"}, {"type": "array", "items": {"$ref": "#"}}]}"##,
    )]);
    let aninhado = |niveis: usize| conteudo(&("[".repeat(niveis) + "1" + &"]".repeat(niveis)));
    assert_eq!(validar(&recursivo, &aninhado(PROFUNDIDADE)).lista(), []);
    let sem_cancelar = AtomicBool::new(false);
    let demais = recursivo.validar(&aninhado(100_000), &sem_cancelar);
    assert_eq!(demais, Err(FalhaAoValidar::Profundo));

    // Uma referência a si mesma não prende a validação.
    let circular = esquema(&[(PRINCIPAL, r##"{"$ref": "#"}"##)]);
    assert_eq!(violacoes(&circular, "1"), []);
}

#[test]
fn guarda_um_maximo_e_pode_ser_cancelada() {
    let esquema = esquema(&[(PRINCIPAL, r#"{"items": {"type": "string"}}"#)]);
    let documento = conteudo(&format!("[{}]", vec!["1"; VIOLACOES + 1].join(",")));
    let achadas = validar(&esquema, &documento);
    assert_eq!((achadas.lista().len(), achadas.mais()), (VIOLACOES, true));
    let cancelada = esquema.validar(&documento, &AtomicBool::new(true));
    assert_eq!(cancelada, Err(FalhaAoValidar::Cancelada));
}

#[test]
fn violacoes_seguem_as_edicoes() {
    let esquema = esquema(&[(PRINCIPAL, r#"{"items": {"type": "string"}}"#)]);
    let antigo = conteudo(r#"["a", 1, 2]"#);
    let achadas = validar(&esquema, &antigo);
    // Um item novo no começo, sem a validação ter rodado de novo.
    let novo = conteudo(r#"["b", "a", 1, 2]"#);
    let depois = achadas.acompanhar(&antigo, &novo, &[Mudanca::nova(1, 1, 6)]);
    let itens: Vec<_> = depois.lista().iter().map(|violacao| violacao.item).collect();
    assert_eq!(itens, [3, 4]);
    assert_eq!(depois.em(0..3), []);
    assert_eq!(depois.do_item(3).len(), 1);
}

#[test]
fn schema_declarado_no_documento() {
    let declarado = |escrito: &str, caminho: Option<&str>| {
        let documento = conteudo(&format!(r#"{{"$schema": {escrito}}}"#));
        EsquemaDeclarado::de(&documento, caminho.map(Path::new))
    };
    let arquivo = |caminho: &str| Some(EsquemaDeclarado::Arquivo(PathBuf::from(caminho)));
    let documento = Some(r"C:\dados\meu documento.json");
    assert_eq!(declarado(r#""./a.json""#, documento), arquivo(r"C:\dados\a.json"));
    assert_eq!(declarado(r#""../ç/a b.json""#, documento), arquivo(r"C:\ç\a b.json"));
    assert_eq!(declarado(r#""file:///D:/x/a%20b.json""#, None), arquivo(r"D:\x\a b.json"));
    assert_eq!(declarado(r#""D:\\x\\a.json""#, None), arquivo(r"D:\x\a.json"));
    let url = "https://exemplo.org/s.json";
    let remoto = Some(EsquemaDeclarado::Remoto(url.into()));
    assert_eq!(declarado(&format!("\"{url}\""), documento), remoto);
    assert_eq!(declarado(r#""./a.json""#, None), None);
    // Este é um schema, e não um Documento que tem um.
    for versao in
        ["https://json-schema.org/draft/2020-12/schema", "http://json-schema.org/draft-07/schema#"]
    {
        assert_eq!(declarado(&format!("\"{versao}\""), documento), None);
    }
    assert_eq!(declarado("1", documento), None);
}

/// Só tentar abrir um destes já faria o Windows se autenticar no servidor.
const DE_REDE: [&str; 7] = [
    r"\\alheio\x\a.json",
    "//alheio/x/a.json",
    "file://alheio/x/a.json",
    "file://///alheio/x/a.json",
    r"\\?\UNC\alheio\x\a.json",
    "file:////%3F%3F/UNC/alheio/x/a.json",
    r"\\servidor\outra\a.json",
];

#[test]
fn documento_nao_leva_a_um_servidor_alheio() {
    for escrito in DE_REDE {
        let documento = conteudo(&serde_json::json!({ "$schema": escrito }).to_string());
        for caminho in [None, Some(r"C:\d.json"), Some(r"\\servidor\dados\d.json")] {
            let declarado = EsquemaDeclarado::de(&documento, caminho.map(Path::new));
            let e_arquivo = matches!(declarado, Some(EsquemaDeclarado::Arquivo(_)));
            assert!(!e_arquivo, "{escrito} em {caminho:?}: {declarado:?}");
        }
    }
    let vizinho = conteudo(r#"{"$schema": "../s.json"}"#);
    assert_eq!(
        EsquemaDeclarado::de(&vizinho, Some(Path::new(r"\\Servidor\dados\x\d.json"))),
        Some(EsquemaDeclarado::Arquivo(r"\\servidor\dados\s.json".into()))
    );
}

#[test]
fn schema_nao_leva_a_um_servidor_alheio() {
    for escrito in DE_REDE {
        let schema = serde_json::json!({ "properties": { "a": { "$ref": escrito } } }).to_string();
        for caminho in [r"C:\s.json", r"\\servidor\dados\s.json"] {
            let carregado = carregar(&[(caminho, &schema)]);
            assert_eq!(carregado.lidos, [Origem::Arquivo(caminho.into())], "{escrito}");
            // Pelo `$id`, a referência relativa também cairia no servidor.
            let com_id = serde_json::json!({ "$id": escrito, "$ref": "outro.json" }).to_string();
            let carregado = carregar(&[(caminho, &com_id)]);
            let alheio = |origem: &Origem| matches!(origem, Origem::Arquivo(lido) if lido.to_string_lossy().contains("alheio"));
            assert!(!carregado.lidos.iter().any(alheio), "{escrito}: {:?}", carregado.lidos);
        }
    }
}
