//! PNG desenhado a partir do SVG.
//!
//! A imagem é feita em faixas, cada uma com o SVG do que aparece nela. Assim, a memória não cresce
//! com a altura, e dá para informar o andamento e cancelar entre duas faixas.

use super::{BORDA, Exportacao, Falha, por_mudanca, tamanho};
use crate::layout::Retangulo;
use png::{BitDepth, ColorType, Encoder};
use resvg::{
    render,
    tiny_skia::{Color, Pixmap, Transform},
    usvg::{FontResolver, Options, Tree, fontdb::Database},
};
use std::{
    collections::HashMap,
    io::Write as _,
    sync::{Arc, Mutex, PoisonError},
};

/// Altura de cada faixa, em pixels.
const FAIXA: u32 = 256;
/// Quanto do Diagrama entra além da faixa, para as linhas da borda saírem inteiras.
const FOLGA: f64 = 4.;

/// Fontes do Windows para o que a Consolas não tem. São procuradas antes das demais.
const SUBSTITUTAS: [&str; 7] = [
    "Segoe UI",
    "Segoe UI Emoji",
    "Segoe UI Symbol",
    "Microsoft YaHei",
    "Yu Gothic",
    "Malgun Gothic",
    "Nirmala UI",
];

impl Exportacao<'_> {
    pub(super) fn em_faixas(
        &self,
        escala: u8,
        andamento: impl FnMut(u8),
    ) -> Result<Vec<u8>, Falha> {
        let (largura, altura) = tamanho(self.diagrama);
        let (largura_em_pixels, altura_em_pixels) =
            ((largura * f64::from(escala)) as u32, (altura * f64::from(escala)) as u32);
        let opcoes = opcoes();
        let mut andamento = por_mudanca(andamento);

        let mut arquivo = Vec::new();
        let mut png = Encoder::new(&mut arquivo, largura_em_pixels, altura_em_pixels);
        png.set_color(if self.transparente { ColorType::Rgba } else { ColorType::Rgb });
        png.set_depth(BitDepth::Eight);
        let mut png = png.write_header().map_err(|_| Falha::Desenho)?;
        let mut linhas = png.stream_writer().map_err(|_| Falha::Desenho)?;

        let mut bytes = Vec::new();
        for topo in (0..altura_em_pixels).step_by(FAIXA as usize) {
            self.conferir()?;
            andamento(topo as usize, altura_em_pixels as usize);
            let altura_da_faixa = FAIXA.min(altura_em_pixels - topo);
            let area = Retangulo {
                x: -BORDA,
                y: f64::from(topo) / f64::from(escala) - BORDA - FOLGA,
                largura,
                altura: f64::from(altura_da_faixa) / f64::from(escala) + 2. * FOLGA,
            };
            let svg = self.escrever(area, |_| {})?;
            let arvore = Tree::from_str(&svg, &opcoes).map_err(|_| Falha::Desenho)?;
            let mut faixa =
                Pixmap::new(largura_em_pixels, altura_da_faixa).ok_or(Falha::Desenho)?;
            if !self.transparente {
                let [r, g, b, _] = self.cores.fundo.map(|canal| canal.clamp(0., 1.));
                faixa.fill(Color::from_rgba(r, g, b, 1.).ok_or(Falha::Desenho)?);
            }
            let escala = f32::from(escala);
            let posicao = Transform::from_row(escala, 0., 0., escala, 0., -(topo as f32));
            render(&arvore, posicao, &mut faixa.as_mut());

            bytes.clear();
            for pixel in faixa.pixels() {
                let cor = pixel.demultiply();
                bytes.extend([cor.red(), cor.green(), cor.blue()]);
                if self.transparente {
                    bytes.push(cor.alpha());
                }
            }
            linhas.write_all(&bytes).map_err(|_| Falha::Desenho)?;
        }
        linhas.finish().map_err(|_| Falha::Desenho)?;
        png.finish().map_err(|_| Falha::Desenho)?;
        Ok(arquivo)
    }
}

/// Com as fontes instaladas no Windows.
fn opcoes() -> Options<'static> {
    let mut fontes = Database::new();
    fontes.load_system_fonts();
    let mut preferidas = fontes.clone();
    let demais: Vec<_> = fontes
        .faces()
        .filter(|fonte| {
            // A escolha da substituta parte da própria Consolas.
            let aceita = |nome: &str| nome == "Consolas" || SUBSTITUTAS.contains(&nome);
            !fonte.families.iter().any(|(nome, _)| aceita(nome))
        })
        .map(|fonte| fonte.id)
        .collect();
    for fonte in demais {
        preferidas.remove_face(fonte);
    }

    // Cada procura abre os arquivos de fonte um a um, e por isso o resultado é guardado.
    let achadas = Mutex::new(HashMap::new());
    let procurar = FontResolver::default_fallback_selector();
    let preferidas = Arc::new(preferidas);
    Options {
        fontdb: Arc::new(fontes),
        font_resolver: FontResolver {
            select_fallback: Box::new(move |caractere, usadas, todas| {
                let mut achadas = achadas.lock().unwrap_or_else(PoisonError::into_inner);
                let achada = *achadas.entry(caractere).or_insert_with(|| {
                    procurar(caractere, usadas, &mut preferidas.clone())
                        .or_else(|| procurar(caractere, usadas, todas))
                });
                achada.filter(|fonte| !usadas.contains(fonte))
            }),
            ..FontResolver::default()
        },
        ..Options::default()
    }
}
