//! Escrita do SVG a partir do layout.

use super::{BORDA, Exportacao, Falha, por_mudanca, tamanho};
use crate::{
    cor::Cor,
    layout::{
        ALTURA_DA_LINHA, ALTURA_DO_CABECALHO, AMOSTRA, BOTAO, COLUNA, Conexao, Diagrama,
        ESPESSURA_DA_CONEXAO, FONTE, MARGEM, RAIO_DA_AMOSTRA, RAIO_DO_NO, Retangulo, Traco,
    },
    projecao::TipoDeNo,
    quebra::colunas,
};
use std::fmt::{self, Display, Write as _};
use unicode_width::UnicodeWidthChar as _;

/// Do topo de uma linha até a base das letras. A Consolas sobe 1884 e desce 514 de 2048 partes do
/// tamanho, e fica no meio da linha.
const BASE: f64 = (ALTURA_DA_LINHA + FONTE * (1884. - 514.) / 2048.) / 2.;

const NOS_POR_CONSULTA: usize = 256;

/// Número com até duas casas decimais.
struct N(f64);

impl Display for N {
    fn fmt(&self, saida: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(saida, "{}", (self.0 * 100.).round() / 100.)
    }
}

/// Atributo `fill` ou `stroke`, com a opacidade se ela for parcial.
struct Tinta(&'static str, Cor);

impl Display for Tinta {
    fn fmt(&self, saida: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(atributo, cor) = self;
        let [r, g, b, a] = cor.map(|canal| (canal.clamp(0., 1.) * 255.).round() as u8);
        write!(saida, "{atributo}=\"#{r:02x}{g:02x}{b:02x}\"")?;
        if a < u8::MAX {
            write!(saida, " {atributo}-opacity=\"{}\"", N(f64::from(cor[3])))?;
        }
        Ok(())
    }
}

/// Texto que o XML aceita.
struct Escapado<'a>(&'a str);

impl Display for Escapado<'_> {
    fn fmt(&self, saida: &mut fmt::Formatter<'_>) -> fmt::Result {
        for caractere in self.0.chars() {
            match caractere {
                '&' => saida.write_str("&amp;")?,
                '<' => saida.write_str("&lt;")?,
                '>' => saida.write_str("&gt;")?,
                '"' => saida.write_str("&quot;")?,
                // O XML não os aceita nem como referência.
                '\u{fffe}' | '\u{ffff}' => saida.write_char(char::REPLACEMENT_CHARACTER)?,
                _ if caractere.is_control() => saida.write_char(' ')?,
                _ => saida.write_char(caractere)?,
            }
        }
        Ok(())
    }
}

/// SVG em montagem. Escrever em uma `String` nunca falha.
struct Escrita<'a> {
    exportacao: &'a Exportacao<'a>,
    /// Só entra o que aparece aqui.
    area: Retangulo,
    svg: String,
}

impl Exportacao<'_> {
    pub(super) fn inteiro(&self, andamento: impl FnMut(u8)) -> Result<String, Falha> {
        let (largura, altura) = tamanho(self.diagrama);
        self.escrever(Retangulo { x: -BORDA, y: -BORDA, largura, altura }, andamento)
    }

    /// O SVG inteiro, só com o que aparece na área.
    pub(super) fn escrever(
        &self,
        area: Retangulo,
        andamento: impl FnMut(u8),
    ) -> Result<String, Falha> {
        let mut escrita = Escrita { exportacao: self, area, svg: String::new() };
        escrita.abrir();
        let conexoes = self.diagrama.conexoes();
        for (indice, conexao) in conexoes.iter().enumerate() {
            if indice.is_multiple_of(NOS_POR_CONSULTA) {
                self.conferir()?;
            }
            escrita.conexao(conexao);
        }
        let mut andamento = por_mudanca(andamento);
        let total = self.diagrama.projecao().nos().len();
        for (quantos, no) in self.diagrama.nos_em(area).enumerate() {
            if quantos.is_multiple_of(NOS_POR_CONSULTA) {
                self.conferir()?;
                andamento(no, total);
            }
            escrita.no(no);
        }
        escrita.svg.push_str("</g>\n</svg>\n");
        Ok(escrita.svg)
    }
}

impl Escrita<'_> {
    fn diagrama(&self) -> &Diagrama {
        self.exportacao.diagrama
    }

    fn abrir(&mut self) {
        let (largura, altura) = tamanho(self.diagrama());
        let origem = N(-BORDA);
        let _ = writeln!(
            self.svg,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{largura}\" height=\"{altura}\" \
             viewBox=\"{origem} {origem} {largura} {altura}\">"
        );
        if !self.exportacao.transparente {
            let fundo = Retangulo { x: -BORDA, y: -BORDA, largura, altura };
            self.retangulo(fundo, 0., Tinta("fill", self.exportacao.cores.fundo));
        }
        // Espaços seguidos não podem virar um só. Os navegadores atendem ao estilo, e o `resvg` e
        // outros programas, ao `xml:space`.
        self.svg.push_str("<style>text{white-space:pre}</style>\n");
        let _ = writeln!(
            self.svg,
            "<g font-family=\"Consolas, monospace\" font-size=\"{}\" xml:space=\"preserve\">",
            N(FONTE)
        );
    }

    fn conexao(&mut self, conexao: &Conexao) {
        let mut caminho = String::new();
        self.diagrama().tracar(conexao, self.area, |traco| {
            let _ = match traco {
                Traco::Reta { de, ate } => {
                    write!(caminho, "M{} {}L{} {}", N(de.0), N(de.1), N(ate.0), N(ate.1))
                }
                Traco::Canto { de, canto, ate } => write!(
                    caminho,
                    "M{} {}Q{} {} {} {}",
                    N(de.0),
                    N(de.1),
                    N(canto.0),
                    N(canto.1),
                    N(ate.0),
                    N(ate.1)
                ),
            };
        });
        if !caminho.is_empty() {
            let cor = Tinta("stroke", self.exportacao.cores.conexao);
            let espessura = N(ESPESSURA_DA_CONEXAO);
            let _ = writeln!(
                self.svg,
                "<path d=\"{caminho}\" fill=\"none\" {cor} stroke-width=\"{espessura}\"/>"
            );
        }
    }

    fn no(&mut self, no: usize) {
        let cores = self.exportacao.cores;
        let dados = &self.exportacao.diagrama.projecao().nos()[no];
        let caixa = self.diagrama().caixa(no);
        let Retangulo { x, y, largura, .. } = caixa;
        let (fundo, cor_da_borda, tracejado) = match dados.tipo {
            TipoDeNo::Mais => (cores.cabecalho(None), cores.conexao, " stroke-dasharray=\"4 3\""),
            _ => (cores.fundo_do_no, cores.borda_do_no, ""),
        };
        self.retangulo(caixa, RAIO_DO_NO, Tinta("fill", fundo));
        if let Some(nome) = self.diagrama().cabecalho(no) {
            let cor = Tinta("fill", cores.cabecalho(dados.cor));
            if dados.campos.is_empty() {
                let cabecalho = Retangulo { altura: ALTURA_DO_CABECALHO, ..caixa };
                self.retangulo(cabecalho, RAIO_DO_NO, cor);
            } else {
                let raio = N(RAIO_DO_NO);
                let _ = writeln!(
                    self.svg,
                    "<path d=\"M{} {}v{}a{raio} {raio} 0 0 1 {raio} -{raio}h{}a{raio} {raio} 0 0 1 \
                     {raio} {raio}v{}z\" {cor}/>",
                    N(x),
                    N(y + ALTURA_DO_CABECALHO),
                    N(RAIO_DO_NO - ALTURA_DO_CABECALHO),
                    N(largura - 2. * RAIO_DO_NO),
                    N(ALTURA_DO_CABECALHO - RAIO_DO_NO),
                );
            }
            let topo = y + (ALTURA_DO_CABECALHO - ALTURA_DA_LINHA) / 2.;
            self.texto(&nome, (x + MARGEM, topo), cores.texto_do_cabecalho, true);
        }
        for campo in dados.campos.clone() {
            let linha = self.diagrama().linha_do_campo(no, campo);
            if linha.y > self.area.baixo() {
                break;
            }
            if linha.baixo() >= self.area.y {
                self.campo(no, campo);
            }
        }
        // Por último, para o cabeçalho não cobrir a borda, que fica por dentro do Nó.
        self.contorno(caixa, RAIO_DO_NO, cor_da_borda, tracejado);
    }

    fn campo(&mut self, no: usize, campo: usize) {
        let cores = self.exportacao.cores;
        let exibido = self.diagrama().exibido(no, campo);
        let mut y = self.diagrama().topo_do_campo(no, campo);
        let mut x = self.diagrama().caixa(no).x + MARGEM;
        if let Some(botao) = self.diagrama().botao(no, campo) {
            self.botao(botao, self.diagrama().projecao().campos()[campo].recolhido);
        }
        if let Some(chave) = &exibido.chave {
            self.texto(chave, (x, y), cores.chave, false);
            x = self.diagrama().x_dos_valores(no);
        }
        if let Some(cor) = exibido.amostra {
            let topo = y + (ALTURA_DA_LINHA - AMOSTRA) / 2.;
            let amostra = Retangulo { x, y: topo, largura: AMOSTRA, altura: AMOSTRA };
            self.retangulo(amostra, RAIO_DA_AMOSTRA, Tinta("fill", cor));
            self.contorno(amostra, RAIO_DA_AMOSTRA, cores.borda_do_no, "");
            x += Diagrama::recuo_da_amostra();
        }
        for linha in &exibido.valor {
            self.texto(linha, (x, y), cores.do_estilo(exibido.estilo), false);
            y += ALTURA_DA_LINHA;
        }
    }

    /// Um "+" no Campo recolhido, e um "−" no expandido.
    fn botao(&mut self, botao: Retangulo, recolhido: bool) {
        let cores = self.exportacao.cores;
        self.retangulo(botao, RAIO_DA_AMOSTRA, Tinta("fill", cores.fundo_do_no));
        self.contorno(botao, RAIO_DA_AMOSTRA, cores.conexao, "");
        let (x, y) = (botao.x + BOTAO / 2., botao.y + BOTAO / 2.);
        let metade = BOTAO * 0.28;
        let (esquerda, lado) = (N(x - metade), N(2. * metade));
        let mut barras = format!("M{esquerda} {}h{lado}", N(y));
        if recolhido {
            let _ = write!(barras, "M{} {}v{lado}", N(x), N(y - metade));
        }
        let cor = Tinta("stroke", cores.texto_do_cabecalho);
        let _ =
            writeln!(self.svg, "<path d=\"{barras}\" fill=\"none\" {cor} stroke-width=\"1.5\"/>");
    }

    fn retangulo(&mut self, retangulo: Retangulo, raio: f64, preenchimento: Tinta) {
        self.abrir_retangulo(retangulo, raio);
        let _ = writeln!(self.svg, " {preenchimento}/>");
    }

    /// Linha de um pixel, por dentro do retângulo.
    fn contorno(&mut self, retangulo: Retangulo, raio: f64, cor: Cor, extra: &str) {
        let Retangulo { x, y, largura, altura } = retangulo;
        let meio = Retangulo { x: x + 0.5, y: y + 0.5, largura: largura - 1., altura: altura - 1. };
        self.abrir_retangulo(meio, raio - 0.5);
        let _ = writeln!(self.svg, " fill=\"none\" {}{extra}/>", Tinta("stroke", cor));
    }

    fn abrir_retangulo(&mut self, retangulo: Retangulo, raio: f64) {
        let Retangulo { x, y, largura, altura } = retangulo;
        let _ = write!(
            self.svg,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
            N(x),
            N(y),
            N(largura),
            N(altura)
        );
        if raio > 0. {
            let _ = write!(self.svg, " rx=\"{}\"", N(raio));
        }
    }

    /// `textLength` segura uma fonte substituta na largura que o layout previu.
    ///
    /// O que a Consolas não tem vai em um `tspan` próprio: o `resvg` trocaria a fonte da linha toda.
    fn texto(&mut self, texto: &str, (x, y): (f64, f64), cor: Cor, negrito: bool) {
        if colunas(texto) == 0 {
            return;
        }
        let cor = Tinta("fill", cor);
        let negrito = if negrito { " font-weight=\"bold\"" } else { "" };
        let _ = write!(self.svg, "<text y=\"{}\" {cor}{negrito}", N(y + BASE));
        let trechos = por_fonte(texto);
        if let [inteiro] = trechos[..] {
            self.trecho(inteiro, x);
        } else {
            self.svg.push('>');
            let mut x = x;
            for trecho in trechos {
                self.svg.push_str("<tspan");
                self.trecho(trecho, x);
                self.svg.push_str("</tspan>");
                x += colunas(trecho) as f64 * COLUNA;
            }
        }
        self.svg.push_str("</text>\n");
    }

    /// Termina a marca de abertura e escreve o conteúdo.
    fn trecho(&mut self, texto: &str, x: f64) {
        let largura = N(colunas(texto) as f64 * COLUNA);
        let _ = write!(
            self.svg,
            " x=\"{}\" textLength=\"{largura}\" lengthAdjust=\"spacingAndGlyphs\">{}",
            N(x),
            Escapado(texto)
        );
    }
}

/// Separa o que a Consolas desenha do que precisa de outra fonte.
///
/// Uma linha com escrita da direita para a esquerda fica inteira, porque a ordem dos trechos na tela
/// não seria a do texto.
fn por_fonte(texto: &str) -> Vec<&str> {
    let da_direita = |c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}');
    if texto.contains(da_direita) {
        return vec![texto];
    }
    let mut trechos = Vec::new();
    let mut inicio = 0;
    let mut atual = None;
    for (posicao, caractere) in texto.char_indices() {
        // O que não ocupa coluna se junta ao caractere anterior, como os acentos.
        if caractere.width().unwrap_or(0) == 0 {
            continue;
        }
        let da_consolas = na_consolas(caractere);
        if atual.is_some_and(|atual| atual != da_consolas) {
            trechos.push(&texto[inicio..posicao]);
            inicio = posicao;
        }
        atual = Some(da_consolas);
    }
    trechos.push(&texto[inicio..]);
    trechos
}

/// Faixas que a Consolas do Windows cobre por inteiro, e os sinais mais comuns das outras.
fn na_consolas(caractere: char) -> bool {
    matches!(
        caractere,
        '\0'..='\u{52f}'
            | '\u{1e00}'..='\u{1fff}'
            | '\u{2012}'..='\u{2022}'
            | '…'
            | '\u{20a0}'..='\u{20bf}'
            | '\u{2190}'..='\u{2195}'
            | '\u{2500}'..='\u{257f}'
            | '▸'
    )
}
