//! Log local de erros e falhas inesperadas.

use super::ignorar_ausente;
use crate::arquivo::Motivo;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    panic::Location,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

/// Maior tamanho do log, em bytes.
pub const TAMANHO_DO_REGISTRO: usize = 1024 * 1024;

/// `.txt` porque nem todo Windows tem um programa que abra `.log`.
const ARQUIVO: &str = "registro.txt";

/// O que pode ir para o log. Não há campo que aceite conteúdo ou caminho de um arquivo.
#[derive(Clone, Debug)]
pub enum Ocorrencia {
    /// Uma operação falhou, por um motivo previsto.
    Falha { operacao: &'static str, motivo: Motivo },
    /// O programa entrou em pânico. A mensagem original fica de fora: pode ter um trecho do Texto.
    Inesperada(PontoDoCodigo),
}

/// Arquivo do código-fonte, sem a pasta em que ele foi compilado, e a linha.
#[derive(Clone, Debug)]
pub struct PontoDoCodigo(String);

impl From<&Location<'_>> for PontoDoCodigo {
    fn from(local: &Location) -> Self {
        let nome = local.file().rsplit(['/', '\\']).next().unwrap_or_default();
        Self(format!("{nome}:{}", local.line()))
    }
}

/// Log em uma pasta, que é criada na primeira ocorrência.
pub struct Registro {
    caminho: PathBuf,
    /// Uma linha por vez.
    escrita: Mutex<()>,
}

impl Registro {
    pub fn novo(pasta: &Path) -> Self {
        Self { caminho: pasta.join(ARQUIVO), escrita: Mutex::new(()) }
    }

    pub fn caminho(&self) -> &Path {
        &self.caminho
    }

    pub fn apagar(&self) -> io::Result<()> {
        let _escrita = self.escrita.lock().unwrap_or_else(PoisonError::into_inner);
        ignorar_ausente(fs::remove_file(&self.caminho))
    }

    /// Acrescenta uma linha. As mais antigas saem quando o log chega ao tamanho máximo.
    pub fn escrever(&self, ocorrencia: Ocorrencia) -> io::Result<()> {
        let momento = data_e_hora(SystemTime::now());
        let versao = env!("CARGO_PKG_VERSION");
        let linha = match ocorrencia {
            Ocorrencia::Falha { operacao, motivo } => {
                format!("{momento} {versao} falha ao {operacao}: {motivo:?}\n")
            }
            Ocorrencia::Inesperada(PontoDoCodigo(ponto)) => {
                format!("{momento} {versao} falha inesperada em {ponto}\n")
            }
        };
        let _escrita = self.escrita.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pasta) = self.caminho.parent() {
            fs::create_dir_all(pasta)?;
        }
        let tamanho = fs::metadata(&self.caminho).map_or(0, |dados| dados.len() as usize);
        if tamanho + linha.len() > TAMANHO_DO_REGISTRO {
            self.encurtar()?;
        }
        let mut arquivo: File = OpenOptions::new().create(true).append(true).open(&self.caminho)?;
        arquivo.write_all(linha.as_bytes())
    }

    /// Mantém só a metade mais nova, a partir de uma linha inteira.
    fn encurtar(&self) -> io::Result<()> {
        let atual = fs::read(&self.caminho)?;
        let metade = &atual[atual.len().saturating_sub(TAMANHO_DO_REGISTRO / 2)..];
        let quebra = metade.iter().position(|&byte| byte == b'\n');
        fs::write(&self.caminho, quebra.map_or(&[][..], |quebra| &metade[quebra + 1..]))
    }
}

/// Em UTC, como `2026-12-24T10:20:30Z`.
fn data_e_hora(momento: SystemTime) -> String {
    let segundos = momento.duration_since(UNIX_EPOCH).map_or(0, |desde| desde.as_secs());
    let (dias, do_dia) = (segundos / 86_400, segundos % 86_400);
    // Conta a partir de 1º de março do ano 0, para o dia bissexto ser o último do ano.
    let dias = dias + 719_468;
    let (era, na_era) = (dias / 146_097, dias % 146_097);
    let ano_na_era = (na_era - na_era / 1_460 + na_era / 36_524 - na_era / 146_096) / 365;
    let no_ano = na_era - (365 * ano_na_era + ano_na_era / 4 - ano_na_era / 100);
    let mes_desde_marco = (5 * no_ano + 2) / 153;
    let dia = no_ano - (153 * mes_desde_marco + 2) / 5 + 1;
    let mes = if mes_desde_marco < 10 { mes_desde_marco + 3 } else { mes_desde_marco - 9 };
    let ano = era * 400 + ano_na_era + u64::from(mes <= 2);
    let (hora, minuto, segundo) = (do_dia / 3_600, do_dia / 60 % 60, do_dia % 60);
    format!("{ano:04}-{mes:02}-{dia:02}T{hora:02}:{minuto:02}:{segundo:02}Z")
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_data_acompanha_os_anos_bissextos() {
        let em = |segundos| data_e_hora(UNIX_EPOCH + Duration::from_secs(segundos));
        assert_eq!(em(0), "1970-01-01T00:00:00Z");
        assert_eq!(em(951_782_399), "2000-02-28T23:59:59Z");
        assert_eq!(em(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(em(1_798_761_599), "2026-12-31T23:59:59Z");
    }
}
