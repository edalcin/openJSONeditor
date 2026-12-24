//! Diálogos do Windows para escolher arquivos ou uma pasta, e a pasta Documentos.
//!
//! O do gpui não deixa escolher a pasta em que começa.

mod windows;

use std::path::{Path, PathBuf};

/// Pergunta quais arquivos abrir, começando em `pasta`. Vazio se o usuário desistiu.
///
/// `dono` é o `HWND` da janela, que fica bloqueada. Não pode rodar na thread dela.
pub fn escolher_arquivos(dono: isize, pasta: Option<&Path>) -> Vec<PathBuf> {
    escolher(dono, pasta, windows::Alvo::Arquivos)
}

/// Pergunta qual pasta usar, como [`escolher_arquivos`].
pub fn escolher_pasta(dono: isize, pasta: Option<&Path>) -> Option<PathBuf> {
    escolher(dono, pasta, windows::Alvo::Pasta).pop()
}

fn escolher(dono: isize, pasta: Option<&Path>, alvo: windows::Alvo) -> Vec<PathBuf> {
    // O diálogo exige uma thread com COM em modo STA, o que as do executor não garantem.
    std::thread::scope(|escopo| {
        let escolha = escopo.spawn(|| windows::escolher(dono, pasta, alvo));
        escolha.join().ok().and_then(Result::ok).unwrap_or_default()
    })
}

/// Pasta Documentos do usuário, mesmo que ele a tenha mudado de lugar.
pub fn documentos() -> Option<PathBuf> {
    windows::documentos().ok()
}
