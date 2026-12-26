//! Projeção, layout e estabilidade do Diagrama.

use openjsoneditor_core::{
    conteudo::{Conteudo, Mudanca, avancar, recuar},
    layout::{Contagem, Diagrama, Estilo, Retangulo, Rotulos, Traco},
    projecao::{Cores, Dobras, Limite, Linha, Projecao, TipoDeNo, contar_nos},
    selecao::{Alvo, Direcao},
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

fn rotulos() -> Rotulos {
    let contagem = |um: &str, varios: &str| Contagem { um: um.into(), varios: varios.into() };
    Rotulos {
        documento: "doc.json".into(),
        documento_vazio: "vazio".into(),
        chaves: contagem("{{n} key}", "{{n} keys}"),
        itens: contagem("[{n} item]", "[{n} items]"),
        mais_campos: contagem("mais {n} campo", "mais {n} campos"),
        mais_itens: contagem("mais {n} item", "mais {n} itens"),
        campos_ocultos: contagem("{n} oculto", "{n} ocultos"),
    }
}

fn com_dobras(conteudo: &Arc<Conteudo>, dobras: &Dobras) -> Diagrama {
    let projecao = Projecao::nova(conteudo.clone(), dobras, &mut Cores::default(), &NUNCA).unwrap();
    Diagrama::novo(projecao, rotulos(), &NUNCA).unwrap()
}

fn diagrama(texto: &str) -> Diagrama {
    com_dobras(&conteudo(texto), &Dobras::default())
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
    let mut dobras = Dobras::default();
    for (mostrados, faltam) in [(100, 150), (200, 50), (250, 0)] {
        let diagrama = com_dobras(&conteudo, &dobras);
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
            dobras.abrir(array);
        }
    }
}

#[test]
fn cores_seguem_a_chave_de_origem_e_se_mantem() {
    let mut cores = Cores::default();
    let mut projetar = |texto: &str| {
        let projecao =
            Projecao::nova(conteudo(texto), &Dobras::default(), &mut cores, &NUNCA).unwrap();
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
    let mudanca = Mudanca::nova(inicio, inicio + antigo.len(), inicio + novo.len());
    (texto.replacen(antigo, novo, 1), mudanca)
}

#[test]
fn lotes_abertos_sobrevivem_a_edicoes_em_outros_pontos() {
    let lista = vec!["7"; 150].join(",");
    let antes = format!(r#"{{"x": {{"a": 1}}, "l": [{lista}], "z": 0}}"#);
    let antigo = conteudo(&antes);
    let array = antigo.estrutura().filhos(0).nth(1).unwrap();
    let mut dobras = Dobras::default();
    dobras.abrir(array);

    let inteiro = |depois: &str| Mudanca::nova(0, antes.len(), depois.len());
    let inserido = trocar(&antes, r#""x""#, r#""novo": [1, {"b": 2}], "x""#);
    let renomeado = trocar(&antes, r#""l""#, r#""lista""#);
    // Com o Texto inteiro trocado, a posição se perde e vale o caminho.
    let recarregado = antes.replace("\"z\": 0", "\"z\": 1");
    let mudanca = inteiro(&recarregado);
    for (depois, mudanca) in [inserido, renomeado, (recarregado, mudanca)] {
        let novo = conteudo(&depois);
        let diagrama = com_dobras(&novo, &dobras.acompanhar(&antigo, &novo, &[mudanca]));
        let mais = |campo: &openjsoneditor_core::projecao::Campo| {
            matches!(campo.linha, Linha::Mais { .. })
        };
        assert!(!diagrama.projecao().campos().iter().any(mais), "{depois}");
    }
    // O array que sumiu não abre Lote em outro lugar.
    let (depois, mudanca) = trocar(&antes, &format!("[{lista}]"), "0");
    let novo = conteudo(&depois);
    let diagrama = com_dobras(&novo, &dobras.acompanhar(&antigo, &novo, &[mudanca]));
    assert_eq!(nos(&diagrama)[0], "doc.json: x={1 key} | l=0 | z=0");
}

#[test]
fn recolher_esconde_o_que_parte_do_campo_e_sobrevive_a_edicoes() {
    let texto = r#"{"a": {"b": [{"c": 1}, {"d": 2}]}, "e": [3]}"#;
    let antigo = conteudo(texto);
    let item = |valor: &str| {
        (0..antigo.estrutura().quantos_itens()).find(|&i| antigo.valor(i) == valor).unwrap()
    };
    let mut dobras = Dobras::default();
    dobras.alternar(item(r#"[{"c": 1}, {"d": 2}]"#));
    let recolhido =
        ["doc.json: a={1 key} | e=[1 item]", "doc.json > a: b=[2 items]", "doc.json > e: 0=3"];
    assert_eq!(nos(&com_dobras(&antigo, &dobras)), recolhido);

    // Uma edição antes dele muda os números dos itens, mas não o que está recolhido.
    let (depois, mudanca) = trocar(texto, r#""a""#, r#""n": 0, "a""#);
    let novo = conteudo(&depois);
    let acompanhadas = dobras.acompanhar(&antigo, &novo, &[mudanca]);
    assert_eq!(nos(&com_dobras(&novo, &acompanhadas))[1], recolhido[1]);
    assert_eq!(nos(&com_dobras(&novo, &acompanhadas)).len(), 3);

    dobras.alternar(item(r#"[{"c": 1}, {"d": 2}]"#));
    assert_eq!(nos(&com_dobras(&antigo, &dobras)), nos(&diagrama(texto)));
}

#[test]
fn recolher_nao_move_os_nos_que_ficam_no_caminho() {
    let texto = r#"{"a": 1, "b": {"x": {"y": 1, "z": 2, "w": 3}, "v": [{"u": 1}]}, "c": {"d": 1}}"#;
    let conteudo = conteudo(texto);
    let aberto = com_dobras(&conteudo, &Dobras::default());
    let no = (0..aberto.projecao().nos().len())
        .find(|&no| aberto.cabecalho(no).as_deref() == Some("b"))
        .unwrap();
    let campo = aberto.projecao().nos()[no].campos.start;
    let Linha::Valor { item, .. } = aberto.projecao().campos()[campo].linha else { panic!() };
    let mut dobras = Dobras::default();
    dobras.alternar(item);
    let recolhido = com_dobras(&conteudo, &dobras);
    assert!(recolhido.projecao().campos()[campo].recolhido);
    assert_eq!(aberto.caixa(no), recolhido.caixa(no));
    // O botão continua sob o mouse.
    assert!(aberto.botao(no, campo).is_some());
    assert_eq!(aberto.botao(no, campo), recolhido.botao(no, campo));
}

#[test]
fn so_abre_os_lotes_que_faltam_para_mostrar_a_posicao() {
    let itens: Vec<String> = (0..350).map(|i| format!("{{\"i\": {i}}}")).collect();
    let texto = format!("{{\"l\": [{}]}}", itens.join(", "));
    let conteudo = conteudo(&texto);
    let posicao = texto.find("249").unwrap();
    let mostra = |dobras: &Dobras| {
        let diagrama = com_dobras(&conteudo, dobras);
        let projecao = diagrama.projecao();
        let campo = projecao.campo_da_posicao(projecao.no_da_posicao(posicao), posicao);
        let no = projecao.no_da_posicao(posicao);
        campo.is_some_and(|campo| diagrama.exibido(no, campo).valor == ["249"])
    };
    let mut dobras = Dobras::default();
    assert!(!mostra(&dobras));
    // São dois Lotes a mais.
    assert!(!dobras.abrir_ate(&conteudo, posicao, 1));
    assert!(dobras.abrir_ate(&conteudo, posicao, 2));
    assert!(mostra(&dobras));
    assert!(!dobras.abrir_ate(&conteudo, posicao, 2), "já está aberto");
    // O cursor encostado na chave de abertura já está no Nó.
    let abertura = texto.find(r#"{"i": 249}"#).unwrap();
    let diagrama = com_dobras(&conteudo, &dobras);
    let no = diagrama.projecao().no_da_posicao(abertura);
    assert_eq!(diagrama.cabecalho(no).as_deref(), Some("l[249]"));

    // Um Campo recolhido continua recolhido.
    let mut dobras = Dobras::default();
    dobras.alternar(conteudo.estrutura().filhos(0).next().unwrap());
    assert!(!dobras.abrir_ate(&conteudo, posicao, 9));
}

#[test]
fn a_selecao_destaca_o_caminho_e_o_que_parte_dela() {
    let diagrama = diagrama(r#"{"a": {"x": {"p": 1}, "y": {"q": 1}}, "b": {"z": 1}}"#);
    let projecao = diagrama.projecao();
    let nomes = |no: &str, com_campo: bool| {
        let no = (0..projecao.nos().len())
            .find(|&i| diagrama.cabecalho(i).as_deref() == Some(no))
            .unwrap();
        let campo = com_campo.then_some(projecao.nos()[no].campos.start);
        let relacionados = projecao.relacionados(no, campo);
        let nomes = (0..projecao.nos().len()).filter(|&i| relacionados[i]);
        nomes.map(|i| diagrama.cabecalho(i).unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(nomes("a", false), ["doc.json", "a", "x", "y"]);
    // O primeiro Campo de `a` é `x`.
    assert_eq!(nomes("a", true), ["doc.json", "a", "x"]);
    assert_eq!(nomes("y", false), ["doc.json", "a", "y"]);
}

#[test]
fn a_selecao_passa_de_no_a_campo_quando_o_item_muda_de_tipo() {
    let no_lugar = |texto, alvo: Alvo| alvo.no_lugar(diagrama(texto).projecao());
    // O objeto deixou de ter Nó, e só há a sua linha.
    assert_eq!(no_lugar(r#"{"a": 1}"#, Alvo::No(1)), Alvo::Campo(1));
    // Todos os itens viraram objetos, e cada um tem o seu Nó, sem linha.
    assert_eq!(no_lugar(r#"{"l": [{}, {}]}"#, Alvo::Campo(2)), Alvo::No(2));
    assert_eq!(no_lugar(r#"{"a": {"b": 1}}"#, Alvo::No(1)), Alvo::No(1));
}

fn ocultando(chaves: &[&str]) -> Dobras {
    let mut dobras = Dobras::default();
    dobras.ocultar(chaves.iter().map(|&chave| chave.to_owned()).collect::<BTreeSet<_>>().into());
    dobras
}

#[test]
fn ocultar_uma_chave_tira_os_seus_campos_e_o_que_parte_deles() {
    let conteudo = conteudo(
        r#"{"a": {"\u0062": 1, "c": 2}, "b": [{"a": 1}], "l": [{"b": {"x": 1}, "c": 3}, "b"]}"#,
    );
    let com = |chaves: &[&str]| nos(&com_dobras(&conteudo, &ocultando(chaves)));
    // Um valor igual à chave continua, e a chave é comparada sem os escapes.
    let sem_b = [
        "doc.json: a={2 keys} | l=[2 items] | 1 oculto",
        "doc.json > a: c=2 | 1 oculto",
        "doc.json > l: 0={2 keys} | 1=b",
        "l > l[0]: c=3 | 1 oculto",
    ];
    assert_eq!(com(&["b"]), sem_b);
    assert_eq!(com(&["a", "b", "l", "não existe"]), ["doc.json: 3 ocultos"]);
}

#[test]
fn os_lotes_so_contam_os_campos_que_aparecem() {
    let chaves = (0..100).map(|i| format!("o{i}")).chain((0..150).map(|i| format!("v{i}")));
    let chaves: Vec<_> = chaves.collect();
    let campos: Vec<_> = chaves.iter().map(|chave| format!(r#""{chave}": 1"#)).collect();
    let conteudo = conteudo(&format!("{{{}}}", campos.join(",")));
    let mut dobras = ocultando(&chaves[..100].iter().map(String::as_str).collect::<Vec<_>>());
    let do_fim = |dobras: &Dobras| {
        let diagrama = com_dobras(&conteudo, dobras);
        let campos = diagrama.projecao().campos();
        (campos.len(), campos[campos.len() - 2..].iter().map(|c| c.linha).collect::<Vec<_>>())
    };
    let ocultos = Linha::Ocultos { quantos: 100 };
    assert_eq!(do_fim(&dobras), (102, vec![Linha::Mais { quantos: 50 }, ocultos]));
    // O item 0 é o objeto. O 160 é `v59`, que já aparece, e o 210, `v109`.
    assert!(!dobras.abrir_caminho(&conteudo, 160));
    let mais = Alvo::Mais(0).posicao(com_dobras(&conteudo, &dobras).projecao());
    assert_eq!(mais, Some((0, Some(100))));
    let posicao = |item| conteudo.item(item).trecho().start;
    assert!(!dobras.abrir_ate(&conteudo, posicao(50), 9), "está oculto");
    assert!(dobras.abrir_ate(&conteudo, posicao(210), 9));
    let (quantos, linhas) = do_fim(&dobras);
    assert_eq!((quantos, linhas[1]), (151, ocultos));
}

#[test]
fn o_que_esta_oculto_leva_a_linha_que_o_conta() {
    use Direcao::*;
    let texto = r#"{"a": {"b": {"x": [7]}, "c": 2}, "d": 3}"#;
    let conteudo = conteudo(texto);
    let item = |valor: &str| {
        (0..conteudo.estrutura().quantos_itens()).find(|&i| conteudo.valor(i) == valor).unwrap()
    };
    let (a, sete) = (item(r#"{"b": {"x": [7]}, "c": 2}"#), Alvo::Campo(item("7")));
    let mut dobras = ocultando(&["b", "x"]);
    dobras.alternar(a);
    assert_eq!(sete.posicao(com_dobras(&conteudo, &dobras).projecao()), None);
    // Abre o Campo recolhido que contém a linha.
    assert!(dobras.abrir_caminho(&conteudo, sete.item()));

    let diagrama = com_dobras(&conteudo, &dobras);
    let projecao = diagrama.projecao();
    let linha = sete.posicao(projecao).unwrap();
    assert_eq!(diagrama.exibido(linha.0, linha.1.unwrap()).valor, ["1 oculto"]);
    assert_eq!(sete.visivel(projecao), Alvo::Ocultos(a));
    assert_eq!(Alvo::Campo(item("2")).visivel(projecao), Alvo::Campo(item("2")));
    // O cursor do Texto marca a mesma linha.
    let cursor = texto.find('7').unwrap();
    let no = projecao.no_da_posicao(cursor);
    assert_eq!((no, projecao.campo_da_posicao(no, cursor)), linha);

    assert_eq!(Alvo::Campo(item("2")).vizinho(projecao, Abaixo), Some(Alvo::Ocultos(a)));
    assert_eq!(sete.vizinho(projecao, Acima), Some(Alvo::Campo(item("2"))));
    assert_eq!(sete.vizinho(projecao, Fora), Some(Alvo::Campo(a)));
    // Sem nada oculto, a linha some, e fica o Nó.
    let sem_ocultos = com_dobras(&conteudo, &Dobras::default());
    assert_eq!(Alvo::Ocultos(a).no_lugar(sem_ocultos.projecao()), Alvo::No(a));
}

#[test]
fn as_setas_percorrem_campos_nos_irmaos_e_niveis() {
    use Direcao::*;
    let conteudo = conteudo(r#"{"a": 1, "l": [{"x": 2}, {}, {"y": [3]}]}"#);
    let diagrama = com_dobras(&conteudo, &Dobras::default());
    let item = |valor: &str| {
        (0..conteudo.estrutura().quantos_itens()).find(|&i| conteudo.valor(i) == valor).unwrap()
    };
    let lista = item(r#"[{"x": 2}, {}, {"y": [3]}]"#);
    for (de, direcao, para) in [
        (Alvo::No(0), Abaixo, Some(Alvo::Campo(item("1")))),
        (Alvo::Campo(item("1")), Acima, None),
        (Alvo::Campo(item("1")), Abaixo, Some(Alvo::Campo(lista))),
        (Alvo::Campo(item("1")), Dentro, None),
        (Alvo::Campo(lista), Abaixo, None),
        (Alvo::Campo(lista), Dentro, Some(Alvo::Campo(item("2")))),
        // Ao fim de um Nó, passa ao seguinte do mesmo array. Um objeto vazio não tem Campos.
        (Alvo::Campo(item("2")), Abaixo, Some(Alvo::No(item("{}")))),
        (Alvo::No(item("{}")), Abaixo, Some(Alvo::Campo(item("[3]")))),
        (Alvo::Campo(item("[3]")), Acima, Some(Alvo::No(item("{}")))),
        (Alvo::Campo(item("[3]")), Fora, Some(Alvo::Campo(lista))),
        (Alvo::Campo(item("3")), Fora, Some(Alvo::Campo(item("[3]")))),
        (Alvo::Campo(lista), Fora, None),
    ] {
        assert_eq!(de.vizinho(diagrama.projecao(), direcao), para, "{de:?} {direcao:?}");
    }
}

#[test]
fn posicoes_vao_e_voltam_entre_as_versoes() {
    let mudancas = [Mudanca::nova(5, 8, 6), Mudanca::nova(0, 0, 10)];
    assert_eq!(avancar(3, &mudancas), Some(13));
    assert_eq!(avancar(6, &mudancas), None);
    assert_eq!(avancar(20, &mudancas), Some(28));
    assert_eq!(recuar(28, &mudancas), Some(20));
    assert_eq!(recuar(5, &mudancas), None);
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
    assert_eq!(novo.deslocamento(&antigo, &[primeira.clone(), segunda], cursor), (0., esperado));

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

#[test]
fn a_vaga_abre_uma_linha_no_no() {
    let antes = diagrama(r#"{"a": 1, "b": {"c": 2}, "d": [{}, {"e": 3}]}"#);
    let campos = antes.projecao().nos()[0].campos.clone();
    let com_vaga = antes.com_vaga(0, campos.start + 1);
    let (_, vaga) = com_vaga.vaga().unwrap();
    let topo = |diagrama: &Diagrama, campo| diagrama.topo_do_campo(0, campo);
    assert_eq!(vaga.y, topo(&antes, campos.start + 1));
    assert_eq!(topo(&com_vaga, campos.start), topo(&antes, campos.start));
    assert_eq!(topo(&com_vaga, campos.start + 1), vaga.baixo());
    assert_eq!(com_vaga.caixa(0).altura, antes.caixa(0).altura + vaga.altura);
    assert_eq!(com_vaga.largura(), antes.largura());

    // No fim de qualquer Nó, inclusive o de um objeto vazio, a linha cabe nele sem tocar outro.
    for no in 0..antes.projecao().nos().len() {
        let com_vaga = antes.com_vaga(no, antes.projecao().nos()[no].campos.end);
        let ((_, vaga), caixa) = (com_vaga.vaga().unwrap(), com_vaga.caixa(no));
        assert!(caixa.y < vaga.y && vaga.baixo() < caixa.baixo(), "Nó {no}");
        assert_eq!(com_vaga.nos_em(vaga).collect::<Vec<_>>(), [no]);
        assert_eq!(com_vaga.conexoes().len(), antes.conexoes().len());
    }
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
        let projetados = com_dobras(&conteudo, &Dobras::default()).projecao().nos().len();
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
                let botao = diagrama.botao(no, campo);
                let limite = botao.map_or(caixa.direita(), |botao| botao.x);
                for linha in &exibido.valor {
                    let colunas: usize =
                        linha.chars().map(|c| if c == '世' { 2 } else { 1 }).sum();
                    let fim = recuo + colunas as f64 * openjsoneditor_core::layout::COLUNA;
                    prop_assert!(fim <= limite - 10. + 1e-6, "{linha:?}");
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
