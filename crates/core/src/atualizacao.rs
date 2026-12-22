//! Atualização do aplicativo. É o único módulo que usa a rede.

mod winhttp;

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    sync::atomic::AtomicBool,
};

/// Andamento de um download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progresso {
    pub recebidos: u64,
    /// Ausente quando o servidor não informa o tamanho.
    pub total: Option<u64>,
}

#[derive(Debug)]
pub enum ErroDeDownload {
    Cancelado,
    UrlInvalida,
    /// Só HTTPS é aceito; HTTP vale apenas para `127.0.0.1`.
    UrlInsegura,
    /// O servidor respondeu com um código diferente de 200.
    Resposta(u32),
    /// A conexão terminou antes do tamanho anunciado.
    Incompleto,
    /// Código de erro do Windows ou do WinHTTP.
    Rede(u32),
    Disco(io::Error),
}

/// Baixa `url` para o arquivo `destino`, que é criado ou substituído.
///
/// Bloqueia até terminar. `cancelar` interrompe a qualquer momento, mesmo com o servidor parado.
/// Se o download não terminar, o arquivo incompleto é apagado.
pub fn baixar(
    url: &str,
    destino: &Path,
    cancelar: &AtomicBool,
    mut progresso: impl FnMut(Progresso),
) -> Result<(), ErroDeDownload> {
    let mut resposta = winhttp::Resposta::abrir(url, cancelar)?;
    let mut arquivo = File::create(destino).map_err(ErroDeDownload::Disco)?;
    let resultado = copiar(&mut resposta, &mut arquivo, cancelar, &mut progresso);
    drop(arquivo);
    if resultado.is_err() {
        // O erro do download importa mais do que uma falha ao apagar o resto.
        let _ = fs::remove_file(destino);
    }
    resultado
}

fn copiar(
    resposta: &mut winhttp::Resposta,
    arquivo: &mut File,
    cancelar: &AtomicBool,
    progresso: &mut impl FnMut(Progresso),
) -> Result<(), ErroDeDownload> {
    let total = resposta.tamanho();
    let mut recebidos = 0;
    loop {
        let bloco = resposta.ler(cancelar)?;
        if bloco.is_empty() {
            break;
        }
        arquivo.write_all(bloco).map_err(ErroDeDownload::Disco)?;
        recebidos += bloco.len() as u64;
        progresso(Progresso { recebidos, total });
    }
    if total.is_some_and(|total| total != recebidos) {
        return Err(ErroDeDownload::Incompleto);
    }
    arquivo.sync_all().map_err(ErroDeDownload::Disco)
}
