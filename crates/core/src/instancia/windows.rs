#![allow(unsafe_code)]

use std::{
    ffi::OsStr,
    fs::{File, OpenOptions},
    io,
    os::windows::{
        ffi::OsStrExt as _,
        fs::OpenOptionsExt as _,
        io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle},
    },
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
            INVALID_HANDLE_VALUE, LocalFree,
        },
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
                SDDL_REVISION_1, SE_KERNEL_OBJECT,
            },
            EqualSid, GetTokenInformation, OWNER_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES,
            TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TokenOwner, TokenUser,
        },
        Storage::FileSystem::{
            FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
        },
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
            PIPE_REJECT_REMOTE_CLIENTS, PIPE_WAIT,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
        UI::WindowsAndMessaging::AllowSetForegroundWindow,
    },
    core::w,
};

const TAMANHO_DO_BUFFER: u32 = 4096;

/// Cria o pipe, que só pode existir uma vez e só aceita o próprio usuário, neste computador.
pub(super) fn criar(nome: &OsStr) -> io::Result<File> {
    let nome: Vec<u16> = nome.encode_wide().chain([0]).collect();
    let mut descritor = null_mut();
    // Acesso só para o dono, sem herdar nada.
    // SAFETY: o texto termina em zero, `descritor` recebe o resultado e o tamanho é opcional.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            w!("D:P(A;;GA;;;OW)"),
            SDDL_REVISION_1,
            &mut descritor,
            null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let seguranca = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descritor,
        bInheritHandle: 0,
    };
    // SAFETY: `nome` termina em zero, e ele, `seguranca` e `descritor` vivem durante a chamada.
    let pipe = unsafe {
        CreateNamedPipeW(
            nome.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            TAMANHO_DO_BUFFER,
            TAMANHO_DO_BUFFER,
            0,
            &seguranca,
        )
    };
    // Lido antes de `LocalFree`, que pode trocá-lo.
    let erro = io::Error::last_os_error();
    // SAFETY: o descritor foi alocado pela conversão e não é mais usado.
    unsafe { LocalFree(descritor) };
    if pipe == INVALID_HANDLE_VALUE {
        return Err(erro);
    }
    // SAFETY: o handle é válido e só este `File` o possui.
    Ok(unsafe { File::from_raw_handle(pipe) })
}

/// A criação falhou porque outro processo já tem o pipe.
pub(super) fn ja_existe(erro: &io::Error) -> bool {
    let codigo = erro.raw_os_error().map(|codigo| codigo as u32);
    matches!(codigo, Some(ERROR_ACCESS_DENIED | ERROR_PIPE_BUSY))
}

pub(super) fn esperar_cliente(pipe: &File) -> io::Result<()> {
    // SAFETY: o handle é válido, e o pipe não é assíncrono, o que dispensa o `OVERLAPPED`.
    if unsafe { ConnectNamedPipe(pipe.as_raw_handle(), null_mut()) } != 0 {
        return Ok(());
    }
    let erro = io::Error::last_os_error();
    match erro.raw_os_error().map(|codigo| codigo as u32) {
        // Chegou antes da espera, e pode até já ter saído.
        Some(ERROR_PIPE_CONNECTED | ERROR_NO_DATA) => Ok(()),
        _ => Err(erro),
    }
}

pub(super) fn desligar_cliente(pipe: &File) -> io::Result<()> {
    // SAFETY: o handle é válido.
    if unsafe { DisconnectNamedPipe(pipe.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn abrir(nome: &OsStr) -> io::Result<File> {
    // Quem criou o pipe pode saber quem é o cliente, mas não agir em nome dele.
    OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(nome)
}

/// O dono do pipe é este usuário ou, em um processo de administrador, o dono padrão do que ele cria.
pub(super) fn do_mesmo_usuario(pipe: &File) -> io::Result<bool> {
    let mut token = null_mut();
    // SAFETY: o pseudo-handle do processo é sempre válido, e `token` recebe o resultado.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: o handle é válido e só esta variável o possui.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let usuario = informacao(&token, TokenUser)?;
    let dono_padrao = informacao(&token, TokenOwner)?;

    let mut dono = null_mut();
    let mut descritor = null_mut();
    // SAFETY: o handle é válido, `dono` e `descritor` recebem o resultado, e o resto é opcional.
    let erro = unsafe {
        GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut dono,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descritor,
        )
    };
    if erro != 0 {
        return Err(io::Error::from_raw_os_error(erro as i32));
    }
    let igual = [&usuario, &dono_padrao].into_iter().any(|informacao| {
        // SAFETY: `TOKEN_USER` e `TOKEN_OWNER` começam com o ponteiro do SID, que aponta para o
        // próprio buffer, alinhado e ainda vivo. `dono` aponta para `descritor`, ainda alocado.
        !dono.is_null() && unsafe { EqualSid(informacao.as_ptr().cast::<PSID>().read(), dono) } != 0
    });
    // SAFETY: o descritor foi alocado por `GetSecurityInfo` e não é mais usado.
    unsafe { LocalFree(descritor) };
    Ok(igual)
}

/// Informação do token, em um buffer alinhado para ponteiros.
fn informacao(token: &OwnedHandle, classe: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<usize>> {
    let mut tamanho = 0;
    // SAFETY: com o buffer nulo e tamanho zero, a função só informa o tamanho necessário.
    unsafe { GetTokenInformation(token.as_raw_handle(), classe, null_mut(), 0, &mut tamanho) };
    // Com sobra, para que o ponteiro do começo caiba mesmo em uma falha.
    let mut buffer = vec![0usize; tamanho as usize / size_of::<usize>() + 1];
    // SAFETY: `buffer` tem ao menos `tamanho` bytes e vive durante a chamada.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            classe,
            buffer.as_mut_ptr().cast(),
            tamanho,
            &mut tamanho,
        )
    };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(buffer) }
}

/// Deixa o dono do pipe trazer a sua janela para a frente, o que o Windows só permite a quem o
/// usuário acabou de acionar.
pub(super) fn ceder_primeiro_plano(pipe: &File) {
    let mut processo = 0;
    // SAFETY: o handle é válido e `processo` recebe o resultado.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut processo) } != 0 {
        // SAFETY: só recebe um número de processo. Se falhar, a janela pisca na barra de tarefas.
        unsafe { AllowSetForegroundWindow(processo) };
    }
}
