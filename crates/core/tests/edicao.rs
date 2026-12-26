//! Edição do Documento por troca de trechos, por exemplos e por propriedades.

mod comum;

use comum::{Valor, escrever, reconstruir, separador, valor};
use openjsoneditor_core::{
    analise::Tipo,
    conteudo::{Conteudo, Mudanca, acompanhar, origem},
    edicao::{
        Lugar, Perda, Recusa, Troca, apagar, apagar_varios, comecar, diferenca, inserir, renomear,
        trocar_de_lugar, trocar_tipo, trocar_valor, valor_digitado,
    },
    historico::Historico,
};
use proptest::{prelude::*, sample::Index};
use std::sync::atomic::AtomicBool;

fn ler(texto: &str) -> Conteudo {
    Conteudo::analisar(texto.to_owned(), &AtomicBool::new(false))
        .unwrap_or_else(|falha| panic!("{texto:?}: {falha:?}"))
}

fn aplicar(texto: &str, troca: &Troca) -> String {
    let mut novo = texto.to_owned();
    novo.replace_range(troca.trecho.clone(), &troca.novo);
    novo
}

/// Item com este valor escrito, e o seu Documento.
fn achar(texto: &str, valor: &str) -> (Conteudo, usize) {
    let conteudo = ler(texto);
    let item = (0..conteudo.estrutura().quantos_itens())
        .find(|&item| conteudo.valor(item) == valor)
        .unwrap_or_else(|| panic!("{valor} não está em {texto}"));
    (conteudo, item)
}

fn sem(texto: &str, valor: &str) -> String {
    let (conteudo, item) = achar(texto, valor);
    aplicar(texto, &apagar(&conteudo, item).unwrap())
}

fn com_novo(texto: &str, lugar: fn(usize) -> Lugar, vizinho: &str) -> String {
    let (conteudo, item) = achar(texto, vizinho);
    let aberto = match lugar(item) {
        Lugar::NoFim(aberto) => aberto,
        _ => conteudo.estrutura().pai(item).unwrap(),
    };
    let chave = (conteudo.item(aberto).tipo == Tipo::Objeto).then_some("n");
    aplicar(texto, &inserir(&conteudo, lugar(item), chave, "9").unwrap().troca)
}

/// Troca de lugar os itens com estes valores escritos.
fn trocados(texto: &str, um: &str, outro: &str) -> String {
    let (conteudo, item) = achar(texto, um);
    aplicar(texto, &trocar_de_lugar(&conteudo, item, achar(texto, outro).1).unwrap())
}

#[test]
fn trocar_um_valor_mantem_o_tipo() {
    let texto = r#"{"a": "x", "b": 1.10, "c": true, "d": null}"#;
    let trocar = |valor, digitado| {
        let (conteudo, item) = achar(texto, valor);
        trocar_valor(&conteudo, item, digitado).map(|troca| troca.novo)
    };
    assert_eq!(trocar("\"x\"", "é \"/\\\n\u{1}"), Ok(r#""é \"/\\\n\u0001""#.to_owned()));
    assert_eq!(trocar("1.10", " 2.50 "), Ok("2.50".to_owned()));
    assert_eq!(trocar("1.10", "01"), Err(Recusa::NumeroInvalido));
    assert_eq!(trocar("1.10", ""), Err(Recusa::NumeroInvalido));
    assert_eq!(trocar("true", "false"), Ok("false".to_owned()));
    assert_eq!(trocar("true", "sim"), Err(Recusa::BooleanoInvalido));
    assert_eq!(trocar("null", "1"), Err(Recusa::NaoSeAplica));
    assert_eq!(trocar(texto, "1"), Err(Recusa::NaoSeAplica));
}

#[test]
fn renomear_recusa_chave_repetida() {
    let texto = r#"{"a": 1, "\u0062": 2, "c": [3]}"#;
    let com_nome = |valor, chave| {
        let (conteudo, item) = achar(texto, valor);
        renomear(&conteudo, item, chave).map(|troca| aplicar(texto, &troca))
    };
    assert_eq!(com_nome("1", ""), Ok(r#"{"": 1, "\u0062": 2, "c": [3]}"#.to_owned()));
    assert_eq!(com_nome("1", "a"), Ok(texto.to_owned()));
    assert_eq!(com_nome("1", "b"), Err(Recusa::ChaveRepetida));
    assert_eq!(com_nome("3", "b"), Err(Recusa::NaoSeAplica));
}

#[test]
fn chave_repetida_no_texto_pode_ser_renomeada() {
    let conteudo = ler(r#"{"a": 1, "a": 2, "\ud800": 3}"#);
    let filho = |indice| conteudo.estrutura().filhos(0).nth(indice).unwrap();
    assert_eq!(conteudo.chave_editavel(filho(1)).as_deref(), Some("a"));
    let troca = renomear(&conteudo, filho(1), "b").unwrap();
    assert_eq!(aplicar(conteudo.texto(), &troca), r#"{"a": 1, "b": 2, "\ud800": 3}"#);
    // Metade de um par substituto se perderia ao ser escrita de novo.
    assert_eq!(conteudo.chave_editavel(filho(2)), None);
    assert_eq!(conteudo.chave_editavel(0), None);
}

#[test]
fn trocar_o_tipo_mantem_o_que_tem_equivalente() {
    use Tipo::*;
    let valor = Some(Perda::Valor);
    for (antes, tipo, depois, perda) in [
        // Sem perda.
        ("\"42\"", Numero, "42", None),
        ("\"\\u0031.50\"", Numero, "1.50", None),
        ("1.50", Texto, "\"1.50\"", None),
        ("true", Texto, "\"true\"", None),
        ("\"false\"", Booleano, "false", None),
        ("\"null\"", Nulo, "null", None),
        // Um valor vazio não tem o que perder.
        ("null", Texto, "\"\"", None),
        ("null", Objeto, "{}", None),
        ("\"\"", Numero, "0", None),
        ("[ ]", Nulo, "null", None),
        // Com perda, vale o padrão do novo tipo.
        ("\"abc\"", Numero, "0", valor),
        ("\" 42\"", Numero, "0", valor),
        ("\"x\"", Booleano, "false", valor),
        ("1", Booleano, "false", valor),
        ("true", Numero, "0", valor),
        ("7", Nulo, "null", valor),
        ("7", Array, "[]", valor),
        ("[1, [2, 3]]", Texto, "\"\"", Some(Perda::Itens(2))),
        ("[ /* nada */ ]", Numero, "0", valor),
        // Entre objeto e array.
        ("{\"b\": 1, \"a\": {\"c\": 2}}", Array, "[1, {\"c\": 2}]", Some(Perda::Chaves(2))),
        ("{ }", Array, "[ ]", None),
        ("[1, [2]]", Objeto, "{\"0\": 1, \"1\": [2]}", None),
        ("[\n\t1, // um\n]", Objeto, "{\n\t\"0\": 1, // um\n}", None),
        ("{\"a\" // chave\n: 1}", Array, "[// chave\n 1]", Some(Perda::Chaves(1))),
    ] {
        let conversao = trocar_tipo(&ler(antes), 0, tipo).unwrap();
        assert_eq!((&*conversao.troca.novo, conversao.perda), (depois, perda), "{antes}");
    }
    assert_eq!(trocar_tipo(&ler("1"), 0, Numero), Err(Recusa::NaoSeAplica));
    // Os dois-pontos imitam os do Documento.
    let (conteudo, item) = achar("{\"a\":[1]}", "[1]");
    assert_eq!(trocar_tipo(&conteudo, item, Objeto).unwrap().troca.novo, "{\"0\":1}");
}

#[test]
fn o_item_novo_imita_os_vizinhos() {
    use Lugar::*;
    for (texto, lugar, vizinho, esperado) in [
        // Recuo com tabs, CRLF e dois-pontos sem espaço.
        ("{\r\n\t\"a\":1\r\n}", Depois as fn(_) -> _, "1", "{\r\n\t\"a\":1,\r\n\t\"n\":9\r\n}"),
        ("{\n    \"a\": 1\n}", Antes, "1", "{\n    \"n\": 9,\n    \"a\": 1\n}"),
        // Objeto em uma linha.
        ("{\"a\": 1, \"b\": 2}", Depois, "1", "{\"a\": 1, \"n\": 9, \"b\": 2}"),
        ("{ \"a\": 1 }", Depois, "1", "{ \"a\": 1, \"n\": 9 }"),
        ("{\"a\":1}", Depois, "1", "{\"a\":1,\"n\":9}"),
        ("[1,2]", Antes, "1", "[9,1,2]"),
        ("[1, 2]", Depois, "2", "[1, 2, 9]"),
        // Vírgula final só onde já havia.
        ("[\n  1,\n]", Depois, "1", "[\n  1,\n  9,\n]"),
        // O comentário do fim da linha continua com o seu item.
        ("[\n  1 // um\n]", Depois, "1", "[\n  1, // um\n  9\n]"),
        ("[\n  1, // um\n  2\n]", Depois, "1", "[\n  1, // um\n  9,\n  2\n]"),
        ("[\n  // um\n  1\n]", Antes, "1", "[\n  9,\n  // um\n  1\n]"),
        // Linha em branco entre vizinhos não é copiada.
        ("[\n  1,\n\n  2\n]", Depois, "2", "[\n  1,\n\n  2,\n  9\n]"),
        // Sem vizinhos, vale o recuo do Documento e, por último, dois espaços.
        ("{}", NoFim, "{}", "{\n  \"n\": 9\n}"),
        ("{\n   \"a\": []\n}", NoFim, "[]", "{\n   \"a\": [\n      9\n   ]\n}"),
        ("{\"a\": {}}", NoFim, "{}", "{\"a\": {\"n\": 9}}"),
        ("[ // vazio\n]", NoFim, "[ // vazio\n]", "[ // vazio\n  9\n]"),
    ] {
        assert_eq!(com_novo(texto, lugar, vizinho), esperado, "{texto:?}");
    }
}

#[test]
fn apagar_leva_a_virgula_e_os_comentarios_do_item() {
    for (texto, valor, esperado) in [
        ("[1, 2, 3]", "1", "[2, 3]"),
        ("[1, 2, 3]", "2", "[1, 3]"),
        ("[1, 2, 3]", "3", "[1, 2]"),
        ("[\n  1\n]", "1", "[]"),
        ("[\n  1,\n  2,\n]", "2", "[\n  1,\n]"),
        (
            "{\n  \"a\": 1,\n  // dois\n  \"b\": 2, // 2\n  \"c\": 3\n}",
            "2",
            "{\n  \"a\": 1,\n  \"c\": 3\n}",
        ),
        // O comentário separado por linha em branco fica.
        ("[\n  1,\n  // seção\n\n  2\n]", "2", "[\n  1\n  // seção\n]"),
        ("[ // lista\n  1,\n  2\n]", "1", "[ // lista\n  2\n]"),
        // O comentário do item anterior também, mesmo sem a sua vírgula.
        ("[\n  1, // um\n  2\n]", "2", "[\n  1 // um\n]"),
        ("[1, // um\n 2]", "2", "[1 // um\n]"),
        ("[1, /* dois */ 2, 3]", "2", "[1, 3]"),
        ("[\n  1 // um\n  , // 1\n  2\n]", "2", "[\n  1 // um\n   // 1\n]"),
    ] {
        assert_eq!(sem(texto, valor), esperado, "{texto:?}");
    }
    let conteudo = ler("[1]");
    assert_eq!(apagar(&conteudo, 0), None);
}

#[test]
fn apagar_varios_e_uma_so_troca() {
    for (texto, valores, esperado) in [
        ("[1, 2, 3, 4]", &["2", "3"] as &[_], "[1, 4]"),
        ("[1, 2, 3]", &["3", "2"], "[1]"),
        ("[1, 2]", &["1", "2"], "[]"),
        // O que está dentro de outro sai com ele.
        ("[[1, 2], 3]", &["1", "[1, 2]"], "[3]"),
        (
            "{\n  \"a\": {\n    \"b\": 1, // um\n    \"c\": 2\n  },\n  \"d\": [3, 4]\n}",
            &["1", "4"],
            "{\n  \"a\": {\n    \"c\": 2\n  },\n  \"d\": [3]\n}",
        ),
    ] {
        let conteudo = ler(texto);
        let itens: Vec<_> = valores.iter().map(|valor| achar(texto, valor).1).collect();
        assert_eq!(aplicar(texto, &apagar_varios(&conteudo, &itens).unwrap()), esperado, "{texto}");
    }
    let conteudo = ler("[1, 2]");
    assert_eq!(apagar_varios(&conteudo, &[0, 1]), None);
    assert_eq!(apagar_varios(&conteudo, &[]), None);
}

#[test]
fn o_valor_novo_tem_o_tipo_do_que_foi_digitado() {
    for (digitado, esperado) in [
        (" 1.10 ", "1.10"),
        ("true", "true"),
        ("null", "null"),
        ("", "\"\""),
        ("01", "\"01\""),
        ("True", "\"True\""),
        (" a b", "\" a b\""),
        // As aspas fazem de um número um texto. Sem par, elas são parte dele.
        ("\"42\"", "\"42\""),
        ("\"a", "\"\\\"a\""),
        ("\"a\" // b", "\"\\\"a\\\" // b\""),
        ("{}", "\"{}\""),
    ] {
        assert_eq!(valor_digitado(digitado), esperado, "{digitado:?}");
    }
}

#[test]
fn comecar_escreve_depois_dos_comentarios() {
    for (texto, esperado) in [
        ("", "{}"),
        ("\n", "{}\n"),
        ("// a\n", "// a\n{}"),
        ("// a", "// a\n{}"),
        ("/* a */ \r\n\r\n", "/* a */ \r\n{}\r\n"),
    ] {
        assert_eq!(aplicar(texto, &comecar(&ler(texto), "{}").unwrap()), esperado, "{texto:?}");
    }
    assert_eq!(comecar(&ler("1"), "{}"), None);
}

#[test]
fn o_caminho_e_o_jsonpath_normalizado() {
    let texto = r#"{"itens": [0, {"it's": 1}], "a\\b\n\u000B\"é": 2, "\ud800": 3}"#;
    let caminho = |valor| {
        let (conteudo, item) = achar(texto, valor);
        conteudo.jsonpath(item)
    };
    assert_eq!(caminho(texto).as_deref(), Some("$"));
    assert_eq!(caminho("1").as_deref(), Some(r"$['itens'][1]['it\'s']"));
    assert_eq!(caminho("2").as_deref(), Some(r#"$['a\\b\n\u000b"é']"#));
    assert_eq!(caminho("3"), None);
}

#[test]
fn desfazer_um_mover_devolve_cada_item_ao_seu_lugar() {
    let texto = "[[1], [2]]";
    let (antes, item) = achar(texto, "[1]");
    let troca = trocar_de_lugar(&antes, item, achar(texto, "[2]").1).unwrap();
    let novo = aplicar(texto, &troca);
    let depois = ler(&novo);
    let mut historico = Historico::default();
    historico.registrar(&troca, texto);

    // O editor só informa os limites do trecho.
    let (inicio, fim) = (troca.trecho.start, troca.trecho.end);
    let do_editor = Mudanca::nova(inicio, inicio + troca.novo.len(), fim);
    let ler_em = |texto: &str| {
        let texto = texto.to_owned();
        move |trecho: std::ops::Range<usize>| texto[trecho].to_owned()
    };
    let desfeita = historico.reconhecer(&do_editor, ler_em(texto)).unwrap();
    let movido = acompanhar(item, &antes, &depois, &[troca.mudanca()]).unwrap();
    assert_eq!(depois.valor(movido), "[1]");
    assert_eq!(acompanhar(movido, &depois, &antes, &[desfeita]), Some(item));

    // O refazer tem os mesmos limites, e só o que foi escrito os distingue.
    let refeita = historico.reconhecer(&do_editor, ler_em(&novo)).unwrap();
    assert_eq!(acompanhar(item, &antes, &depois, &[refeita]), Some(movido));
    assert_eq!(historico.reconhecer(&do_editor, |_| "[3], [4]".into()), None);
}

#[test]
fn mover_leva_os_comentarios_e_deixa_as_virgulas() {
    for (texto, valor, esperado) in [
        ("[1, 2]", "1", "[2, 1]"),
        ("[\n  1,\n  2,\n]", "1", "[\n  2,\n  1,\n]"),
        (
            "{\n  // a\n  \"a\": 1, // um\n\n  \"b\": 2 // dois\n}",
            "1",
            "{\n  \"b\": 2, // dois\n\n  // a\n  \"a\": 1 // um\n}",
        ),
        // Um comentário de linha não pode engolir o que vem depois.
        ("[1, 2 // dois\n]", "1", "[2, // dois\n 1\n]"),
        ("[\n  1, // um\n  2]", "1", "[\n  2,\n  1 // um\n  ]"),
    ] {
        assert_eq!(trocados(texto, valor, "2"), esperado, "{texto:?}");
        assert_eq!(trocados(texto, "2", valor), esperado, "{texto:?}");
    }
    // O que está entre os dois não sai do lugar.
    let texto = "[\n  1, // um\n  // tres\n  3,\n  2\n]";
    assert_eq!(trocados(texto, "1", "2"), "[\n  2,\n  // tres\n  3,\n  1 // um\n]");

    let (conteudo, item) = achar("[1, [2]]", "1");
    assert_eq!(trocar_de_lugar(&conteudo, item, item), None);
    assert_eq!(trocar_de_lugar(&conteudo, item, item + 2), None, "não são irmãos");
}

#[derive(Clone, Copy, Debug)]
enum Acao {
    TrocarValor,
    Renomear,
    InserirAntes,
    InserirDepois,
    InserirNoFim,
    /// Com o irmão que está a tantas posições, em ciclo.
    Trocar(usize),
    Apagar,
}

/// O objeto ou array do Documento gerado que corresponde ao item, pela ordem de leitura.
fn no_modelo<'a>(valor: &'a mut Valor, item: &mut usize) -> Option<&'a mut Valor> {
    if *item == 0 {
        return Some(valor);
    }
    *item -= 1;
    match valor {
        Valor::Simples(..) => None,
        Valor::Array(itens) => itens.iter_mut().find_map(|filho| no_modelo(filho, item)),
        Valor::Objeto(campos) => campos.iter_mut().find_map(|(_, filho)| no_modelo(filho, item)),
    }
}

/// Aplica a ação ao Documento gerado, na posição `indice` do objeto ou array.
fn agir(aberto: &mut Valor, acao: Acao, indice: usize) {
    fn em<T>(itens: &mut Vec<T>, acao: Acao, indice: usize, novo: T) {
        match acao {
            Acao::InserirAntes => itens.insert(indice, novo),
            Acao::InserirDepois => itens.insert(indice + 1, novo),
            Acao::InserirNoFim => itens.push(novo),
            Acao::Trocar(passo) => {
                let outro = (indice + passo) % itens.len();
                itens.swap(indice, outro);
            }
            Acao::Apagar => drop(itens.remove(indice)),
            Acao::TrocarValor | Acao::Renomear => unreachable!(),
        }
    }
    let nove = Valor::Simples(Tipo::Numero, "9".to_owned());
    match (aberto, acao) {
        (Valor::Objeto(campos), Acao::Renomear) => campos[indice].0 = "\"nova chave\"".to_owned(),
        (Valor::Objeto(campos), _) => {
            em(campos, acao, indice, ("\"nova chave\"".to_owned(), nove));
        }
        (Valor::Array(itens), _) => em(itens, acao, indice, nove),
        (Valor::Simples(..), _) => unreachable!(),
    }
}

/// Sem os espaços do fim, que não se distinguem dos que vêm depois de um comentário `//`.
fn comentarios(conteudo: &Conteudo) -> Vec<String> {
    let trechos = conteudo.estrutura().comentarios().iter();
    let mut escritos: Vec<_> =
        trechos.map(|trecho| conteudo.texto()[trecho.intervalo()].trim_end().to_owned()).collect();
    escritos.sort();
    escritos
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(2048) })]

    /// A edição faz só o que foi pedido: os outros valores, a ordem e os comentários ficam, e cada
    /// item é reconhecido na versão nova.
    #[test]
    fn a_edicao_so_muda_o_que_foi_pedido(
        mut modelo in valor(),
        separadores in prop::collection::vec(separador(), 1..40),
        virgulas_finais in prop::collection::vec(any::<bool>(), 1..10),
        alvo in any::<Index>(),
        acao in prop::sample::select(vec![
            Acao::TrocarValor, Acao::Renomear, Acao::InserirAntes, Acao::InserirDepois,
            Acao::InserirNoFim, Acao::Trocar(1), Acao::Trocar(2), Acao::Trocar(3), Acao::Apagar,
        ]),
    ) {
        let (texto, _) = escrever(&modelo, &separadores, &virgulas_finais);
        let antes = ler(&texto);
        let estrutura = antes.estrutura();
        let item = alvo.index(estrutura.quantos_itens());
        let aberto = match acao {
            Acao::InserirNoFim => Some(item),
            _ => estrutura.pai(item),
        };
        let chave = aberto
            .filter(|&aberto| antes.item(aberto).tipo == Tipo::Objeto)
            .map(|_| "nova chave");
        let mut onde = None;
        let mut colocar = |lugar| {
            let insercao = inserir(&antes, lugar, chave, "9").ok()?;
            onde = Some(insercao.valor);
            Some(insercao.troca)
        };
        let troca = match acao {
            Acao::TrocarValor => trocar_valor(&antes, item, "7").ok(),
            Acao::Renomear => renomear(&antes, item, "nova chave").ok(),
            Acao::InserirAntes => colocar(Lugar::Antes(item)),
            Acao::InserirDepois => colocar(Lugar::Depois(item)),
            Acao::InserirNoFim => colocar(Lugar::NoFim(item)),
            Acao::Trocar(passo) => aberto.and_then(|aberto| {
                let irmaos: Vec<_> = estrutura.filhos(aberto).collect();
                let indice = irmaos.iter().position(|&irmao| irmao == item)?;
                trocar_de_lugar(&antes, item, irmaos[(indice + passo) % irmaos.len()])
            }),
            Acao::Apagar => apagar(&antes, item),
        };
        // Nem toda ação serve para todo item.
        let Some(troca) = troca else { return Ok(()) };
        let novo = aplicar(&texto, &troca);
        let depois = ler(&novo);

        if let Acao::TrocarValor = acao {
            let Some(Valor::Simples(tipo, escrito)) = no_modelo(&mut modelo, &mut item.clone())
            else { panic!("o item {item} não é simples") };
            *escrito = if *tipo == Tipo::Texto { "\"7\"" } else { "7" }.to_owned();
        } else {
            let aberto = aberto.unwrap();
            let indice = estrutura.filhos(aberto).position(|filho| filho == item).unwrap_or(0);
            agir(no_modelo(&mut modelo, &mut aberto.clone()).unwrap(), acao, indice);
        }
        let raiz = depois.estrutura().raiz().unwrap();
        prop_assert_eq!(&reconstruir(&novo, depois.estrutura(), raiz), &modelo, "{:?}", novo);

        if let Some(onde) = onde {
            let novo = depois.estrutura().item_em(onde).unwrap();
            prop_assert_eq!(depois.valor(novo), "9");
            prop_assert_eq!(origem(novo, &antes, &depois, &[troca.mudanca()]), None);
        }

        let (dos_antigos, dos_novos) = (comentarios(&antes), comentarios(&depois));
        if let Acao::Apagar = acao {
            prop_assert!(
                dos_novos.iter().all(|comentario| dos_antigos.contains(comentario)),
                "{texto:?} virou {novo:?}"
            );
        } else {
            prop_assert_eq!(dos_antigos, dos_novos, "{:?}", novo);
        }

        let mudanca = [troca.mudanca()];
        let apagado = |outro| {
            matches!(acao, Acao::Apagar) && {
                let trecho = antes.item(item).valor.intervalo();
                trecho.contains(&antes.item(outro).valor.intervalo().start)
            }
        };
        for outro in 0..estrutura.quantos_itens() {
            let achado = acompanhar(outro, &antes, &depois, &mudanca);
            prop_assert_eq!(achado.is_none(), apagado(outro), "item {} de {:?}", outro, texto);
            let Some(achado) = achado else { continue };
            prop_assert_eq!(origem(achado, &antes, &depois, &mudanca), Some(outro));
            let trecho = antes.item(outro).valor.intervalo();
            let mudou = trecho.start < troca.trecho.end && troca.trecho.start < trecho.end;
            if !mudou {
                prop_assert_eq!(antes.valor(outro), depois.valor(achado));
            }
            if outro != item || !matches!(acao, Acao::Renomear) {
                prop_assert!(antes.chave(outro).eq(depois.chave(achado)));
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(1024) })]

    /// Apagar vários de uma vez é o mesmo que apagar um por um, e os outros são reconhecidos.
    #[test]
    fn apagar_varios_equivale_a_apagar_um_por_um(
        modelo in valor(),
        separadores in prop::collection::vec(separador(), 1..40),
        virgulas_finais in prop::collection::vec(any::<bool>(), 1..10),
        alvos in prop::collection::vec(any::<Index>(), 1..5),
    ) {
        let (texto, _) = escrever(&modelo, &separadores, &virgulas_finais);
        let antes = ler(&texto);
        let quantos = antes.estrutura().quantos_itens();
        prop_assume!(quantos > 1);
        let mut itens: Vec<_> = alvos.iter().map(|alvo| 1 + alvo.index(quantos - 1)).collect();
        let troca = apagar_varios(&antes, &itens).unwrap();
        let novo = aplicar(&texto, &troca);

        itens.sort_unstable();
        itens.dedup();
        let saiu = |item: usize| itens.iter().any(|&fora| {
            fora == item || antes.estrutura().dentro(fora).contains(&item)
        });
        // Só os externos: apagar antes o que está dentro de um deles muda as linhas em volta, de onde
        // vem o estilo do fim de linha.
        let dentro_de_outro =
            |item: usize| itens.iter().any(|&fora| antes.estrutura().dentro(fora).contains(&item) && fora != item);
        let mut esperado = texto.clone();
        for &item in itens.iter().rev().filter(|&&item| !dentro_de_outro(item)) {
            esperado = aplicar(&esperado, &apagar(&ler(&esperado), item).unwrap());
        }
        prop_assert_eq!(&novo, &esperado);

        let depois = ler(&novo);
        let mudanca = [troca.mudanca()];
        for item in 0..quantos {
            let achado = acompanhar(item, &antes, &depois, &mudanca);
            prop_assert_eq!(achado.is_none(), saiu(item), "item {} de {:?}", item, texto);
            if let Some(achado) = achado {
                prop_assert_eq!(origem(achado, &antes, &depois, &mudanca), Some(item));
                prop_assert_eq!(depois.item(achado).tipo, antes.item(item).tipo);
            }
        }
    }

    /// Entre objeto e array ficam os valores, a ordem, os comentários e a identidade dos itens.
    #[test]
    fn objeto_e_array_trocam_de_tipo_sem_perder_valores(
        mut modelo in valor(),
        separadores in prop::collection::vec(separador(), 1..40),
        virgulas_finais in prop::collection::vec(any::<bool>(), 1..10),
        alvo in any::<Index>(),
    ) {
        let (texto, _) = escrever(&modelo, &separadores, &virgulas_finais);
        let antes = ler(&texto);
        let itens = 0..antes.estrutura().quantos_itens();
        let abertos: Vec<usize> = itens
            .clone()
            .filter(|&item| matches!(antes.item(item).tipo, Tipo::Objeto | Tipo::Array))
            .collect();
        prop_assume!(!abertos.is_empty());
        let item = *alvo.get(&abertos);
        let aberto = no_modelo(&mut modelo, &mut item.clone()).unwrap();
        let (tipo, convertido) = match aberto {
            Valor::Objeto(campos) => {
                (Tipo::Array, Valor::Array(campos.iter().map(|(_, valor)| valor.clone()).collect()))
            }
            Valor::Array(itens) => {
                let chaves = (0..itens.len()).map(|indice| format!("\"{indice}\""));
                (Tipo::Objeto, Valor::Objeto(chaves.zip(itens.iter().cloned()).collect()))
            }
            Valor::Simples(..) => unreachable!(),
        };
        *aberto = convertido;

        let troca = trocar_tipo(&antes, item, tipo).unwrap().troca;
        let novo = aplicar(&texto, &troca);
        let depois = ler(&novo);
        prop_assert_eq!(&reconstruir(&novo, depois.estrutura(), 0), &modelo, "{:?}", novo);
        prop_assert_eq!(comentarios(&antes), comentarios(&depois), "{:?}", novo);
        let mudanca = [troca.mudanca()];
        for outro in itens {
            prop_assert_eq!(acompanhar(outro, &antes, &depois, &mudanca), Some(outro));
            prop_assert_eq!(origem(outro, &antes, &depois, &mudanca), Some(outro));
        }
    }
}

#[test]
fn apagar_varios_copia_o_fim_de_linha_de_fora_do_array() {
    // Sem os itens, o comentário precisa de uma linha nova, e o único `\n` está fora do array.
    for (texto, esperado) in [
        ("{\"a\": 0,\r\n\"b\":\r[1, //c\r2, 3]}", "{\"a\": 0,\r\n\"b\":\r[1 //c\r\n]}"),
        ("{\"b\": [1, //c\r2, 3],\r\n\"a\": 0}", "{\"b\": [1 //c\r\n],\r\n\"a\": 0}"),
    ] {
        let conteudo = ler(texto);
        let itens = ["2", "3"].map(|valor| achar(texto, valor).1);
        assert_eq!(aplicar(texto, &apagar_varios(&conteudo, &itens).unwrap()), esperado);
    }
}

#[test]
fn a_diferenca_e_so_o_trecho_que_mudou() {
    let trecho = |antigo, novo| {
        let troca = diferenca(antigo, novo).unwrap();
        (troca.trecho, troca.novo)
    };
    assert_eq!(diferenca("[1]", "[1]"), None);
    assert_eq!(trecho("[1, 2, 3]", "[1, 5, 3]"), (4..5, "5".into()));
    // As letras têm o primeiro byte igual, que não pode ser separado do segundo.
    assert_eq!(trecho("[\"é\"]", "[\"è\"]"), (2..4, "è".into()));
    assert_eq!(trecho("1\r\n2", "1\r2"), (1..3, "\r".into()));
}

proptest! {
    #[test]
    fn a_diferenca_leva_de_um_texto_ao_outro(
        antigo in "[aéè😀\r\n]{0,12}",
        novo in "[aéè😀\r\n]{0,12}",
    ) {
        let depois = diferenca(&antigo, &novo).map_or(antigo.clone(), |troca| aplicar(&antigo, &troca));
        prop_assert_eq!(depois, novo);
    }
}
