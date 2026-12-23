//! Instância única: uma segunda execução entrega os seus caminhos à primeira e termina.
//!
//! O *named pipe* faz os dois papéis: só um processo consegue criá-lo, e é por ele que os caminhos
//! chegam.

mod windows;

use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io::{self, Read as _, Write as _},
    os::windows::ffi::{OsStrExt as _, OsStringExt as _},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

/// Quanto uma segunda execução espera pela primeira, que pode estar abrindo ou fechando.
const ESPERA: Duration = Duration::from_secs(5);
/// Intervalo entre tentativas.
const INTERVALO: Duration = Duration::from_millis(50);
/// Maior mensagem aceita, em bytes. A linha de comando do Windows tem no máximo 64 KB.
const MENSAGEM_MAXIMA: usize = 1024 * 1024;
/// Resposta de quem recebeu os caminhos.
const RECEBIDO: u8 = 1;

pub enum Instancia {
    /// É a primeira, e recebe os caminhos das próximas.
    Primeira(Receptor),
    /// Os caminhos foram entregues à que já existe.
    Entregue,
    /// Não dá para falar com a outra, como quando ela roda como administrador.
    Isolada,
}

/// Entra como primeira instância dos dados em `perfil` ou entrega os caminhos à que já existe.
///
/// Os caminhos precisam ser absolutos, porque a outra instância pode estar em outra pasta.
pub fn entrar(perfil: &Path, caminhos: &[PathBuf]) -> Instancia {
    let nome = nome_do_pipe(perfil);
    let limite = Instant::now() + ESPERA;
    loop {
        match windows::criar(&nome) {
            Ok(pipe) => return Instancia::Primeira(Receptor { pipe }),
            Err(erro) if !windows::ja_existe(&erro) => return Instancia::Isolada,
            Err(_) => {}
        }
        match entregar_ate(limite, &nome, caminhos) {
            Ok(()) => return Instancia::Entregue,
            // Tentar de novo não muda de quem é o pipe.
            Err(erro) if erro.kind() == io::ErrorKind::PermissionDenied => {
                return Instancia::Isolada;
            }
            Err(_) if Instant::now() >= limite => return Instancia::Isolada,
            Err(_) => {}
        }
        std::thread::sleep(INTERVALO);
    }
}

pub struct Receptor {
    pipe: File,
}

impl Receptor {
    /// Espera a próxima execução e devolve os caminhos dela. Sem caminhos, ela só quer a janela.
    pub fn receber(&mut self) -> io::Result<Vec<PathBuf>> {
        loop {
            windows::esperar_cliente(&self.pipe)?;
            let caminhos = self.ler_pedido();
            windows::desligar_cliente(&self.pipe)?;
            // Quem desistiu no meio não derruba a recepção.
            if let Ok(caminhos) = caminhos {
                return Ok(caminhos);
            }
        }
    }

    fn ler_pedido(&mut self) -> io::Result<Vec<PathBuf>> {
        let mut tamanho = [0; 4];
        self.pipe.read_exact(&mut tamanho)?;
        let tamanho = u32::from_le_bytes(tamanho) as usize;
        if tamanho > MENSAGEM_MAXIMA {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut mensagem = vec![0; tamanho];
        self.pipe.read_exact(&mut mensagem)?;
        self.pipe.write_all(&[RECEBIDO])?;
        // Espera a leitura da resposta, que se perderia ao desligar.
        let _ = self.pipe.sync_all();
        Ok(decodificar(&mensagem))
    }
}

/// Entrega em outra thread, para que uma instância travada não prenda esta.
fn entregar_ate(limite: Instant, nome: &OsStr, caminhos: &[PathBuf]) -> io::Result<()> {
    let (envio, resposta) = mpsc::channel();
    let (nome, caminhos) = (nome.to_owned(), caminhos.to_owned());
    // Se o tempo acabar, a thread fica para trás e termina com o processo ou com a outra instância.
    std::thread::spawn(move || envio.send(entregar(&nome, &caminhos)));
    let espera = limite.saturating_duration_since(Instant::now());
    resposta.recv_timeout(espera).unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

fn entregar(nome: &OsStr, caminhos: &[PathBuf]) -> io::Result<()> {
    let mensagem = codificar(caminhos);
    if mensagem.len() > MENSAGEM_MAXIMA {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut pipe = windows::abrir(nome)?;
    // Outro usuário pode ter criado o pipe antes, para receber os caminhos.
    if !windows::do_mesmo_usuario(&pipe)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    windows::ceder_primeiro_plano(&pipe);
    pipe.write_all(&(mensagem.len() as u32).to_le_bytes())?;
    pipe.write_all(&mensagem)?;
    pipe.read_exact(&mut [0])
}

/// Um nome por perfil: outro usuário, ou outra pasta de dados, tem a sua própria instância.
fn nome_do_pipe(perfil: &Path) -> OsString {
    let mut nome = OsString::from(r"\\.\pipe\openJSONeditor-");
    // O nome não pode ter barra invertida.
    let unidades: Vec<u16> = perfil
        .as_os_str()
        .encode_wide()
        .map(|unidade| if unidade == u16::from(b'\\') { u16::from(b'/') } else { unidade })
        .collect();
    nome.push(OsString::from_wide(&unidades));
    nome
}

/// Caminhos em UTF-16, cada um terminado em zero, que nenhum caminho contém.
fn codificar(caminhos: &[PathBuf]) -> Vec<u8> {
    let unidades = caminhos.iter().flat_map(|caminho| caminho.as_os_str().encode_wide().chain([0]));
    unidades.flat_map(u16::to_le_bytes).collect()
}

fn decodificar(mensagem: &[u8]) -> Vec<PathBuf> {
    let (pares, _) = mensagem.as_chunks::<2>();
    let unidades: Vec<u16> = pares.iter().map(|&par| u16::from_le_bytes(par)).collect();
    let partes = unidades.split(|&unidade| unidade == 0).filter(|parte| !parte.is_empty());
    partes.map(|parte| OsString::from_wide(parte).into()).collect()
}
