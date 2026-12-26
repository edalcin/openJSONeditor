//! Exportação do Diagrama em SVG e PNG.

#[allow(dead_code, reason = "só usa parte dos geradores")]
mod comum;

use comum::{escrever, separador, valor};
use openjsoneditor_core::{
    conteudo::Conteudo,
    exportacao::{Cores, Exportacao, Falha, LADO_MAXIMO, PIXELS_MAXIMOS, escala_possivel},
    layout::{Contagem, Diagrama, Rotulos},
    projecao::{Cores as CoresPorChave, Dobras, Projecao},
};
use proptest::prelude::*;
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{self, roxmltree::Document},
};
use std::{
    collections::BTreeSet,
    sync::{Arc, atomic::AtomicBool},
};

static NUNCA: AtomicBool = AtomicBool::new(false);
const FUNDO: [u8; 3] = [250, 251, 252];

fn com_dobras(texto: &str, dobrar: impl FnOnce(&Conteudo, &mut Dobras)) -> Diagrama {
    let conteudo = Arc::new(Conteudo::analisar(texto.to_owned(), &NUNCA).expect("Texto sem Erro"));
    let mut dobras = Dobras::default();
    dobrar(&conteudo, &mut dobras);
    let projecao =
        Projecao::nova(conteudo, &dobras, &mut CoresPorChave::default(), &NUNCA).unwrap();
    let contagem = |texto: &str| Contagem { um: texto.into(), varios: texto.into() };
    let rotulos = Rotulos {
        documento: "doc.json".into(),
        documento_vazio: "vazio".into(),
        chaves: contagem("{{n}}"),
        itens: contagem("[{n}]"),
        mais_campos: contagem("mais {n} campos"),
        mais_itens: contagem("mais {n} itens"),
        campos_ocultos: contagem("{n} ocultos"),
    };
    Diagrama::novo(projecao, rotulos, &NUNCA).unwrap()
}

fn diagrama(texto: &str) -> Diagrama {
    com_dobras(texto, |_, _| {})
}

fn cores() -> Cores {
    let [r, g, b] = FUNDO.map(|canal| f32::from(canal) / 255.);
    let escura = [0.1, 0.2, 0.3, 1.];
    let clara = [0.8, 0.9, 1., 1.];
    Cores {
        fundo: [r, g, b, 1.],
        chave: escura,
        texto: escura,
        numero: escura,
        booleano: escura,
        nulo: escura,
        resumo: escura,
        esmaecido: escura,
        destaque: escura,
        fundo_do_no: [1.; 4],
        borda_do_no: escura,
        conexao: escura,
        texto_do_cabecalho: escura,
        cabecalho_da_raiz: clara,
        cabecalhos: [clara; 8],
    }
}

fn exportar<T>(
    diagrama: &Diagrama,
    transparente: bool,
    pedir: impl FnOnce(Exportacao) -> Result<T, Falha>,
) -> T {
    pedir(Exportacao { diagrama, cores: &cores(), transparente, cancelar: &NUNCA }).unwrap()
}

fn svg(diagrama: &Diagrama) -> String {
    String::from_utf8(exportar(diagrama, false, |e| e.svg(|_| {}))).unwrap()
}

/// Largura, altura, canais por pixel e os bytes.
fn ler_png(bytes: &[u8]) -> (u32, u32, usize, Vec<u8>) {
    let mut leitor = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
    let mut pixels = vec![0; leitor.output_buffer_size().unwrap()];
    let quadro = leitor.next_frame(&mut pixels).unwrap();
    (quadro.width, quadro.height, quadro.color_type.samples(), pixels)
}

fn textos(svg: &str) -> Vec<String> {
    let documento = Document::parse(svg).unwrap();
    let textos = documento.descendants().filter(|no| no.has_tag_name("text"));
    let inteiro = |no: usvg::roxmltree::Node| {
        no.descendants().filter(|no| no.is_text()).filter_map(|no| no.text()).collect()
    };
    textos.map(inteiro).collect()
}

#[test]
fn o_svg_traz_o_texto_de_todos_os_nos() {
    let diagrama = diagrama(r#"{"nome": "Ana  Maria", "tags": ["a"], "itens": [{"id": 1}]}"#);
    let esperados = [
        "doc.json",
        "nome",
        "Ana  Maria",
        "tags",
        "[1]",
        "itens",
        "[1]",
        "tags",
        "0",
        "a",
        "itens[0]",
        "id",
        "1",
    ];
    assert_eq!(textos(&svg(&diagrama)), esperados);
}

#[test]
fn caracteres_especiais_geram_svg_valido() {
    let texto = r#"{"<a & \"b\">": "x < y && z > \"w\" ]]>", "controle\u0000": "\u0001\u001f\u007f\ufffe\uffff|"}"#;
    let textos = textos(&svg(&diagrama(texto)));
    assert_eq!(textos[1], r#"<a & "b">"#);
    assert_eq!(textos[2], r#"x < y && z > "w" ]]>"#);
    assert_eq!(textos[3], "controle ");
    assert_eq!(textos[4], "   \u{fffd}\u{fffd}|");
}

#[test]
fn so_o_que_falta_na_consolas_troca_de_fonte() {
    let svg = svg(&diagrama(r#"["ação 漢字 …", "אב abc"]"#));
    let documento = Document::parse(&svg).unwrap();
    let trechos = documento.descendants().filter(|no| no.has_tag_name("tspan"));
    let trechos: Vec<_> = trechos.map(|no| no.text().unwrap()).collect();
    assert_eq!(trechos, ["ação ", "漢字", " …"]);
}

#[test]
fn recolhidos_e_lotes_saem_como_estao() {
    let itens: Vec<String> = (0..150).map(|n| format!(r#"{{"id": {n}}}"#)).collect();
    let texto =
        format!(r#"{{"dobrado": {{"segredo": 1}}, "itens": [{}], "senha": 1}}"#, itens.join(","));
    let diagrama = com_dobras(&texto, |conteudo, dobras| {
        let raiz = conteudo.estrutura().raiz().unwrap();
        dobras.alternar(conteudo.estrutura().filhos(raiz).next().unwrap());
        dobras.ocultar(BTreeSet::from(["senha".to_owned()]).into());
    });
    let textos = textos(&svg(&diagrama));
    let tem = |texto: &str| textos.iter().any(|outro| outro == texto);
    assert!(tem("dobrado") && !tem("segredo"));
    assert!(tem("itens[99]") && !tem("itens[100]") && tem("mais 50 itens"));
    assert!(!tem("senha") && tem("1 ocultos"));
}

/// Um Diagrama mais alto que uma faixa do PNG, com Conexões, cores e fontes substitutas.
fn alto() -> Diagrama {
    let itens: Vec<String> = (0..12)
        .map(|n| format!(r##"{{"id": {n}, "cor": "#ff8800", "texto": "ação 漢字 ✓"}}"##))
        .collect();
    diagrama(&format!(r#"{{"itens": [{}], "fim": null}}"#, itens.join(",")))
}

#[test]
fn o_png_tem_o_mesmo_desenho_do_svg() {
    let diagrama = alto();
    let mut opcoes = usvg::Options::default();
    opcoes.fontdb_mut().load_system_fonts();
    let arvore = usvg::Tree::from_str(&svg(&diagrama), &opcoes).unwrap();
    let mut inteiro =
        Pixmap::new(2 * arvore.size().width() as u32, 2 * arvore.size().height() as u32).unwrap();
    resvg::render(&arvore, Transform::from_scale(2., 2.), &mut inteiro.as_mut());

    let (largura, altura, canais, pixels) =
        ler_png(&exportar(&diagrama, false, |e| e.png(2, |_| {})));
    assert_eq!((largura, altura, canais), (inteiro.width(), inteiro.height(), 3));
    let diferentes = pixels
        .chunks(3)
        .zip(inteiro.pixels())
        .filter(|(a, b)| {
            let b = [b.red(), b.green(), b.blue()];
            a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 24)
        })
        .count();
    // As fontes substitutas podem ser outras: elas ocupam menos de 1% da imagem.
    assert!(diferentes * 100 < pixels.len() / 3, "{diferentes} pixels diferentes");
}

#[test]
fn o_fundo_so_some_se_for_pedido() {
    let diagrama = alto();
    let (.., pixels) = ler_png(&exportar(&diagrama, false, |e| e.png(1, |_| {})));
    assert_eq!(pixels[..3], FUNDO);
    let (.., canais, pixels) = ler_png(&exportar(&diagrama, true, |e| e.png(1, |_| {})));
    assert_eq!((canais, &pixels[..4]), (4, [0; 4].as_slice()));
    assert!(pixels.chunks(4).any(|pixel| pixel[3] == 255));
}

#[test]
fn a_escala_baixa_ate_caber() {
    assert_eq!(escala_possivel(&alto(), 3), Some(3));
    assert_eq!(escala_possivel(&alto(), 2), Some(2));

    // Cada Campo tem uma linha: a altura cresce com eles, em Nós de 100.
    let com_nos = |quantos: usize| {
        let campos: Vec<String> = (0..100).map(|n| format!(r#""c{n}": 1"#)).collect();
        let no = format!("{{{}}}", campos.join(","));
        let nos: Vec<String> = (0..quantos).map(|n| format!(r#""n{n}": {no}"#)).collect();
        diagrama(&format!("{{{}}}", nos.join(",")))
    };
    let mut anteriores = 3;
    let mut vistas = Vec::new();
    for quantos in [2, 6, 10, 20] {
        let diagrama = com_nos(quantos);
        let escala = escala_possivel(&diagrama, 3);
        let cabe = |escala: u8| {
            let (l, a) = (diagrama.largura() + 60., diagrama.altura() + 60.);
            let (l, a) =
                ((l.ceil() as u64) * u64::from(escala), (a.ceil() as u64) * u64::from(escala));
            l.max(a) <= u64::from(LADO_MAXIMO) && l * a <= PIXELS_MAXIMOS
        };
        let atual = escala.unwrap_or(0);
        assert!(atual == 0 || cabe(atual), "{quantos}");
        assert!(atual == 3 || !cabe(atual + 1), "{quantos}");
        assert!(atual <= anteriores);
        anteriores = atual;
        vistas.push(escala);
    }
    assert_eq!((vistas[0], vistas[3]), (Some(3), None));
}

#[test]
fn cancelar_interrompe_no_meio() {
    let diagrama = alto();
    let cancelar = AtomicBool::new(false);
    let cores = cores();
    let exportacao =
        Exportacao { diagrama: &diagrama, cores: &cores, transparente: false, cancelar: &cancelar };
    let mut andamentos = Vec::new();
    let png = exportacao.png(3, |porcento| {
        andamentos.push(porcento);
        cancelar.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    assert_eq!(png, Err(Falha::Cancelada));
    assert_eq!(andamentos.len(), 1);
    assert_eq!(exportacao.svg(|_| {}), Err(Falha::Cancelada));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, ..ProptestConfig::default() })]

    #[test]
    fn todo_documento_gera_svg_valido(
        valor in valor(),
        separadores in prop::collection::vec(separador(), 1..20),
    ) {
        let (texto, _) = escrever(&valor, &separadores, &[false]);
        let diagrama = diagrama(&texto);
        let svg = svg(&diagrama);
        let documento = Document::parse(&svg).unwrap();
        // Nenhum texto passa da borda direita da imagem.
        let numero = |no: &usvg::roxmltree::Node, nome| {
            no.attribute(nome).unwrap().parse::<f64>().unwrap()
        };
        for no in documento.descendants().filter(|no| no.has_attribute("textLength")) {
            let direita = numero(&no, "x") + numero(&no, "textLength");
            prop_assert!(direita <= diagrama.largura() + 0.01);
        }
    }
}
