//! Leitura e gravação dos arquivos do usuário, com a codificação original.

mod vigia;
mod windows;

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read as _, Write as _},
    os::windows::fs::MetadataExt as _,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

pub use vigia::{Vigia, vigiar};

/// Maior arquivo que o aplicativo abre, em bytes.
pub const TAMANHO_MAXIMO: u64 = 512 * 1024 * 1024;

const BOM_UTF8: &[u8] = &[0xEF, 0xBB, 0xBF];
const BOM_UTF16_LE: &[u8] = &[0xFF, 0xFE];
const BOM_UTF16_BE: &[u8] = &[0xFE, 0xFF];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Codificacao {
    #[default]
    Utf8,
    Utf8ComBom,
    /// UTF-16 com BOM, com o byte menos significativo primeiro.
    Utf16Le,
    /// UTF-16 com BOM, com o byte mais significativo primeiro.
    Utf16Be,
}

/// Texto de um arquivo, sem o BOM.
#[derive(Debug, PartialEq, Eq)]
pub struct Lido {
    pub texto: String,
    pub codificacao: Codificacao,
}

/// Como o arquivo estava no disco, para saber se outro programa o mudou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versao {
    pub(crate) tamanho: u64,
    /// Data da última gravação, como o Windows a informa. Zero se não é conhecida.
    pub(crate) modificado: u64,
    pub(crate) resumo: u64,
}

impl Versao {
    /// Do arquivo que acabou de ser gravado com estes bytes.
    pub fn gravada(caminho: &Path, bytes: &[u8]) -> Self {
        let tamanho = bytes.len() as u64;
        // Com outro tamanho, alguém já mudou o arquivo de novo, e a data não é a desta gravação.
        let dados = fs::metadata(caminho).ok().filter(|dados| dados.len() == tamanho);
        let modificado = dados.map_or(0, |dados| dados.last_write_time());
        Self { tamanho, modificado, resumo: resumir(RESUMO_VAZIO, bytes) }
    }

    pub fn mesmo_conteudo(&self, outra: &Self) -> bool {
        (self.tamanho, self.resumo) == (outra.tamanho, outra.resumo)
    }
}

/// Resultado de [`conferir`].
#[derive(Debug, PartialEq, Eq)]
pub enum Conferencia {
    /// Tamanho e data não mudaram.
    Igual,
    /// O arquivo foi apagado, movido ou está em uma unidade desconectada.
    Ausente,
    /// Não dá para saber agora. Outro programa pode estar gravando.
    Inacessivel,
    /// Foi gravado de novo, talvez com o mesmo conteúdo. O Texto só vem se está em uma
    /// [`Codificacao`] aceita e não passa do limite pedido.
    Regravado(Versao, Option<Lido>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FalhaAoAbrir {
    /// Passa de [`TAMANHO_MAXIMO`].
    GrandeDemais,
    /// Não é UTF-8 nem UTF-16 com BOM.
    OutraCodificacao,
    Acesso(Motivo),
}

/// Por que o Windows recusou o acesso a um arquivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    SomenteLeitura,
    SemPermissao,
    /// Outro programa está usando o arquivo.
    EmUso,
    NaoEncontrado,
    DiscoCheio,
    /// Código do erro do Windows, se houver.
    Outro(Option<i32>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FalhaAoGravar {
    pub motivo: Motivo,
    /// Cópia do conteúdo novo, quando o arquivo original pode ter ficado incompleto.
    pub recuperado: Option<PathBuf>,
}

impl From<io::Error> for Motivo {
    fn from(erro: io::Error) -> Self {
        // Códigos de `winerror.h`.
        match erro.raw_os_error() {
            Some(5) => Self::SemPermissao,
            Some(19) => Self::SomenteLeitura,
            Some(32 | 33) => Self::EmUso,
            Some(2 | 3 | 15 | 53 | 67) => Self::NaoEncontrado,
            Some(39 | 112) => Self::DiscoCheio,
            codigo => Self::Outro(codigo),
        }
    }
}

impl From<io::Error> for FalhaAoGravar {
    fn from(erro: io::Error) -> Self {
        Self { motivo: erro.into(), recuperado: None }
    }
}

pub fn ler(caminho: &Path) -> Result<Lido, FalhaAoAbrir> {
    abrir(caminho).map(|(lido, _)| lido)
}

/// Lê o arquivo e a [`Versao`] que servirá para saber se ele mudou.
pub fn abrir(caminho: &Path) -> Result<(Lido, Versao), FalhaAoAbrir> {
    let (bytes, versao) = ler_bytes(caminho)?;
    let lido = decodificar(bytes).ok_or(FalhaAoAbrir::OutraCodificacao)?;
    Ok((lido, versao))
}

fn ler_bytes(caminho: &Path) -> Result<(Vec<u8>, Versao), FalhaAoAbrir> {
    let acesso = |erro: io::Error| FalhaAoAbrir::Acesso(erro.into());
    let arquivo = File::open(caminho).map_err(acesso)?;
    // Antes da leitura: uma gravação durante ela deixa a data diferente.
    let dados = arquivo.metadata().map_err(acesso)?;
    if dados.len() > TAMANHO_MAXIMO {
        return Err(FalhaAoAbrir::GrandeDemais);
    }
    let mut bytes = Vec::with_capacity(dados.len() as usize + 1);
    // O arquivo pode crescer durante a leitura: vale o que foi lido, não o tamanho informado.
    arquivo.take(TAMANHO_MAXIMO + 1).read_to_end(&mut bytes).map_err(acesso)?;
    if bytes.len() as u64 > TAMANHO_MAXIMO {
        return Err(FalhaAoAbrir::GrandeDemais);
    }
    let versao = Versao {
        tamanho: bytes.len() as u64,
        modificado: dados.last_write_time(),
        resumo: resumir(RESUMO_VAZIO, &bytes),
    };
    Ok((bytes, versao))
}

/// Compara o arquivo com a última versão vista. Só o lê se o tamanho ou a data mudou.
///
/// Acima de `limite`, em bytes, o Texto não é devolvido.
pub fn conferir(caminho: &Path, vista: Option<&Versao>, limite: u64) -> Conferencia {
    let dados = match fs::metadata(caminho) {
        Ok(dados) => dados,
        Err(erro) if erro.kind() == io::ErrorKind::NotFound => return Conferencia::Ausente,
        Err(_) => return Conferencia::Inacessivel,
    };
    let atual = (dados.len(), dados.last_write_time());
    if vista.is_some_and(|vista| (vista.tamanho, vista.modificado) == atual) {
        return Conferencia::Igual;
    }
    if dados.len() <= limite.min(TAMANHO_MAXIMO) {
        match ler_bytes(caminho) {
            Ok((bytes, versao)) => return Conferencia::Regravado(versao, decodificar(bytes)),
            // Cresceu durante a leitura.
            Err(FalhaAoAbrir::GrandeDemais) => {}
            Err(_) => return Conferencia::Inacessivel,
        }
    }
    match versao_no_disco(caminho) {
        Ok(versao) => Conferencia::Regravado(versao, None),
        Err(_) => Conferencia::Inacessivel,
    }
}

/// O arquivo existe e tem outro conteúdo, diferente de todas as versões conhecidas.
///
/// Na dúvida, responde que sim: quem pergunta está prestes a gravar por cima.
pub fn mudou(caminho: &Path, conhecidas: &[Versao]) -> bool {
    let Ok(dados) = fs::metadata(caminho) else { return false };
    let atual = (dados.len(), dados.last_write_time());
    if conhecidas.iter().any(|versao| (versao.tamanho, versao.modificado) == atual) {
        return false;
    }
    let Ok(atual) = versao_no_disco(caminho) else { return true };
    !conhecidas.iter().any(|versao| versao.mesmo_conteudo(&atual))
}

/// Lê aos poucos, sem guardar o conteúdo.
fn versao_no_disco(caminho: &Path) -> io::Result<Versao> {
    let mut arquivo = File::open(caminho)?;
    let modificado = arquivo.metadata()?.last_write_time();
    let mut versao = Versao { tamanho: 0, modificado, resumo: RESUMO_VAZIO };
    let mut parte = vec![0; 1024 * 1024];
    loop {
        let lidos = arquivo.read(&mut parte)?;
        if lidos == 0 {
            return Ok(versao);
        }
        versao.tamanho += lidos as u64;
        versao.resumo = resumir(versao.resumo, &parte[..lidos]);
    }
}

const RESUMO_VAZIO: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a. É gravado nos Rascunhos: o resultado não pode depender da versão do Rust.
fn resumir(resumo: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(resumo, |resumo, &byte| {
        (resumo ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Caminho que identifica o arquivo, seja qual for a forma usada para chegar a ele: maiúsculas,
/// link ou unidade de rede mapeada.
pub fn identidade(caminho: &Path) -> PathBuf {
    if let Ok(real) = fs::canonicalize(caminho) {
        return real;
    }
    // O arquivo ainda não existe, mas a pasta sim.
    match (caminho.parent().and_then(|pasta| fs::canonicalize(pasta).ok()), caminho.file_name()) {
        (Some(pasta), Some(nome)) => pasta.join(nome),
        _ => caminho.to_owned(),
    }
}

/// Compara sem diferenciar maiúsculas, como o Windows.
pub fn mesmo_caminho(a: &Path, b: &Path) -> bool {
    a.as_os_str() == b.as_os_str()
        || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Devolve `None` se os bytes não estão em uma [`Codificacao`] aceita.
pub fn decodificar(mut bytes: Vec<u8>) -> Option<Lido> {
    let (texto, codificacao) = if let Some(resto) = bytes.strip_prefix(BOM_UTF16_LE) {
        // O BOM do UTF-32 começa com o do UTF-16.
        if resto.starts_with(&[0, 0]) {
            return None;
        }
        (de_utf16(resto, u16::from_le_bytes)?, Codificacao::Utf16Le)
    } else if let Some(resto) = bytes.strip_prefix(BOM_UTF16_BE) {
        (de_utf16(resto, u16::from_be_bytes)?, Codificacao::Utf16Be)
    } else if bytes.starts_with(BOM_UTF8) {
        bytes.drain(..BOM_UTF8.len());
        (String::from_utf8(bytes).ok()?, Codificacao::Utf8ComBom)
    } else if bytes.iter().take(4).any(|&byte| byte == 0) {
        // Nenhum JSON começa assim: é UTF-16 ou UTF-32 sem BOM.
        return None;
    } else {
        (String::from_utf8(bytes).ok()?, Codificacao::Utf8)
    };
    Some(Lido { texto, codificacao })
}

fn de_utf16(bytes: &[u8], unidade: fn([u8; 2]) -> u16) -> Option<String> {
    let (pares, sobra) = bytes.as_chunks::<2>();
    if !sobra.is_empty() {
        return None;
    }
    char::decode_utf16(pares.iter().map(|&par| unidade(par))).collect::<Result<_, _>>().ok()
}

/// Bytes do arquivo, com o BOM da codificação.
pub fn codificar(texto: String, codificacao: Codificacao) -> Vec<u8> {
    let utf16 = |bom: &[u8], bytes: fn(u16) -> [u8; 2]| {
        let mut saida = bom.to_vec();
        saida.extend(texto.encode_utf16().flat_map(bytes));
        saida
    };
    match codificacao {
        Codificacao::Utf8 => texto.into_bytes(),
        Codificacao::Utf8ComBom => [BOM_UTF8, texto.as_bytes()].concat(),
        Codificacao::Utf16Le => utf16(BOM_UTF16_LE, u16::to_le_bytes),
        Codificacao::Utf16Be => utf16(BOM_UTF16_BE, u16::to_be_bytes),
    }
}

/// Grava o arquivo inteiro sem deixar o original pela metade.
///
/// Escreve um temporário na mesma pasta e o troca pelo original. Se a troca não é possível, guarda
/// uma cópia na pasta `recuperacao` e só então grava direto no original.
pub fn gravar(caminho: &Path, bytes: &[u8], recuperacao: &Path) -> Result<(), FalhaAoGravar> {
    // Troca o arquivo apontado por um link, e não o link.
    let destino = fs::canonicalize(caminho).unwrap_or_else(|_| caminho.to_owned());
    match fs::metadata(&destino) {
        Ok(dados) if dados.permissions().readonly() => {
            return Err(FalhaAoGravar { motivo: Motivo::SomenteLeitura, recuperado: None });
        }
        Ok(_) => {}
        Err(erro) if erro.kind() == io::ErrorKind::NotFound => {
            return Ok(criar(&destino, bytes)?);
        }
        Err(erro) => return Err(erro.into()),
    }

    let escrever = |arquivo: &mut File| arquivo.write_all(bytes);
    if let Ok(temporario) = escrever_novo(pasta_de(&destino), escrever) {
        if windows::trocar(&destino, &temporario).is_ok() {
            return Ok(());
        }
        // Uma troca interrompida pode ter tirado o original do lugar.
        if !destino.exists() {
            return fs::rename(&temporario, &destino).map_err(|erro| FalhaAoGravar {
                motivo: erro.into(),
                recuperado: Some(temporario),
            });
        }
        let _ = fs::remove_file(temporario);
    }
    gravar_direto(&destino, bytes, recuperacao)
}

fn criar(destino: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporario = escrever_novo(pasta_de(destino), |arquivo| arquivo.write_all(bytes))?;
    fs::rename(&temporario, destino).inspect_err(|_| {
        let _ = fs::remove_file(&temporario);
    })
}

fn gravar_direto(destino: &Path, bytes: &[u8], recuperacao: &Path) -> Result<(), FalhaAoGravar> {
    // Sem truncar ao abrir: se a abertura falha, o original continua intacto.
    let mut arquivo = OpenOptions::new().write(true).open(destino)?;
    fs::create_dir_all(recuperacao)?;
    let copia = escrever_novo(recuperacao, |arquivo| arquivo.write_all(bytes))?;
    let resultado = arquivo
        .write_all(bytes)
        .and_then(|()| arquivo.set_len(bytes.len() as u64))
        .and_then(|()| arquivo.sync_all());
    match resultado {
        Ok(()) => {
            let _ = fs::remove_file(copia);
            Ok(())
        }
        Err(erro) => Err(FalhaAoGravar { motivo: erro.into(), recuperado: Some(copia) }),
    }
}

fn pasta_de(arquivo: &Path) -> &Path {
    arquivo.parent().unwrap_or(Path::new("."))
}

/// Cria na pasta um arquivo de nome único, já gravado em disco.
pub(crate) fn escrever_novo(
    pasta: &Path,
    escrever: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<PathBuf> {
    static PROXIMO: AtomicU32 = AtomicU32::new(0);
    let (caminho, mut arquivo) = loop {
        let numero = PROXIMO.fetch_add(1, Ordering::Relaxed);
        let nome = format!("~openJSONeditor-{}-{numero}.tmp", std::process::id());
        let caminho = pasta.join(nome);
        match OpenOptions::new().write(true).create_new(true).open(&caminho) {
            Ok(arquivo) => break (caminho, arquivo),
            Err(erro) if erro.kind() == io::ErrorKind::AlreadyExists => {}
            Err(erro) => return Err(erro),
        }
    };
    let resultado = escrever(&mut arquivo).and_then(|()| arquivo.sync_all());
    drop(arquivo);
    match resultado {
        Ok(()) => Ok(caminho),
        Err(erro) => {
            let _ = fs::remove_file(caminho);
            Err(erro)
        }
    }
}
