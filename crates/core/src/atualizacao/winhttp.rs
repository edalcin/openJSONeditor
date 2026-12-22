//! Leitura de uma resposta HTTP pelo WinHTTP, com os certificados e o proxy do sistema.
//!
//! O WinHTTP roda em modo assíncrono, e as funções daqui esperam pelos avisos dele. No modo
//! síncrono, uma chamada parada na rede não pode ser cancelada com segurança por outra thread.
#![allow(unsafe_code)]

use super::ErroDeDownload;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    slice,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::Duration,
};
use windows_sys::{
    Win32::{Foundation::GetLastError, Networking::WinHttp::*},
    core::w,
};

const BLOCO: usize = 64 * 1024;
const INTERVALO_DO_CANCELAMENTO: Duration = Duration::from_millis(50);
const TEMPO_LIMITE_MS: i32 = 30_000;

enum Aviso {
    /// A operação pedida terminou. Em uma leitura, traz a quantidade de bytes.
    Pronto(u32),
    Falha(u32),
}

/// Sessão ou conexão do WinHTTP, fechada ao sair de escopo.
struct Handle(*mut c_void);

impl Handle {
    fn novo(handle: *mut c_void) -> Result<Self, ErroDeDownload> {
        if handle.is_null() { Err(ultimo_erro()) } else { Ok(Self(handle)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Pedido em andamento, com o buffer em que o WinHTTP escreve.
struct Pedido {
    handle: *mut c_void,
    avisos: Receiver<Aviso>,
    bloco: Vec<u8>,
}

impl Drop for Pedido {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        unsafe { WinHttpCloseHandle(self.handle) };
        // `ao_avisar` solta o `Sender` no último aviso do handle. Só depois disso o WinHTTP deixa
        // de escrever em `bloco`, que pode então ser liberado.
        while self.avisos.recv().is_ok() {}
    }
}

/// Resposta com código 200, pronta para ser lida.
pub(super) struct Resposta {
    // A ordem importa: o pedido fecha antes da conexão, e a conexão antes da sessão.
    pedido: Pedido,
    _conexao: Handle,
    _sessao: Handle,
}

impl Resposta {
    pub(super) fn abrir(url: &str, cancelar: &AtomicBool) -> Result<Self, ErroDeDownload> {
        let endereco = Endereco::ler(url)?;

        // SAFETY: os textos são constantes terminadas em zero; os ponteiros nulos são opcionais.
        let sessao = Handle::novo(unsafe {
            WinHttpOpen(
                w!("openJSONeditor"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                WINHTTP_FLAG_ASYNC,
            )
        })?;
        // SAFETY: `sessao` é um handle válido.
        conferir(unsafe {
            WinHttpSetTimeouts(
                sessao.0,
                TEMPO_LIMITE_MS,
                TEMPO_LIMITE_MS,
                TEMPO_LIMITE_MS,
                TEMPO_LIMITE_MS,
            )
        })?;
        // SAFETY: `sessao` é válida e `servidor` termina em zero.
        let conexao = Handle::novo(unsafe {
            WinHttpConnect(sessao.0, endereco.servidor.as_ptr(), endereco.porta, 0)
        })?;
        let mut pedido = Pedido::novo(&conexao, &endereco)?;

        // SAFETY: o handle é válido, e o pedido não tem cabeçalhos extras nem corpo.
        conferir(unsafe { WinHttpSendRequest(pedido.handle, null(), 0, null(), 0, 0, 0) })?;
        pedido.esperar(cancelar)?;
        // SAFETY: o handle é válido, e o envio já terminou.
        conferir(unsafe { WinHttpReceiveResponse(pedido.handle, null_mut()) })?;
        pedido.esperar(cancelar)?;

        match pedido.cabecalho(WINHTTP_QUERY_STATUS_CODE).unwrap_or_default() {
            200 => Ok(Self { pedido, _conexao: conexao, _sessao: sessao }),
            codigo => Err(ErroDeDownload::Resposta(codigo as u32)),
        }
    }

    /// Tamanho anunciado pelo servidor.
    pub(super) fn tamanho(&self) -> Option<u64> {
        self.pedido.cabecalho(WINHTTP_QUERY_CONTENT_LENGTH)
    }

    /// Próximo trecho da resposta. Vem vazio no fim.
    pub(super) fn ler(&mut self, cancelar: &AtomicBool) -> Result<&[u8], ErroDeDownload> {
        let pedido = &mut self.pedido;
        // SAFETY: `bloco` tem `BLOCO` bytes e só é liberado depois do último aviso do handle.
        conferir(unsafe {
            WinHttpReadData(
                pedido.handle,
                pedido.bloco.as_mut_ptr().cast(),
                BLOCO as u32,
                null_mut(),
            )
        })?;
        let lidos = pedido.esperar(cancelar)? as usize;
        Ok(&pedido.bloco[..lidos])
    }
}

impl Pedido {
    fn novo(conexao: &Handle, endereco: &Endereco) -> Result<Self, ErroDeDownload> {
        let opcoes = if endereco.https { WINHTTP_FLAG_SECURE } else { 0 };
        // SAFETY: `conexao` é válida, os textos terminam em zero e os nulos são opcionais.
        let handle = Handle::novo(unsafe {
            WinHttpOpenRequest(
                conexao.0,
                w!("GET"),
                endereco.caminho.as_ptr(),
                null(),
                null(),
                null(),
                opcoes,
            )
        })?;

        let (envio, avisos) = channel();
        let contexto = Box::into_raw(Box::new(envio));
        // SAFETY: o valor do contexto é copiado durante a chamada, e `ao_avisar` tem a assinatura
        // exigida.
        let configurado = unsafe {
            let valor = contexto as usize;
            WinHttpSetOption(
                handle.0,
                WINHTTP_OPTION_CONTEXT_VALUE,
                (&raw const valor).cast(),
                size_of::<usize>() as u32,
            ) != 0
                // A função devolve o callback anterior, ou -1 em caso de falha.
                && WinHttpSetStatusCallback(
                    handle.0,
                    Some(ao_avisar),
                    WINHTTP_CALLBACK_FLAG_ALL_NOTIFICATIONS,
                    0,
                )
                .is_none()
        };
        if !configurado {
            let erro = ultimo_erro();
            // SAFETY: sem o callback, ninguém mais usa o contexto criado acima.
            drop(unsafe { Box::from_raw(contexto) });
            return Err(erro);
        }

        let pedido = Self { handle: handle.0, avisos, bloco: vec![0; BLOCO] };
        // Daqui em diante quem fecha o handle é `Pedido`.
        std::mem::forget(handle);
        Ok(pedido)
    }

    /// Espera o fim da operação pedida, atento ao cancelamento.
    fn esperar(&mut self, cancelar: &AtomicBool) -> Result<u32, ErroDeDownload> {
        loop {
            if cancelar.load(Ordering::Relaxed) {
                return Err(ErroDeDownload::Cancelado);
            }
            match self.avisos.recv_timeout(INTERVALO_DO_CANCELAMENTO) {
                Ok(Aviso::Pronto(quantidade)) => return Ok(quantidade),
                Ok(Aviso::Falha(codigo)) => return Err(ErroDeDownload::Rede(codigo)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(ErroDeDownload::Rede(ERROR_WINHTTP_OPERATION_CANCELLED));
                }
            }
        }
    }

    /// Valor numérico de um cabeçalho da resposta.
    fn cabecalho(&self, qual: u32) -> Option<u64> {
        // Cabe o maior `u64` e o zero final.
        let mut texto = [0u16; 21];
        let mut bytes = size_of_val(&texto) as u32;
        // SAFETY: `bytes` informa o tamanho de `texto`, e os nulos são opcionais.
        let ok = unsafe {
            WinHttpQueryHeaders(
                self.handle,
                qual,
                null(),
                texto.as_mut_ptr().cast(),
                &mut bytes,
                null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        String::from_utf16_lossy(&texto[..bytes as usize / 2]).trim().parse().ok()
    }
}

/// Recebe os avisos do WinHTTP, em threads dele.
///
/// # Safety
///
/// `contexto` tem de ser zero ou o `Box<Sender<Aviso>>` criado em [`Pedido::novo`].
unsafe extern "system" fn ao_avisar(
    _: *mut c_void,
    contexto: usize,
    situacao: u32,
    dados: *mut c_void,
    tamanho: u32,
) {
    let contexto = contexto as *mut Sender<Aviso>;
    if contexto.is_null() {
        return;
    }
    if situacao == WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING {
        // SAFETY: este é o último aviso do handle, então o contexto é liberado uma única vez.
        drop(unsafe { Box::from_raw(contexto) });
        return;
    }
    let aviso = match situacao {
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
        | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => Aviso::Pronto(0),
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE => Aviso::Pronto(tamanho),
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            // SAFETY: neste aviso, `dados` aponta para um `WINHTTP_ASYNC_RESULT`.
            Aviso::Falha(unsafe { (*dados.cast::<WINHTTP_ASYNC_RESULT>()).dwError })
        }
        _ => return,
    };
    // SAFETY: o contexto só é liberado no último aviso. O envio só falha se ninguém mais espera.
    let _ = unsafe { &*contexto }.send(aviso);
}

/// Partes da URL, em UTF-16 terminado em zero.
struct Endereco {
    https: bool,
    servidor: Vec<u16>,
    porta: u16,
    caminho: Vec<u16>,
}

impl Endereco {
    fn ler(url: &str) -> Result<Self, ErroDeDownload> {
        let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
        // Tamanho diferente de zero com ponteiro nulo pede a posição da parte dentro da URL.
        let mut partes = URL_COMPONENTS {
            dwStructSize: size_of::<URL_COMPONENTS>() as u32,
            dwHostNameLength: u32::MAX,
            dwUrlPathLength: u32::MAX,
            dwExtraInfoLength: u32::MAX,
            ..Default::default()
        };
        // SAFETY: `url` termina em zero, e `partes` está inicializada como a função exige.
        if unsafe { WinHttpCrackUrl(url.as_ptr(), 0, 0, &mut partes) } == 0 {
            return Err(ErroDeDownload::UrlInvalida);
        }
        let parte = |inicio: *mut u16, tamanho: u32| -> &[u16] {
            if inicio.is_null() {
                return &[];
            }
            // SAFETY: o WinHTTP devolve trechos de `url`, que vive até o fim desta função.
            unsafe { slice::from_raw_parts(inicio, tamanho as usize) }
        };
        let servidor = parte(partes.lpszHostName, partes.dwHostNameLength);
        let https = partes.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
        if !https && String::from_utf16_lossy(servidor) != "127.0.0.1" {
            return Err(ErroDeDownload::UrlInsegura);
        }
        Ok(Self {
            https,
            servidor: [servidor, &[0]].concat(),
            porta: partes.nPort,
            caminho: [
                parte(partes.lpszUrlPath, partes.dwUrlPathLength),
                parte(partes.lpszExtraInfo, partes.dwExtraInfoLength),
                &[0],
            ]
            .concat(),
        })
    }
}

fn conferir(ok: i32) -> Result<(), ErroDeDownload> {
    if ok == 0 { Err(ultimo_erro()) } else { Ok(()) }
}

fn ultimo_erro() -> ErroDeDownload {
    // SAFETY: só lê o último erro da thread atual.
    ErroDeDownload::Rede(unsafe { GetLastError() })
}
