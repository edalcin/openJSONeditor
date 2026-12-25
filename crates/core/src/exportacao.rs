//! Imagem do Diagrama inteiro, em SVG e em PNG.

mod png;
mod svg;

use crate::{
    cor::Cor,
    layout::{Diagrama, Estilo},
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Escalas do PNG, em ordem.
pub const ESCALAS: [u8; 3] = [1, 2, 3];

/// Limites do PNG, em pixels.
pub const LADO_MAXIMO: u32 = 32_767;
pub const PIXELS_MAXIMOS: u64 = 100_000_000;

/// Espaço em volta do Diagrama.
const BORDA: f64 = 30.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formato {
    Png,
    Svg,
}

impl Formato {
    pub const TODOS: [Self; 2] = [Self::Png, Self::Svg];

    /// Sem o ponto.
    pub fn extensao(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
        }
    }
}

/// Cores do Diagrama no tema em uso.
#[derive(Clone, Debug)]
pub struct Cores {
    pub fundo: Cor,
    pub chave: Cor,
    pub texto: Cor,
    pub numero: Cor,
    pub booleano: Cor,
    pub nulo: Cor,
    pub resumo: Cor,
    pub esmaecido: Cor,
    pub destaque: Cor,
    pub fundo_do_no: Cor,
    pub borda_do_no: Cor,
    pub conexao: Cor,
    pub texto_do_cabecalho: Cor,
    pub cabecalho_da_raiz: Cor,
    /// Depois da última, a paleta se repete.
    pub cabecalhos: [Cor; 8],
}

impl Cores {
    fn cabecalho(&self, cor: Option<usize>) -> Cor {
        cor.map_or(self.cabecalho_da_raiz, |cor| self.cabecalhos[cor % self.cabecalhos.len()])
    }

    fn do_estilo(&self, estilo: Estilo) -> Cor {
        match estilo {
            Estilo::Texto => self.texto,
            Estilo::TextoVazio | Estilo::DocumentoVazio => self.esmaecido,
            Estilo::Numero => self.numero,
            Estilo::Booleano => self.booleano,
            Estilo::Nulo => self.nulo,
            Estilo::Resumo => self.resumo,
            Estilo::Mais => self.destaque,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falha {
    Cancelada,
    /// A biblioteca de desenho recusou o SVG, ou o PNG não pôde ser montado.
    Desenho,
}

/// O que exportar, e como acompanhar o trabalho.
pub struct Exportacao<'a> {
    pub diagrama: &'a Diagrama,
    pub cores: &'a Cores,
    pub transparente: bool,
    pub cancelar: &'a AtomicBool,
}

impl Exportacao<'_> {
    /// `andamento` recebe a parte pronta, de 0 a 100, a cada mudança.
    pub fn svg(&self, andamento: impl FnMut(u8)) -> Result<Vec<u8>, Falha> {
        self.inteiro(andamento).map(String::into_bytes)
    }

    /// Como [`Self::svg`]. A escala precisa caber, conforme [`escala_possivel`].
    pub fn png(&self, escala: u8, andamento: impl FnMut(u8)) -> Result<Vec<u8>, Falha> {
        self.em_faixas(escala, andamento)
    }

    fn conferir(&self) -> Result<(), Falha> {
        if self.cancelar.load(Ordering::Relaxed) { Err(Falha::Cancelada) } else { Ok(()) }
    }
}

/// Maior escala do PNG até a pedida que respeita os limites. Ausente se nem 1x cabe.
pub fn escala_possivel(diagrama: &Diagrama, pedida: u8) -> Option<u8> {
    let (largura, altura) = tamanho(diagrama);
    ESCALAS.into_iter().rev().filter(|&escala| escala <= pedida).find(|&escala| {
        let (largura, altura) = (largura * f64::from(escala), altura * f64::from(escala));
        let lado = f64::from(LADO_MAXIMO);
        largura <= lado && altura <= lado && largura * altura <= PIXELS_MAXIMOS as f64
    })
}

/// Largura e altura da imagem em 1x, em pixels inteiros.
fn tamanho(diagrama: &Diagrama) -> (f64, f64) {
    ((diagrama.largura() + 2. * BORDA).ceil(), (diagrama.altura() + 2. * BORDA).ceil())
}

/// Só repassa o andamento quando ele muda.
fn por_mudanca(mut andamento: impl FnMut(u8)) -> impl FnMut(usize, usize) {
    let mut ultimo = 0;
    move |feitos, total| {
        let porcento = (feitos * 100 / total.max(1)).min(100) as u8;
        if porcento != ultimo {
            ultimo = porcento;
            andamento(porcento);
        }
    }
}
