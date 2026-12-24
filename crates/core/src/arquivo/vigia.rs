#![allow(unsafe_code)]

use std::{
    io,
    os::windows::{
        ffi::OsStrExt as _,
        io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle},
    },
    path::Path,
    ptr::null,
    sync::Arc,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0},
    Storage::FileSystem::{
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
        FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
    },
    System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects},
};

/// Menor tempo entre dois avisos, para uma pasta que muda sem parar.
const INTERVALO: Duration = Duration::from_millis(100);

/// Vigia uma pasta até ser descartado.
pub struct Vigia {
    parar: Arc<OwnedHandle>,
}

impl Drop for Vigia {
    fn drop(&mut self) {
        // SAFETY: o evento continua aberto enquanto `parar` existe.
        unsafe { SetEvent(self.parar.as_raw_handle()) };
    }
}

/// Chama `avisar` quando algum arquivo da pasta muda, sem dizer qual, e uma vez ao começar.
///
/// Não espera pela pasta, que pode estar em uma rede lenta. Se ela não pode ser vigiada, ou deixa
/// de existir, os avisos param.
pub fn vigiar(pasta: &Path, avisar: impl Fn() + Send + 'static) -> io::Result<Vigia> {
    // SAFETY: os ponteiros são opcionais. O evento é manual e começa desligado.
    let evento = unsafe { CreateEventW(null(), 1, 0, null()) };
    if evento.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: o evento acabou de ser criado e não tem outro dono.
    let parar = Arc::new(unsafe { OwnedHandle::from_raw_handle(evento) });
    let pasta: Vec<u16> = pasta.as_os_str().encode_wide().chain([0]).collect();
    std::thread::Builder::new().spawn({
        let parar = parar.clone();
        move || esperar_mudancas(&pasta, &parar, avisar)
    })?;
    Ok(Vigia { parar })
}

fn esperar_mudancas(pasta: &[u16], parar: &OwnedHandle, avisar: impl Fn()) {
    let filtro =
        FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
    // SAFETY: a pasta termina em zero e vive durante a chamada.
    let mudanca = unsafe { FindFirstChangeNotificationW(pasta.as_ptr(), 0, filtro) };
    if mudanca == INVALID_HANDLE_VALUE {
        return;
    }
    let esperados = [parar.as_raw_handle(), mudanca];
    loop {
        avisar();
        std::thread::sleep(INTERVALO);
        // SAFETY: os dois identificadores continuam abertos até o fim da função.
        let sinal = unsafe { WaitForMultipleObjects(2, esperados.as_ptr(), 0, INFINITE) };
        // Rearma antes de avisar, para não perder o que mudar durante o aviso.
        // SAFETY: `mudanca` continua aberto.
        if sinal != WAIT_OBJECT_0 + 1 || unsafe { FindNextChangeNotification(mudanca) } == 0 {
            break;
        }
    }
    // SAFETY: `mudanca` está aberto e não é mais usado.
    unsafe { FindCloseChangeNotification(mudanca) };
}
