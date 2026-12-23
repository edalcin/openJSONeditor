//! Diálogo "Abrir" do Windows e a pasta Documentos.
//!
//! O do gpui não deixa escolher a pasta em que começa.

mod windows;

use std::path::{Path, PathBuf};

/// Pergunta quais arquivos abrir, começando em `pasta`. Vazio se o usuário desistiu.
///
/// `dono` é o `HWND` da janela, que fica bloqueada. Não pode rodar na thread dela.
pub fn escolher_arquivos(dono: isize, pasta: Option<&Path>) -> Vec<PathBuf> {
    // O diálogo exige uma thread com COM em modo STA, o que as do executor não garantem.
    std::thread::scope(|escopo| {
        let escolha = escopo.spawn(|| windows::escolher_arquivos(dono, pasta));
        escolha.join().ok().and_then(Result::ok).unwrap_or_default()
    })
}

/// Pasta Documentos do usuário, mesmo que ele a tenha mudado de lugar.
pub fn documentos() -> Option<PathBuf> {
    windows::documentos().ok()
}
