//! Análise do Texto: estrutura com posições, Erros e Avisos.

mod escape;
mod leitor;
mod numero;

pub use escape::caracteres;
pub(crate) use escape::sem_escapes;
pub(crate) use leitor::numero_valido;

use std::{ops::Range, sync::atomic::AtomicBool};

/// Níveis de aninhamento a partir dos quais o Documento só abre como Texto.
pub const PROFUNDIDADE_MAXIMA: usize = 512;

/// Trecho do Texto, em bytes UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trecho {
    inicio: u32,
    fim: u32,
}

impl Trecho {
    /// As posições cabem em 32 bits, porque [`analisar`] recusa Textos maiores.
    fn novo(inicio: usize, fim: usize) -> Self {
        Self { inicio: inicio as u32, fim: fim as u32 }
    }

    pub fn intervalo(self) -> Range<usize> {
        self.inicio as usize..self.fim as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Objeto,
    Array,
    Texto,
    Numero,
    Booleano,
    Nulo,
}

/// Um valor do Documento.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    /// Chave como foi escrita, com as aspas. Só existe dentro de um objeto.
    pub chave: Option<Trecho>,
    /// Valor como foi escrito, com aspas, chaves ou colchetes.
    pub valor: Trecho,
    pub tipo: Tipo,
    /// Índice seguinte ao do último descendente.
    fim: u32,
}

impl Item {
    /// Do começo da chave, se houver, ao fim do valor.
    pub fn trecho(&self) -> Range<usize> {
        self.chave.unwrap_or(self.valor).intervalo().start..self.valor.intervalo().end
    }
}

/// Documento sem Erro.
#[derive(Debug, Default)]
pub struct Estrutura {
    /// Em ordem de leitura: cada item vem logo antes dos que contém.
    itens: Vec<Item>,
    comentarios: Vec<Trecho>,
    avisos: Vec<Aviso>,
}

impl Estrutura {
    /// Índice do valor do topo. Ausente se o Texto está vazio ou só tem comentários.
    pub fn raiz(&self) -> Option<usize> {
        (!self.itens.is_empty()).then_some(0)
    }

    pub fn quantos_itens(&self) -> usize {
        self.itens.len()
    }

    pub fn item(&self, indice: usize) -> &Item {
        &self.itens[indice]
    }

    /// Índices dos itens contidos diretamente em `indice`, na ordem do Texto.
    pub fn filhos(&self, indice: usize) -> impl Iterator<Item = usize> {
        filhos(&self.itens, indice)
    }

    /// Objeto ou array que contém o item. Ausente no valor do topo.
    pub fn pai(&self, indice: usize) -> Option<usize> {
        (0..indice).rev().find(|&anterior| self.itens[anterior].fim as usize > indice)
    }

    /// Tudo o que o item contém, em qualquer nível.
    pub fn dentro(&self, indice: usize) -> Range<usize> {
        indice + 1..self.itens[indice].fim as usize
    }

    /// Item cujo valor começa nesta posição do Texto.
    pub fn item_em(&self, inicio: usize) -> Option<usize> {
        self.itens.binary_search_by_key(&inicio, |item| item.valor.inicio as usize).ok()
    }

    /// Comentários, com seus delimitadores, na ordem do Texto.
    pub fn comentarios(&self) -> &[Trecho] {
        &self.comentarios
    }

    /// Avisos na ordem do Texto.
    pub fn avisos(&self) -> &[Aviso] {
        &self.avisos
    }

    pub(crate) fn acrescentar_avisos(&mut self, avisos: Vec<Aviso>) {
        self.avisos.extend(avisos);
        self.avisos.sort_by_key(|aviso| aviso.trecho.inicio);
    }
}

fn filhos(itens: &[Item], indice: usize) -> impl Iterator<Item = usize> {
    let fim = itens[indice].fim as usize;
    let dentro = move |proximo: usize| (proximo < fim).then_some(proximo);
    std::iter::successors(dentro(indice + 1), move |&atual| dentro(itens[atual].fim as usize))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub tipo: TipoDeAviso,
    pub trecho: Trecho,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoDeAviso {
    /// Há comentário ou vírgula final. Aparece uma vez, no primeiro deles.
    NaoEstrito,
    /// A chave repete outra anterior do mesmo objeto.
    ChaveDuplicada,
    /// O número mudaria de valor ao passar por `f64`.
    NumeroSemPrecisao,
    /// Há mais de [`PROFUNDIDADE_MAXIMA`] níveis. Aparece uma vez, no primeiro nível a mais.
    MuitoProfundo,
    /// O arquivo de preferências tem um valor que não vale para esse item.
    PreferenciaInvalida,
    /// O arquivo de preferências tem um item que esta versão não conhece.
    PreferenciaDesconhecida,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Erro {
    pub tipo: TipoDeErro,
    /// Vazio quando falta algo no fim do Texto.
    pub trecho: Trecho,
    /// Só existe quando há um só conserto razoável.
    pub correcao: Option<Correcao>,
}

/// Troca que conserta um Erro. O Texto pode ter outros.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Correcao {
    pub trecho: Trecho,
    pub novo: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoDeErro {
    FaltaValor,
    FaltaChave,
    FaltaDoisPontos,
    /// Falta a vírgula ou o fechamento depois de um valor.
    FaltaVirgula,
    /// O objeto não foi fechado. O trecho é a sua abertura.
    ObjetoAberto,
    /// O array não foi fechado. O trecho é a sua abertura.
    ArrayAberto,
    TextoAberto,
    ComentarioAberto,
    /// Quebra de linha, tabulação ou outro caractere de controle dentro de um texto.
    CaractereDeControle,
    EscapeInvalido,
    NumeroInvalido,
    /// Palavra sem aspas que não é `true`, `false` nem `null`.
    PalavraInvalida,
    /// Há algo depois do fim do Documento.
    ConteudoExtra,
    /// O Texto passa de 4 GB.
    GrandeDemais,
}

/// Motivo de a análise não produzir uma [`Estrutura`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falha {
    Cancelada,
    Erro(Erro),
}

/// Analisa o Texto inteiro e para no primeiro Erro.
///
/// Aceita comentários e vírgulas finais. A memória da pilha não depende do aninhamento.
pub fn analisar(texto: &str, cancelar: &AtomicBool) -> Result<Estrutura, Falha> {
    if u32::try_from(texto.len()).is_err() {
        let trecho = Trecho::novo(0, 0);
        let erro = Erro { tipo: TipoDeErro::GrandeDemais, trecho, correcao: None };
        return Err(Falha::Erro(erro));
    }
    leitor::Leitor::novo(texto, cancelar).ler()
}

/// O Texto parece JSON Lines: um JSON completo por linha, sem nada que os junte.
///
/// Decide pelas duas primeiras linhas com conteúdo, que precisam ser um objeto ou array inteiro.
/// Uma linha com Erro mais adiante não muda o formato do arquivo.
pub fn e_json_lines(texto: &str) -> bool {
    let mut linhas = texto.lines().map(str::trim).filter(|linha| !linha.is_empty());
    let (Some(primeira), Some(segunda)) = (linhas.next(), linhas.next()) else { return false };
    [segunda, primeira].into_iter().all(|linha| {
        linha.starts_with(['{', '['])
            && analisar(linha, &AtomicBool::new(false)).is_ok_and(|estrutura| {
                !estrutura.avisos.iter().any(|aviso| aviso.tipo == TipoDeAviso::NaoEstrito)
            })
    })
}
