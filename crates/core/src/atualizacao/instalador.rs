//! SHA-256 do instalador baixado e a troca do aplicativo por ele.
#![allow(unsafe_code)]

use std::{
    env, io,
    os::windows::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows_sys::Win32::{
    Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
    System::Threading::CREATE_NO_WINDOW,
};

/// SHA-256 em hexadecimal minúsculo.
pub(super) fn sha256(conteudo: &[u8]) -> io::Result<String> {
    let tamanho = u32::try_from(conteudo.len()).map_err(io::Error::other)?;
    let mut resumo = [0u8; 32];
    // SAFETY: os tamanhos são os dos buffers, que vivem até o fim da chamada, e não há segredo.
    let situacao = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            conteudo.as_ptr(),
            tamanho,
            resumo.as_mut_ptr(),
            resumo.len() as u32,
        )
    };
    if situacao != 0 {
        return Err(io::Error::other(format!("BCryptHash: {situacao:#x}")));
    }
    Ok(resumo.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Deixa a instalação de `msi` esperando o fim deste processo, que deve vir em seguida.
///
/// O Windows não troca um executável em uso. Quem reabre o aplicativo é o instalador ou, se a
/// instalação falhar ou for cancelada, o `cmd` que a chamou.
pub fn instalar_ao_sair(msi: &Path) -> io::Result<()> {
    let sistema = PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join("System32");
    let mut filho = Command::new(sistema.join("cmd.exe"))
        // `set /p` espera a entrada fechar, o que acontece quando este processo termina.
        // `/qb!` mostra o progresso, sem "Cancelar", e a causa de uma falha.
        // `||` não serve no lugar de `if errorlevel`: o `start` em si não falhou.
        .raw_arg(concat!(
            r#"/D /C "set /p "_=" & "#,
            r#"start "" /wait "%OJE_MSIEXEC%" /i "%OJE_MSI%" /qb! /norestart /l* "%OJE_MSI%.log" "#,
            r#"& (if errorlevel 1 start "" "%OJE_EXE%") & del "%OJE_MSI%"""#
        ))
        // Por variável de ambiente, o `cmd` não reinterpreta `&` nem `%` de um caminho.
        .env("OJE_MSIEXEC", sistema.join("msiexec.exe"))
        .env("OJE_MSI", msi)
        .env("OJE_EXE", env::current_exe()?)
        // A pasta atual pode ser a da instalação, que não pode ficar em uso.
        .current_dir(env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Fica aberta até o Windows encerrar este processo.
    std::mem::forget(filho.stdin.take());
    Ok(())
}
