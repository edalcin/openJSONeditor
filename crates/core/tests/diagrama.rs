//! Projeção, layout e estabilidade do Diagrama.

use openjsoneditor_core::{
    conteudo::{Conteudo, Mudanca},
    layout::{Contagem, Diagrama, Estilo, Retangulo, Rotulos, Traco},
    projecao::{Cores, Limite, Linha, Lotes, Projecao, TipoDeNo, contar_nos},
};
use proptest::prelude::*;
use std::sync::{Arc, atomic::AtomicBool};

static NUNCA: AtomicBool = AtomicBool::new(false);

fn conteudo(texto: &str) -> Arc<Conteudo> {
    Arc::new(Conteudo::analisar(texto.to_owned(), &NUNCA).expect("Texto sem Erro"))
}

fn rotulos() -> Rotulos {
    let contagem = |um: &str, varios: &str| Contagem { um: um.into(), varios: varios.into() };
    Rotulos {
        documento: "doc.json".into(),
        documento_vazio: "vazio".into(),
        chaves: contagem("{{n} key}", "{{n} keys}"),
        itens: contagem("[{n} item]", "[{n} items]"),
        mais_campos: contagem("mais {n} campo", "mais {n} campos"),
        mais_itens: contagem("mais {n} item", "mais {n} itens"),
    }
}

fn com_lotes(conteudo: &Arc<Conteudo>, lotes: &Lotes) -> Diagrama {
    let projecao = Projecao::nova(conteudo.clone(), lotes, &mut Cores::default(), &NUNCA).unwrap();
    Diagrama::novo(projecao, rotulos(), &NUNCA).unwrap()
}

fn diagrama(texto: &str) -> Diagrama {
    com_lotes(&conteudo(texto), &Lotes::default())
}

/// Cada Nó como `pai > nome: linha | linha`, na ordem em que foi criado.
fn nos(diagrama: &Diagrama) -> Vec<String> {
    let nos = diagrama.projecao().nos();
    let nome = |no| diagrama.cabecalho(no).unwrap_or_else(|| "+".into());
    (0..nos.len())
        .map(|no| {
            let linhas: Vec<String> = nos[no]
                .campos
                .clone()
                .map(|campo| {
                    let exibido = diagrama.exibido(no, campo);
                    let chave = exibido.chave.map_or_else(String::new, |chave| chave + "=");
                    chave + &exibido.valor.join("/")
                })
                .collect();
            let pai = nos[no].pai.map_or_else(String::new, |pai| nome(pai) + " > ");
            format!("{pai}{}: {}", nome(no), linhas.join(" | "))
        })
        .collect()
}

#[test]
fn projeta_objetos_arrays_e_vazios() {
    let casos: [(&str, &[&str]); 5] = [
        (r#"{"det": {"a": 1}}"#, &["doc.json: det={1 key}", "doc.json > det: a=1"]),
        (
            r#"{"orders": [{"id": 1}, {"id": 2, "x": null}]}"#,
            &[
                "doc.json: orders=[2 items]",
                "doc.json > orders[0]: id=1",
                "doc.json > orders[1]: id=2 | x=null",
            ],
        ),
        (
            r#"{"m": [1, "a", {"b": true}, [2]]}"#,
            &[
                "doc.json: m=[4 items]",
                "doc.json > m: 0=1 | 1=a | 2={1 key} | 3=[1 item]",
                "m > m[2]: b=true",
                "m > 3: 0=2",
            ],
        ),
        (r#"{"o": {}, "l": []}"#, &["doc.json: o={0 keys} | l=[0 items]"]),
        // Chaves repetidas aparecem todas.
        (r#"{"a": 1, "a": 2}"#, &["doc.json: a=1 | a=2"]),
    ];
    for (texto, esperado) in casos {
        assert_eq!(nos(&diagrama(texto)), esperado, "{texto}");
    }
}

#[test]
fn projeta_cada_caso_de_no_raiz() {
    let casos: [(&str, &[&str]); 9] = [
        ("{}", &["doc.json: {0 keys}"]),
        ("[]", &["doc.json: [0 items]"]),
        ("[{}]", &["doc.json: [1 item]", "doc.json > [0]: "]),
        ("[1, {\"a\": 2}]", &["doc.json: 0=1 | 1={1 key}", "doc.json > [1]: a=2"]),
        (
            "[[1, 2], [{\"a\": 3}]]",
            &[
                "doc.json: 0=[2 items] | 1=[1 item]",
                "doc.json > 0: 0=1 | 1=2",
                "doc.json > 1[0]: a=3",
            ],
        ),
        ("\"oi\"", &["doc.json: oi"]),
        ("-1.10e5", &["doc.json: -1.10e5"]),
        ("  // nada\n", &["doc.json: vazio"]),
        ("", &["doc.json: vazio"]),
    ];
    for (texto, esperado) in casos {
        assert_eq!(nos(&diagrama(texto)), esperado, "{texto}");
    }
}

#[test]
fn valores_aparecem_sem_aspas_e_sem_escapes() {
    let exibido = |valor: &str| {
        let diagrama = diagrama(&format!("[{valor}, 0]"));
        diagrama.exibido(0, 0)
    };
    assert_eq!(exibido(r#""a\u00e7\"\ud83d\ude00""#).valor, ["aç\"😀"]);
    assert_eq!(exibido(r#""\ud800\u0007\r\nb""#).valor, ["\u{fffd} ", "b"].map(|l| l.trim_end()));
    let vazio = exibido(r#""""#);
    assert_eq!((vazio.valor, vazio.estilo), (vec!["\"\"".to_owned()], Estilo::TextoVazio));
}

#[test]
fn so_o_valor_que_e_uma_cor_ganha_amostra() {
    let amostra = |valor: &str| {
        let diagrama = diagrama(&format!("[\"{valor}\", 0]"));
        diagrama.exibido(0, 0).amostra.map(|cor| cor.map(|canal| (canal * 255.).round() as u8))
    };
    for (valor, esperada) in [
        ("#f00", [255, 0, 0, 255]),
        ("#0f08", [0, 255, 0, 136]),
        ("#1e3a5f", [30, 58, 95, 255]),
        ("#1e3a5f80", [30, 58, 95, 128]),
        ("rgb(1, 2, 3)", [1, 2, 3, 255]),
        ("rgb(100% 0% 0% / 20%)", [255, 0, 0, 51]),
        ("rgba(1,2,3,0.2)", [1, 2, 3, 51]),
        ("hsl(120, 100%, 25%)", [0, 128, 0, 255]),
        ("hsl(-120deg 100% 50%)", [0, 0, 255, 255]),
        ("hsla(0, 0%, 100%, 0)", [255, 255, 255, 0]),
    ] {
        assert_eq!(amostra(valor), Some(esperada), "{valor}");
    }
    for valor in [
        "red",
        "#ff",
        "#fffff",
        "#ggg",
        " #fff",
        "#fff ",
        "rgb(1,2)",
        "rgb(1 2)",
        "rgb(a,b,c)",
        "rgb(1,2,3",
        "rgb(NaN,1,1)",
        "rgb(1,2,3,4,5)",
        "hsl(1,2,3)",
        "cor #fff",
        "()",
    ] {
        assert_eq!(amostra(valor), None, "{valor}");
    }
}

#[test]
fn texto_longo_quebra_entre_palavras_em_ate_tres_linhas() {
    let linhas = |valor: &str| diagrama(&format!("[\"{valor}\", 0]")).exibido(0, 0).valor;
    let frase = "uma frase bem comprida que não cabe em uma linha só do Nó";
    assert_eq!(linhas(frase), ["uma frase bem comprida que não cabe em", "uma linha só do Nó"]);
    assert_eq!(linhas(r"a\nb\nc"), ["a", "b", "c"]);
    assert_eq!(linhas(r"a\nb\nc\nd"), ["a", "b", "c…"]);
    let palavra = linhas(&"x".repeat(500));
    assert_eq!(palavra.len(), 3);
    assert!(palavra[2].ends_with("x…"));
}

#[test]
fn nome_cortado_mantem_o_indice() {
    let texto = format!(r#"{{"{}": [{{"a": 1}}]}}"#, "k".repeat(300));
    let diagrama = diagrama(&texto);
    let nome = diagrama.cabecalho(1).unwrap();
    assert!(nome.ends_with("k…[0]"), "{nome}");
    assert!(diagrama.exibido(0, 0).chave.unwrap().ends_with('…'));
}

#[test]
fn lotes_mostram_cem_de_cada_vez() {
    let numeros = vec!["7"; 250].join(",");
    let objetos = vec![r#"{"a": 1}"#; 250].join(",");
    let conteudo = conteudo(&format!(r#"{{"n": [{numeros}], "o": [{objetos}]}}"#));
    let mut lotes = Lotes::default();
    for (mostrados, faltam) in [(100, 150), (200, 50), (250, 0)] {
        let diagrama = com_lotes(&conteudo, &lotes);
        let projecao = diagrama.projecao();
        let mais: Vec<Linha> = projecao
            .campos()
            .iter()
            .map(|campo| campo.linha)
            .filter(|linha| matches!(linha, Linha::Mais { .. }))
            .collect();
        // Uma linha na lista de números e um Nó no array de objetos.
        let esperado = if faltam > 0 { vec![Linha::Mais { quantos: faltam }; 2] } else { vec![] };
        assert_eq!(mais, esperado);
        let nos = projecao.nos();
        assert_eq!(nos[1].campos.len(), mostrados + mais.len() / 2);
        let objetos = nos[2..].iter().filter(|no| no.tipo == TipoDeNo::Objeto);
        assert_eq!(objetos.count(), mostrados);
        for array in conteudo.estrutura().filhos(0) {
            lotes.abrir(array);
        }
    }
}

#[test]
fn cores_seguem_a_chave_de_origem_e_se_mantem() {
    let mut cores = Cores::default();
    let mut projetar = |texto: &str| {
        let projecao =
            Projecao::nova(conteudo(texto), &Lotes::default(), &mut cores, &NUNCA).unwrap();
        let diagrama = Diagrama::novo(projecao, rotulos(), &NUNCA).unwrap();
        let nos = diagrama.projecao().nos().iter().enumerate();
        nos.map(|(no, dados)| (diagrama.cabecalho(no).unwrap(), dados.cor)).collect::<Vec<_>>()
    };
    let cor = |nome: &str, cor| (nome.to_owned(), cor);
    // `c` está dentro de `a` e, no Texto, aparece antes de `b`.
    let antes = projetar(r#"{"a": {"c": {"x": 1}}, "b": [[1], {"c": {"x": 1}}]}"#);
    assert_eq!(
        antes,
        [
            cor("doc.json", None),
            cor("a", Some(0)),
            cor("b", Some(2)),
            cor("c", Some(1)),
            cor("0", Some(2)),
            cor("b[1]", Some(2)),
            cor("c", Some(1)),
        ]
    );
    let depois = projetar(r#"{"novo": {"x": 1}, "b": {"x": 1}}"#);
    assert_eq!(depois[1..], [cor("novo", Some(3)), cor("b", Some(2))]);
}

/// Aplica a troca e devolve o Texto novo.
fn trocar(texto: &str, antigo: &str, novo: &str) -> (String, Mudanca) {
    let inicio = texto.find(antigo).expect("trecho no Texto");
    let mudanca =
        Mudanca { inicio, fim_antigo: inicio + antigo.len(), fim_novo: inicio + novo.len() };
    (texto.replacen(antigo, novo, 1), mudanca)
}

#[test]
fn lotes_abertos_sobrevivem_a_edicoes_em_outros_pontos() {
    let lista = vec!["7"; 150].join(",");
    let antes = format!(r#"{{"x": {{"a": 1}}, "l": [{lista}], "z": 0}}"#);
    let antigo = conteudo(&antes);
    let array = antigo.estrutura().filhos(0).nth(1).unwrap();
    let mut lotes = Lotes::default();
    lotes.abrir(array);

    let inteiro =
        |depois: &str| Mudanca { inicio: 0, fim_antigo: antes.len(), fim_novo: depois.len() };
    let inserido = trocar(&antes, r#""x""#, r#""novo": [1, {"b": 2}], "x""#);
    let renomeado = trocar(&antes, r#""l""#, r#""lista""#);
    // Com o Texto inteiro trocado, a posição se perde e vale o caminho.
    let recarregado = antes.replace("\"z\": 0", "\"z\": 1");
    let mudanca = inteiro(&recarregado);
    for (depois, mudanca) in [inserido, renomeado, (recarregado, mudanca)] {
        let novo = conteudo(&depois);
        let diagrama = com_lotes(&novo, &lotes.acompanhar(&antigo, &novo, &[mudanca]));
        let mais = |campo: &openjsoneditor_core::projecao::Campo| {
            matches!(campo.linha, Linha::Mais { .. })
        };
        assert!(!diagrama.projecao().campos().iter().any(mais), "{depois}");
    }
    // O array que sumiu não abre Lote em outro lugar.
    let (depois, mudanca) = trocar(&antes, &format!("[{lista}]"), "0");
    let novo = conteudo(&depois);
    let diagrama = com_lotes(&novo, &lotes.acompanhar(&antigo, &novo, &[mudanca]));
    assert_eq!(nos(&diagrama)[0], "doc.json: x={1 key} | l=0 | z=0");
}

#[test]
fn deslocamento_segue_o_no_com_o_cursor_ou_o_pai() {
    let texto = r#"{"a": {"x": 1, "y": 2}, "b": {"w": 3}}"#;
    let antigo = diagrama(texto);
    let y = |diagrama: &Diagrama, nome: &str| {
        let nos = 0..diagrama.projecao().nos().len();
        let no = nos.into_iter().find(|&no| diagrama.cabecalho(no).as_deref() == Some(nome));
        diagrama.caixa(no.unwrap()).y
    };

    // Uma colagem que muda os dois Nós, com o cursor em `b`.
    let (depois, primeira) = trocar(texto, r#""x": 1"#, r#""x": 1, "n": 0, "m": 0"#);
    let (depois, segunda) = trocar(&depois, r#""w": 3"#, r#""w": 3, "k": 4"#);
    let novo = diagrama(&depois);
    let cursor = depois.find("4").unwrap();
    let esperado = y(&novo, "b") - y(&antigo, "b");
    assert_eq!(esperado, 44.);
    assert_eq!(novo.deslocamento(&antigo, &[primeira, segunda], cursor), (0., esperado));

    // O cursor em um Nó que acabou de surgir dentro de `b`.
    let (depois, segunda) =
        trocar(&trocar(texto, r#""x": 1"#, r#""x": 1, "n": 0, "m": 0"#).0, "3", r#"{"q": 5}"#);
    let novo = diagrama(&depois);
    let cursor = depois.find("5").unwrap();
    assert_eq!(novo.deslocamento(&antigo, &[primeira, segunda], cursor), (0., esperado));
}

#[test]
fn ponto_encontra_o_no_e_o_campo() {
    let diagrama = diagrama(r#"{"a": "1\n2", "b": {"c": 3}}"#);
    let caixa = diagrama.caixa(0);
    assert_eq!(diagrama.em(caixa.x + 5., caixa.y + 5.), Some((0, None)));
    assert_eq!(diagrama.em(caixa.x + 5., diagrama.topo_do_campo(0, 0) + 30.), Some((0, Some(0))));
    assert_eq!(diagrama.em(caixa.x + 5., diagrama.topo_do_campo(0, 1) + 5.), Some((0, Some(1))));
    assert_eq!(diagrama.em(caixa.direita() + 5., caixa.y), None);
}

fn json() -> impl Strategy<Value = String> {
    let folha = prop_oneof![
        Just("null".to_owned()),
        Just("true".to_owned()),
        (-1000..1000_i32).prop_map(|n| n.to_string()),
        "[a-zç世 #]{0,90}".prop_map(|texto| format!("\"{texto}\"")),
    ];
    folha.prop_recursive(5, 80, 6, |dentro| {
        prop_oneof![
            prop::collection::vec(dentro.clone(), 0..6)
                .prop_map(|itens| format!("[{}]", itens.join(", "))),
            prop::collection::vec(("[a-c世]{0,30}", dentro), 0..6).prop_map(|campos| {
                let campos: Vec<String> =
                    campos.into_iter().map(|(k, v)| format!("\"{k}\": {v}")).collect();
                format!("{{{}}}", campos.join(", "))
            }),
        ]
    })
}

const TUDO: Retangulo = Retangulo { x: -1e9, y: -1e9, largura: 2e9, altura: 2e9 };

/// Traços como pares de pontas.
fn tracos(diagrama: &Diagrama, conexao: usize, area: Retangulo) -> Vec<[(f64, f64); 2]> {
    let mut pontas = Vec::new();
    diagrama.tracar(&diagrama.conexoes()[conexao], area, |traco| {
        pontas.push(match traco {
            Traco::Reta { de, ate } | Traco::Canto { de, ate, .. } => [de, ate],
        });
    });
    pontas
}

/// Distância do ponto à reta horizontal ou vertical, ou às pontas do canto.
fn toca(ponto: (f64, f64), [de, ate]: [(f64, f64); 2]) -> bool {
    let entre = |v: f64, a: f64, b: f64| a.min(b) - 1e-6 <= v && v <= a.max(b) + 1e-6;
    let reta = de.0 == ate.0 || de.1 == ate.1;
    if reta {
        entre(ponto.0, de.0, ate.0) && entre(ponto.1, de.1, ate.1)
    } else {
        [de, ate].iter().any(|p| (p.0 - ponto.0).abs() < 1e-6 && (p.1 - ponto.1).abs() < 1e-6)
    }
}

#[test]
fn documento_acima_de_um_limite_abre_sem_diagrama() {
    let limite = |texto: &str| Limite::de(&conteudo(texto));
    let lista = |item: &str, vezes: usize| format!("[{}]", vec![item; vezes].join(","));
    // O Nó raiz também conta.
    assert_eq!(limite(&lista("{}", 49_999)), None);
    assert_eq!(limite(&lista("{}", 50_000)), Some(Limite::Nos));
    assert_eq!(limite(&format!("\"{}\"", "a".repeat(5 * 1024 * 1024 - 2))), None);
    assert_eq!(limite(&format!("\"{}\"", "a".repeat(5 * 1024 * 1024 - 1))), Some(Limite::Tamanho));
    assert_eq!(limite(&("[".repeat(512) + &"]".repeat(512))), None);
    assert_eq!(limite(&("[".repeat(513) + &"]".repeat(513))), Some(Limite::Profundidade));
}

proptest! {
    /// Nenhum array gerado passa de um Lote: a projeção mostra todos os Nós.
    #[test]
    fn conta_os_mesmos_nos_que_a_projecao(texto in json()) {
        let conteudo = conteudo(&texto);
        let projetados = com_lotes(&conteudo, &Lotes::default()).projecao().nos().len();
        prop_assert_eq!(contar_nos(&conteudo), projetados);
    }

    #[test]
    fn nos_nao_se_sobrepoem_e_o_texto_cabe(texto in json()) {
        let diagrama = diagrama(&texto);
        let nos = diagrama.projecao().nos();
        for (no, dados) in nos.iter().enumerate() {
            let caixa = diagrama.caixa(no);
            prop_assert!(caixa.largura <= 320.);
            prop_assert!(caixa.direita() <= diagrama.largura() + 1e-6);
            prop_assert!(caixa.baixo() <= diagrama.altura() + 1e-6);
            for outro in 0..no {
                let outra = diagrama.caixa(outro);
                let separadas = caixa.x >= outra.direita() || outra.x >= caixa.direita()
                    || caixa.y >= outra.baixo() || outra.y >= caixa.baixo();
                prop_assert!(separadas, "{no} sobre {outro}");
            }
            if let Some(pai) = dados.pai {
                prop_assert!(caixa.x >= diagrama.caixa(pai).direita() + 72. - 1e-6);
                if nos[pai].filhos.start == no {
                    prop_assert_eq!(caixa.y, diagrama.caixa(pai).y);
                }
            }
            for campo in dados.campos.clone() {
                let exibido = diagrama.exibido(no, campo);
                prop_assert!(exibido.valor.len() <= 3);
                let recuo = if exibido.chave.is_some() { diagrama.x_dos_valores(no) } else { caixa.x + 10. };
                for linha in &exibido.valor {
                    let colunas: usize =
                        linha.chars().map(|c| if c == '世' { 2 } else { 1 }).sum();
                    let fim = recuo + colunas as f64 * openjsoneditor_core::layout::COLUNA;
                    prop_assert!(fim <= caixa.direita() - 10. + 1e-6, "{linha:?}");
                }
            }
        }
    }

    #[test]
    fn conexoes_chegam_a_todos_os_nos_sem_vaos(texto in json()) {
        let diagrama = diagrama(&texto);
        let ligados: usize = diagrama.conexoes().iter().map(|c| c.filhos.len()).sum();
        prop_assert_eq!(ligados, diagrama.projecao().nos().len() - 1);
        for (indice, conexao) in diagrama.conexoes().iter().enumerate() {
            let tracos = tracos(&diagrama, indice, TUDO);
            // Tudo o que se alcança a partir do primeiro traço.
            let mut alcancados = vec![tracos[0]];
            let mut restantes = tracos[1..].to_vec();
            while let Some(proximo) = restantes.iter().position(|&traco| {
                alcancados.iter().any(|&outro| {
                    traco.iter().any(|&p| toca(p, outro)) || outro.iter().any(|&p| toca(p, traco))
                })
            }) {
                alcancados.push(restantes.swap_remove(proximo));
            }
            prop_assert!(restantes.is_empty(), "soltos: {restantes:?}");
            for filho in conexao.filhos.clone() {
                let caixa = diagrama.caixa(filho);
                let chega = alcancados.iter().flatten().any(|p| {
                    p.0 == caixa.x && caixa.y < p.1 && p.1 < caixa.baixo()
                });
                prop_assert!(chega, "Nó {filho} sem Conexão");
            }
        }
    }

    #[test]
    fn quebra_mantem_todo_o_texto_que_cabe(frase in "[a-z世]{1,50}( [a-z世]{1,50}){0,4}") {
        let linhas = diagrama(&format!("\"{frase}\"")).exibido(0, 0).valor;
        let juntas: String = linhas.concat().replace(' ', "");
        let original = frase.replace(' ', "");
        match juntas.strip_suffix('…') {
            Some(inicio) => prop_assert!(linhas.len() == 3 && original.starts_with(inicio)),
            None => prop_assert_eq!(juntas, original),
        }
    }
}
