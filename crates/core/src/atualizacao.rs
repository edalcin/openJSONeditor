//! Atualização do aplicativo. É o único módulo que usa a rede.

mod instalador;
mod winhttp;

pub use instalador::instalar_ao_sair;

use serde_json::Value;
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// Maior resposta aceita na consulta de versões.
const CONSULTA_MAXIMA: u64 = 4 * 1024 * 1024;
/// Maior instalador aceito. O nosso tem menos de 10 MB.
const INSTALADOR_MAXIMO: u64 = 200 * 1024 * 1024;

/// De onde vêm as versões.
#[derive(Clone, Debug)]
pub struct Fonte {
    /// Endereço que descreve o Release estável mais recente, no formato da API do GitHub.
    pub consulta: String,
    /// Começo do endereço de todo instalador aceito.
    pub instaladores: String,
}

impl Fonte {
    pub fn github() -> Self {
        Self {
            consulta: "https://api.github.com/repos/edalcin/openJSONeditor/releases/latest".into(),
            instaladores: "https://github.com/edalcin/openJSONeditor/releases/download/".into(),
        }
    }
}

/// Versão publicada, mais nova que a instalada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versao {
    /// `X.Y.Z`.
    pub numero: String,
    url: String,
    tamanho: u64,
    sha256: String,
}

#[derive(Debug)]
pub enum FalhaAoAtualizar {
    Download(ErroDeDownload),
    /// A resposta não descreve um Release com versão `vX.Y.Z`.
    RespostaInesperada,
    /// O Release não traz um `.msi` deste repositório com um tamanho aceitável.
    SemInstalador,
    /// O GitHub não informou o SHA-256.
    SemDigest,
    /// O arquivo baixado não é o publicado.
    NaoConfere,
}

impl From<ErroDeDownload> for FalhaAoAtualizar {
    fn from(erro: ErroDeDownload) -> Self {
        Self::Download(erro)
    }
}

/// Consulta a última versão publicada. Devolve `None` se ela não for mais nova que `instalada`.
///
/// Uma versão instalada com sufixo, como `1.2.0-dev (abc1234)`, é anterior a `1.2.0`. Bloqueia até
/// terminar.
pub fn procurar(
    fonte: &Fonte,
    instalada: &str,
    cancelar: &AtomicBool,
) -> Result<Option<Versao>, FalhaAoAtualizar> {
    let mut resposta = winhttp::Resposta::abrir(&fonte.consulta, cancelar)?;
    let mut json = Vec::new();
    loop {
        let bloco = resposta.ler(cancelar)?;
        if bloco.is_empty() {
            break;
        }
        json.extend_from_slice(bloco);
        if json.len() as u64 > CONSULTA_MAXIMA {
            return Err(FalhaAoAtualizar::RespostaInesperada);
        }
    }
    interpretar(&json, fonte, instalada)
}

fn interpretar(
    json: &[u8],
    fonte: &Fonte,
    instalada: &str,
) -> Result<Option<Versao>, FalhaAoAtualizar> {
    let release: Value =
        serde_json::from_slice(json).map_err(|_| FalhaAoAtualizar::RespostaInesperada)?;
    let numero = release["tag_name"].as_str().and_then(|tag| tag.strip_prefix('v'));
    let (Some(numero), Some(publicada)) = (numero, numero.and_then(numeros)) else {
        return Err(FalhaAoAtualizar::RespostaInesperada);
    };
    let (base, em_desenvolvimento) = match instalada.split_once('-') {
        Some((base, _)) => (base, true),
        None => (instalada, false),
    };
    if let Some(atual) = numeros(base)
        && (publicada < atual || publicada == atual && !em_desenvolvimento)
    {
        return Ok(None);
    }
    let instalador = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|arquivo| arquivo["name"].as_str().is_some_and(|nome| nome.ends_with(".msi")))
        .ok_or(FalhaAoAtualizar::SemInstalador)?;
    let url = instalador["browser_download_url"]
        .as_str()
        .filter(|url| url.starts_with(&fonte.instaladores))
        .ok_or(FalhaAoAtualizar::SemInstalador)?;
    let tamanho = instalador["size"]
        .as_u64()
        .filter(|tamanho| *tamanho <= INSTALADOR_MAXIMO)
        .ok_or(FalhaAoAtualizar::SemInstalador)?;
    let sha256 = instalador["digest"]
        .as_str()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|sha256| sha256.len() == 64)
        .ok_or(FalhaAoAtualizar::SemDigest)?;
    Ok(Some(Versao {
        numero: numero.into(),
        url: url.into(),
        tamanho,
        sha256: sha256.to_ascii_lowercase(),
    }))
}

/// Lê `X.Y.Z`, só com algarismos: o número também entra no nome de um arquivo.
fn numeros(versao: &str) -> Option<[u32; 3]> {
    let partes: Option<Vec<u32>> = versao
        .split('.')
        .map(|parte| parte.bytes().all(|b| b.is_ascii_digit()).then(|| parte.parse().ok())?)
        .collect();
    partes?.try_into().ok()
}

/// Baixa o instalador de `versao` para `pasta` e devolve o caminho depois de conferir o SHA-256.
///
/// Bloqueia até terminar. Em qualquer falha, nada fica no disco.
pub fn baixar_instalador(
    versao: &Versao,
    pasta: &Path,
    cancelar: &AtomicBool,
    progresso: impl FnMut(Progresso),
) -> Result<PathBuf, FalhaAoAtualizar> {
    fs::create_dir_all(pasta).map_err(ErroDeDownload::Disco)?;
    let destino = pasta.join(format!("openJSONeditor-{}.msi", versao.numero));
    baixar_ate(&versao.url, &destino, versao.tamanho, cancelar, progresso)?;
    // Confere o que está no disco, que é o que será instalado.
    let sha256 = fs::read(&destino).and_then(|conteudo| instalador::sha256(&conteudo));
    match sha256 {
        Ok(sha256) if sha256 == versao.sha256 => Ok(destino),
        resultado => {
            let _ = fs::remove_file(&destino);
            Err(match resultado {
                Ok(_) => FalhaAoAtualizar::NaoConfere,
                Err(erro) => ErroDeDownload::Disco(erro).into(),
            })
        }
    }
}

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
    /// O arquivo é maior do que o esperado.
    GrandeDemais,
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
    progresso: impl FnMut(Progresso),
) -> Result<(), ErroDeDownload> {
    baixar_ate(url, destino, u64::MAX, cancelar, progresso)
}

fn baixar_ate(
    url: &str,
    destino: &Path,
    limite: u64,
    cancelar: &AtomicBool,
    mut progresso: impl FnMut(Progresso),
) -> Result<(), ErroDeDownload> {
    let mut resposta = winhttp::Resposta::abrir(url, cancelar)?;
    let mut arquivo = File::create(destino).map_err(ErroDeDownload::Disco)?;
    let resultado = copiar(&mut resposta, &mut arquivo, limite, cancelar, &mut progresso);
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
    limite: u64,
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
        if recebidos + bloco.len() as u64 > limite {
            return Err(ErroDeDownload::GrandeDemais);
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
