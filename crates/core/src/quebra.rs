//! Medida e quebra de texto em colunas de fonte monoespaçada.

use unicode_width::UnicodeWidthChar;

/// Bytes por coluna a partir dos quais a linha é cortada mesmo com colunas livres. Só acontece com
/// longas sequências de caracteres sem largura.
const BYTES_POR_COLUNA: usize = 64;

/// Colunas que um texto de uma linha ocupa.
pub fn colunas(texto: &str) -> usize {
    texto.chars().map(largura).sum()
}

fn largura(caractere: char) -> usize {
    caractere.width().unwrap_or(0)
}

/// Troca por espaço os caracteres de controle, que não têm desenho, menos a quebra de linha.
fn visiveis(texto: impl Iterator<Item = char>) -> impl Iterator<Item = char> {
    texto
        .filter(|&caractere| caractere != '\r')
        .map(|caractere| if caractere.is_control() && caractere != '\n' { ' ' } else { caractere })
}

/// Linha em montagem.
#[derive(Default)]
struct Linha {
    texto: String,
    colunas: usize,
}

impl Linha {
    fn de(texto: String) -> Self {
        Self { colunas: colunas(&texto), texto }
    }

    fn cabe(&self, caractere: char, maximo: usize) -> bool {
        self.colunas + largura(caractere) <= maximo && self.texto.len() < maximo * BYTES_POR_COLUNA
    }

    fn juntar(&mut self, caractere: char) {
        self.texto.push(caractere);
        self.colunas += largura(caractere);
    }

    /// Termina em reticências, apagando o que for preciso para elas caberem.
    fn com_reticencias(mut self, maximo: usize) -> String {
        while !self.cabe('…', maximo) {
            let Some(ultimo) = self.texto.pop() else { break };
            self.colunas -= largura(ultimo);
        }
        self.texto.push('…');
        self.texto
    }
}

/// Uma linha só, cortada com reticências se passar de `maximo` colunas.
pub fn cortar(texto: impl Iterator<Item = char>, maximo: usize) -> String {
    let mut linha = Linha::default();
    for caractere in visiveis(texto) {
        let caractere = if caractere == '\n' { ' ' } else { caractere };
        if !linha.cabe(caractere, maximo) {
            return linha.com_reticencias(maximo);
        }
        linha.juntar(caractere);
    }
    linha.texto
}

/// Quebra entre palavras e em `\n`, em até `limite` linhas de `maximo` colunas.
///
/// Uma palavra maior que a linha é cortada. Se sobrar texto, a última linha termina em
/// reticências. Lê só o necessário para encher as linhas.
pub fn quebrar(texto: impl Iterator<Item = char>, maximo: usize, limite: usize) -> Vec<String> {
    // Um caractere largo ocupa duas colunas.
    let maximo = maximo.max(2);
    let mut linhas = Vec::new();
    let mut linha = Linha::default();
    // Fim do último espaço da linha, onde ela pode ser quebrada.
    let mut espaco = 0;

    // Termina a linha atual e começa a seguinte. Devolve `false` se não há mais linhas.
    let mut fechar = |linha: &mut Linha, resto: String| {
        let mut pronta = std::mem::replace(linha, Linha::de(resto));
        let sem_espacos = pronta.texto.trim_end().len();
        pronta.texto.truncate(sem_espacos);
        let ultima = linhas.len() + 1 == limite;
        linhas.push(if ultima {
            Linha::de(pronta.texto).com_reticencias(maximo)
        } else {
            pronta.texto
        });
        !ultima
    };

    let mut sobra = false;
    for caractere in visiveis(texto) {
        let termina = caractere == '\n';
        if !termina && linha.cabe(caractere, maximo) {
            linha.juntar(caractere);
            if caractere == ' ' {
                espaco = linha.texto.len();
            }
            continue;
        }
        // O espaço que não cabe só serve para quebrar a linha.
        let separa = termina || caractere == ' ';
        let resto =
            if separa || espaco == 0 { String::new() } else { linha.texto.split_off(espaco) };
        espaco = 0;
        sobra = !fechar(&mut linha, resto)
            || (!separa && !linha.cabe(caractere, maximo) && !fechar(&mut linha, String::new()));
        if sobra {
            break;
        }
        if !separa {
            linha.juntar(caractere);
        }
    }
    if !sobra {
        linhas.push(linha.texto);
    }
    linhas
}
