//! Desenho da parte visível do Diagrama.

use super::diagrama::Vista;
use crate::tema::CoresDoDiagrama;
use gpui_kit::*;
use openjsoneditor_core::{
    busca::Resultados,
    layout::{
        ALTURA_DA_LINHA, ALTURA_DO_CABECALHO, AMOSTRA, BOTAO, Conexao, Diagrama,
        ESPESSURA_DA_CONEXAO, Estilo, FONTE, MARGEM, RAIO_DA_AMOSTRA, RAIO_DO_NO, Retangulo, Traco,
    },
    projecao::{Linha, TipoDeNo},
    selecao::Alvo,
};
use std::sync::Arc;

const FAMILIA: &str = "Consolas";
/// Abaixo destes zooms somem o texto e, depois, as Conexões.
pub(super) const ZOOM_DO_TEXTO: f64 = 0.35;
const ZOOM_DAS_CONEXOES: f64 = 0.2;
/// Quanto se vê dos ramos sem relação com a Seleção.
const OPACIDADE_DO_ESMAECIDO: f32 = 0.35;
/// Etiqueta com quantos resultados uma linha esconde.
const FONTE_DA_ETIQUETA: f64 = 11.;
const ALTURA_DA_ETIQUETA: f64 = 16.;
const MARGEM_DA_ETIQUETA: f64 = 5.;
/// Na borda esquerda de um Campo que a busca achou.
const FAIXA_DO_ACHADO: f64 = 4.;
/// Menor lado da marca de um resultado visto de longe.
const MENOR_MARCA: Pixels = px(2.);

/// O que se destaca no Diagrama.
#[derive(Default)]
pub(super) struct Destaques {
    /// Nós e linhas selecionados.
    pub selecao: Vec<(usize, Option<usize>)>,
    /// Para cada Nó, se ele fica nítido. Ausente se nenhum esmaece.
    pub relacionados: Option<Vec<bool>>,
    /// Campo com o cursor do Texto.
    pub marca: Option<usize>,
    /// O que a busca achou.
    pub resultados: Arc<Resultados>,
}

pub(super) struct Desenho<'a> {
    pub diagrama: &'a Diagrama,
    pub vista: Vista,
    pub area: Bounds<Pixels>,
    pub cores: CoresDoDiagrama,
    pub destaques: &'a Destaques,
}

impl Desenho<'_> {
    pub fn pintar(&self, window: &mut Window, cx: &mut App) {
        window.with_content_mask(Some(ContentMask { bounds: self.area }), |window| {
            let visivel = self.vista.visivel(self.area);
            if self.vista.zoom >= ZOOM_DAS_CONEXOES {
                for conexao in self.diagrama.conexoes() {
                    self.conexao(conexao, visivel, window);
                }
            }
            for no in self.diagrama.nos_em(visivel) {
                self.no(no, visivel, window, cx);
            }
            if self.destaques.resultados.alvos().is_empty() {
                return;
            }
            for no in self.diagrama.nos_em(visivel) {
                if self.vista.zoom >= ZOOM_DO_TEXTO {
                    self.etiquetas(no, visivel, window, cx);
                } else {
                    self.marcas(no, window);
                }
            }
        });
    }

    fn conexao(&self, conexao: &Conexao, visivel: Retangulo, window: &mut Window) {
        let mut tracar = |conexao: &Conexao, cor: Hsla| {
            self.diagrama.tracar(conexao, visivel, |traco| self.traco(traco, cor, window));
        };
        let cor = self.cores.conexao;
        let Some(relacionados) = &self.destaques.relacionados else { return tracar(conexao, cor) };
        // Os Nós relacionados do mesmo Campo são todos ou um só.
        let inicio = conexao.filhos.start;
        let nitidos = &relacionados[conexao.filhos.clone()];
        let Some(primeiro) = nitidos.iter().position(|&nitido| nitido) else {
            return tracar(conexao, cor.opacity(OPACIDADE_DO_ESMAECIDO));
        };
        let quantos = nitidos[primeiro..].iter().take_while(|&&nitido| nitido).count();
        if quantos < nitidos.len() {
            tracar(conexao, cor.opacity(OPACIDADE_DO_ESMAECIDO));
        }
        tracar(&conexao.ate(inicio + primeiro..inicio + primeiro + quantos), cor);
    }

    /// Mostra, à direita de cada linha, quantos resultados ela esconde.
    fn etiquetas(&self, no: usize, visivel: Retangulo, window: &mut Window, cx: &mut App) {
        let projecao = self.diagrama.projecao();
        for campo in projecao.nos()[no].campos.clone() {
            let linha = self.diagrama.linha_do_campo(no, campo);
            if linha.y > visivel.baixo() {
                break;
            }
            let resultados = &self.destaques.resultados;
            let escondidos = projecao.escondidos(campo).into_iter();
            let quantos: usize = escondidos.map(|itens| resultados.quantos_em(itens)).sum();
            if quantos == 0 || linha.baixo() < visivel.y {
                continue;
            }
            let fonte = Font { weight: FontWeight::BOLD, ..font(FAMILIA) };
            let cor = self.cores.fundo_do_no;
            let texto = self.formar(quantos.to_string(), FONTE_DA_ETIQUETA, cor, fonte, window);
            let origem = self.ponto((
                linha.direita() + MARGEM_DA_ETIQUETA,
                linha.y + (ALTURA_DA_LINHA - ALTURA_DA_ETIQUETA) / 2.,
            ));
            let margem = self.medida(MARGEM_DA_ETIQUETA);
            let altura = self.medida(ALTURA_DA_ETIQUETA);
            let caixa = Bounds::new(origem, size(texto.width() + margem * 2., altura));
            window.paint_quad(fill(caixa, self.cores.achado).corner_radii(altura / 2.));
            let origem = origem + point(margem, px(0.));
            let _ = texto.paint(origem, altura, TextAlign::Left, None, window, cx);
        }
    }

    /// De longe, sem o texto, marca só onde estão os resultados.
    fn marcas(&self, no: usize, window: &mut Window) {
        let dados = &self.diagrama.projecao().nos()[no];
        for campo in dados.campos.clone().filter(|&campo| self.campo_achado(campo)) {
            let Retangulo { x, y, largura, altura } = self.diagrama.linha_do_campo(no, campo);
            let mut marca = self.caixa(x, y, largura, altura);
            marca.size = marca.size.max(&size(MENOR_MARCA, MENOR_MARCA));
            let selecionado = self.destaques.selecao.contains(&(no, Some(campo)));
            let cor = if selecionado { self.cores.destaque } else { self.cores.achado };
            window.paint_quad(fill(marca, cor));
        }
    }

    fn campo_achado(&self, campo: usize) -> bool {
        match self.diagrama.projecao().campos()[campo].linha {
            Linha::Valor { item, .. } => self.achou(Alvo::Campo(item)),
            _ => false,
        }
    }

    fn achou(&self, alvo: Alvo) -> bool {
        let resultados = &self.destaques.resultados;
        resultados.posicao(alvo.item()).is_some_and(|posicao| resultados.alvos()[posicao] == alvo)
    }

    fn medida(&self, valor: f64) -> Pixels {
        px((valor * self.vista.zoom) as f32)
    }

    fn ponto(&self, (x, y): (f64, f64)) -> Point<Pixels> {
        self.area.origin + point(self.medida(x - self.vista.x), self.medida(y - self.vista.y))
    }

    fn caixa(&self, x: f64, y: f64, largura: f64, altura: f64) -> Bounds<Pixels> {
        Bounds::new(self.ponto((x, y)), size(self.medida(largura), self.medida(altura)))
    }

    fn traco(&self, traco: Traco, cor: Hsla, window: &mut Window) {
        // Alinhada aos pixels da tela, para todas as linhas terem a mesma espessura.
        let espessura = window.pixel_snap(self.medida(ESPESSURA_DA_CONEXAO)).max(px(1.));
        match traco {
            Traco::Reta { de, ate } => {
                let (de, ate) = (self.ponto(de), self.ponto(ate));
                let mut reta = Bounds::from_corners(
                    point(de.x.min(ate.x), de.y.min(ate.y)),
                    point(de.x.max(ate.x), de.y.max(ate.y)),
                );
                if de.y == ate.y {
                    reta.origin.y = window.pixel_snap(de.y - espessura / 2.);
                    reta.size.height = espessura;
                } else {
                    reta.origin.x = window.pixel_snap(de.x - espessura / 2.);
                    reta.size.width = espessura;
                }
                window.paint_quad(fill(reta, cor));
            }
            Traco::Canto { de, canto, ate } => {
                let mut curva = PathBuilder::stroke(espessura);
                curva.move_to(self.ponto(de));
                curva.curve_to(self.ponto(ate), self.ponto(canto));
                if let Ok(curva) = curva.build() {
                    window.paint_path(curva, cor);
                }
            }
        }
    }

    fn no(&self, no: usize, visivel: Retangulo, window: &mut Window, cx: &mut App) {
        let dados = &self.diagrama.projecao().nos()[no];
        let Retangulo { x, y, largura, altura } = self.diagrama.caixa(no);
        let limites = self.caixa(x, y, largura, altura);
        let raio = self.medida(RAIO_DO_NO);
        let cores = &self.cores;
        let (fundo, cor_da_borda, borda) = match dados.tipo {
            TipoDeNo::Mais => (cores.cabecalho(None), cores.conexao, BorderStyle::Dashed),
            _ => (cores.fundo_do_no, cores.borda_do_no, BorderStyle::Solid),
        };
        window.paint_quad(quad(limites, raio, fundo, px(0.), transparent_black(), borda));
        let com_texto = self.vista.zoom >= ZOOM_DO_TEXTO;
        // O texto de fontes substitutas pode ser mais largo que o previsto.
        window.with_content_mask(Some(ContentMask { bounds: limites }), |window| {
            if dados.tipo != TipoDeNo::Mais {
                let so_cabecalho = dados.campos.is_empty();
                let de_baixo = if so_cabecalho { raio } else { px(0.) };
                let cantos = Corners {
                    top_left: raio,
                    top_right: raio,
                    bottom_left: de_baixo,
                    bottom_right: de_baixo,
                };
                let cabecalho = self.caixa(x, y, largura, ALTURA_DO_CABECALHO);
                let cor = cores.cabecalho(dados.cor);
                window.paint_quad(fill(cabecalho, cor).corner_radii(cantos));
                if com_texto && let Some(nome) = self.diagrama.cabecalho(no) {
                    let topo = y + (ALTURA_DO_CABECALHO - ALTURA_DA_LINHA) / 2.;
                    let negrito = Font { weight: FontWeight::BOLD, ..font(FAMILIA) };
                    let cor = cores.texto_do_cabecalho;
                    self.texto(nome, (x + MARGEM, topo), cor, negrito, window, cx);
                }
            }
            if com_texto {
                for campo in dados.campos.clone() {
                    self.campo(no, campo, visivel, window, cx);
                }
            }
        });
        let selecionado = self.destaques.selecao.contains(&(no, None));
        let achado = dados.item.is_some_and(|item| self.achou(Alvo::No(item)));
        let (espessura, cor_da_borda) = if selecionado {
            (px(2.), cores.destaque)
        } else if achado && dados.tipo != TipoDeNo::Mais {
            (px(2.), cores.achado)
        } else {
            (px(1.), cor_da_borda)
        };
        // Por último, para o cabeçalho não cobrir a borda.
        window.paint_quad(quad(limites, raio, transparent_black(), espessura, cor_da_borda, borda));
        let nitido = self.destaques.relacionados.as_ref().is_none_or(|nitidos| nitidos[no]);
        if !nitido {
            let veu = cores.fundo.opacity(1. - OPACIDADE_DO_ESMAECIDO);
            window.paint_quad(fill(limites, veu).corner_radii(raio));
        }
    }

    fn campo(
        &self,
        no: usize,
        campo: usize,
        visivel: Retangulo,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut y = self.diagrama.topo_do_campo(no, campo);
        if y > visivel.baixo() {
            return;
        }
        let exibido = self.diagrama.exibido(no, campo);
        if y + exibido.valor.len() as f64 * ALTURA_DA_LINHA < visivel.y {
            return;
        }
        let cores = &self.cores;
        let cor = match exibido.estilo {
            Estilo::Texto => cores.texto,
            Estilo::TextoVazio | Estilo::DocumentoVazio => cores.esmaecido,
            Estilo::Numero => cores.numero,
            Estilo::Booleano => cores.booleano,
            Estilo::Nulo => cores.nulo,
            Estilo::Resumo => cores.resumo,
            Estilo::Mais => cores.destaque,
        };
        let achado = self.campo_achado(campo);
        let fundo = if self.destaques.selecao.contains(&(no, Some(campo))) {
            Some(cores.destaque.opacity(0.22))
        } else {
            let marcado = self.destaques.marca == Some(campo);
            if achado {
                Some(cores.fundo_do_achado)
            } else {
                marcado.then(|| cores.destaque.opacity(0.09))
            }
        };
        if let Some(fundo) = fundo {
            let Retangulo { x, y, largura, altura } = self.diagrama.linha_do_campo(no, campo);
            window.paint_quad(fill(self.caixa(x, y, largura, altura), fundo));
            if achado {
                // A faixa distingue o resultado sem depender só da cor do fundo.
                window.paint_quad(fill(self.caixa(x, y, FAIXA_DO_ACHADO, altura), cores.achado));
            }
        }
        if let Some(botao) = self.diagrama.botao(no, campo) {
            let recolhido = self.diagrama.projecao().campos()[campo].recolhido;
            self.botao(botao, recolhido, window);
        }
        let inicio = self.diagrama.caixa(no).x + MARGEM;
        let mut x = inicio;
        if let Some(chave) = exibido.chave {
            self.texto(chave, (inicio, y), cores.chave, font(FAMILIA), window, cx);
            x = self.diagrama.x_dos_valores(no);
        }
        if let Some([r, g, b, a]) = exibido.amostra {
            let topo = y + (ALTURA_DA_LINHA - AMOSTRA) / 2.;
            window.paint_quad(quad(
                self.caixa(x, topo, AMOSTRA, AMOSTRA),
                self.medida(RAIO_DA_AMOSTRA),
                Hsla::from(Rgba { r, g, b, a }),
                px(1.),
                cores.borda_do_no,
                BorderStyle::Solid,
            ));
            x += Diagrama::recuo_da_amostra();
        }
        for linha in exibido.valor {
            self.texto(linha, (x, y), cor, font(FAMILIA), window, cx);
            y += ALTURA_DA_LINHA;
        }
    }

    /// Um "+" no Campo recolhido, e um "−" no expandido.
    fn botao(&self, botao: Retangulo, recolhido: bool, window: &mut Window) {
        let Retangulo { x, y, largura, altura } = botao;
        let cores = &self.cores;
        window.paint_quad(quad(
            self.caixa(x, y, largura, altura),
            self.medida(RAIO_DA_AMOSTRA),
            cores.fundo_do_no,
            px(1.),
            cores.conexao,
            BorderStyle::Solid,
        ));
        let espessura = window.pixel_snap(self.medida(1.5)).max(px(1.));
        let centro = self.ponto((x + BOTAO / 2., y + BOTAO / 2.));
        let metade = self.medida(BOTAO * 0.28);
        let mut barra = |x: Pixels, y: Pixels| {
            let de = point(window.pixel_snap(centro.x - x), window.pixel_snap(centro.y - y));
            window
                .paint_quad(fill(Bounds::new(de, size(x * 2., y * 2.)), cores.texto_do_cabecalho));
        };
        barra(metade, espessura / 2.);
        if recolhido {
            barra(espessura / 2., metade);
        }
    }

    fn texto(
        &self,
        texto: String,
        origem: (f64, f64),
        cor: Hsla,
        fonte: Font,
        window: &mut Window,
        cx: &mut App,
    ) {
        let linha = self.formar(texto, FONTE, cor, fonte, window);
        let altura = self.medida(ALTURA_DA_LINHA);
        // Uma linha que não pôde ser desenhada não impede as demais.
        let _ = linha.paint(self.ponto(origem), altura, TextAlign::Left, None, window, cx);
    }

    fn formar(
        &self,
        texto: String,
        tamanho: f64,
        cor: Hsla,
        fonte: Font,
        window: &Window,
    ) -> ShapedLine {
        let trecho = TextRun {
            len: texto.len(),
            font: fonte,
            color: cor,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(texto.into(), self.medida(tamanho), &[trecho], None)
    }
}
