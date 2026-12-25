//! Edição do Documento por troca de trechos, por exemplos e por propriedades.

mod comum;

use comum::{Valor, escrever, reconstruir, separador, valor};
use openjsoneditor_core::{
    analise::Tipo,
    conteudo::{Conteudo, acompanhar, origem},
    edicao::{
        Lugar, Perda, Recusa, Troca, apagar, diferenca, inserir, mover_para_baixo, mover_para_cima,
        renomear, trocar_tipo, trocar_valor,
    },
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
    aplicar(texto, &inserir(&conteudo, lugar(item), chave, "9").unwrap())
}

fn descer(texto: &str, valor: &str) -> String {
    let (conteudo, item) = achar(texto, valor);
    aplicar(texto, &mover_para_baixo(&conteudo, item).unwrap())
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
        assert_eq!(descer(texto, valor), esperado, "{texto:?}");
    }
    let (conteudo, item) = achar("[1, 2]", "1");
    assert_eq!(mover_para_cima(&conteudo, item), None);
    let (conteudo, item) = achar("[1, 2]", "2");
    assert_eq!(mover_para_baixo(&conteudo, item), None);
    let troca = mover_para_cima(&conteudo, item).unwrap();
    assert_eq!(aplicar("[1, 2]", &troca), "[2, 1]");
}

#[derive(Clone, Copy, Debug)]
enum Acao {
    TrocarValor,
    Renomear,
    InserirAntes,
    InserirDepois,
    InserirNoFim,
    Descer,
    Subir,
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
            Acao::Descer => itens.swap(indice, indice + 1),
            Acao::Subir => itens.swap(indice, indice - 1),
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
            Acao::InserirNoFim, Acao::Descer, Acao::Subir, Acao::Apagar,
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
        let troca = match acao {
            Acao::TrocarValor => trocar_valor(&antes, item, "7").ok(),
            Acao::Renomear => renomear(&antes, item, "nova chave").ok(),
            Acao::InserirAntes => inserir(&antes, Lugar::Antes(item), chave, "9").ok(),
            Acao::InserirDepois => inserir(&antes, Lugar::Depois(item), chave, "9").ok(),
            Acao::InserirNoFim => inserir(&antes, Lugar::NoFim(item), chave, "9").ok(),
            Acao::Descer => mover_para_baixo(&antes, item),
            Acao::Subir => mover_para_cima(&antes, item),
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
