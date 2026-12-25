//! Diálogos do Windows para escolher arquivos, uma pasta ou onde gravar, e a pasta Documentos.
//!
//! O "Abrir" do gpui não deixa escolher a pasta em que começa, e o "Salvar" não completa a extensão.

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
    em_sta(|| windows::escolher(dono, pasta, alvo).map(Some)).unwrap_or_default()
}

/// O diálogo exige uma thread com COM em modo STA, o que as do executor não garantem.
fn em_sta<T: Send>(
    escolher: impl FnOnce() -> ::windows::core::Result<Option<T>> + Send,
) -> Option<T> {
    std::thread::scope(|escopo| escopo.spawn(escolher).join().ok()?.ok()?)
}

/// Pergunta onde gravar um arquivo novo, como [`escolher_arquivos`]. O Windows confirma antes de
/// aceitar um que já existe.
///
/// `extensao`, sem o ponto, completa o nome que não a tem.
pub fn escolher_destino(
    dono: isize,
    pasta: Option<&Path>,
    nome: &str,
    extensao: &str,
) -> Option<PathBuf> {
    em_sta(|| windows::escolher_destino(dono, pasta, nome, extensao))
}

/// Pasta Documentos do usuário, mesmo que ele a tenha mudado de lugar.
pub fn documentos() -> Option<PathBuf> {
    windows::documentos().ok()
}
