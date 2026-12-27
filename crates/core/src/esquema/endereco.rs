//! Caminhos do Windows como URIs `file://`, e a volta.

use std::path::{Component, Path, PathBuf, Prefix};

/// O que uma URI aceita sem escape, além de letras e dígitos ASCII.
const LIVRES: &[u8] = b"-._~";
/// O que uma referência já escrita pode ter com significado próprio.
const RESERVADOS: &[u8] = b":/?#[]@!$&'()*+,;=%";

fn escapar(texto: &str, aceitos: &[&[u8]]) -> String {
    let mut escapado = String::with_capacity(texto.len());
    for byte in texto.bytes() {
        if byte.is_ascii_alphanumeric() || aceitos.iter().any(|aceitos| aceitos.contains(&byte)) {
            escapado.push(byte.into());
        } else {
            escapado += &format!("%{byte:02X}");
        }
    }
    escapado
}

/// Aceita uma referência com espaços, acentos ou barras invertidas, comuns em nomes de arquivos.
pub(super) fn tolerar(referencia: &str) -> String {
    let (caminho, fragmento) = match referencia.split_once('#') {
        Some((caminho, fragmento)) => (caminho, Some(fragmento)),
        None => (referencia, None),
    };
    let mut tolerada = escapar(&caminho.replace('\\', "/"), &[LIVRES, RESERVADOS]);
    // `C:/pasta` seria lido como uma URI de esquema `c`.
    if let [letra, b':', b'/', ..] = tolerada.as_bytes()
        && letra.is_ascii_alphabetic()
    {
        tolerada.insert_str(0, "file:///");
    }
    if let Some(fragmento) = fragmento {
        tolerada.push('#');
        tolerada += &escapar(fragmento, &[LIVRES, RESERVADOS]);
    }
    tolerada
}

/// Um fragmento sem escapes, como parte de uma referência.
pub(super) fn no_fragmento(fragmento: &str) -> String {
    escapar(fragmento, &[LIVRES, b"/$&'()*+,;=:@!?"])
}

/// A URI de um caminho absoluto.
pub(super) fn do_caminho(caminho: &Path) -> String {
    let caminho = caminho.to_string_lossy().replace('\\', "/");
    let caminho = match caminho.strip_prefix("//?/UNC/") {
        Some(rede) => format!("//{rede}"),
        None => caminho.strip_prefix("//?/").unwrap_or(&caminho).to_owned(),
    };
    let escapado = escapar(&caminho, &[LIVRES, b":/$&'()+,;=@!"]);
    match escapado.strip_prefix("//") {
        Some(rede) => format!("file://{rede}"),
        None => format!("file:///{}", escapado.trim_start_matches('/')),
    }
}

/// O caminho de uma URI `file://`, sem o fragmento. Ausente se ela é de outro tipo.
pub(super) fn para_o_caminho(uri: &str) -> Option<PathBuf> {
    let (tipo, resto) = uri.split_at_checked("file://".len())?;
    if !tipo.eq_ignore_ascii_case("file://") {
        return None;
    }
    let resto = resto.split(['#', '?']).next()?;
    let resto = String::from_utf8(sem_escapes(resto)).ok()?;
    let local = resto.strip_prefix("localhost/").or(resto.strip_prefix('/'));
    let caminho = match local {
        Some(local) => local.to_owned(),
        None => format!("//{resto}"),
    };
    Some(caminho.replace('/', "\\").into())
}

/// Se um caminho escrito em um arquivo pode ser lido sem o usuário o ter escolhido.
///
/// Só abrir um caminho de rede já faz o Windows se autenticar no servidor dele, e um arquivo recebido
/// de outra pessoa não pode causar isso. Vale uma unidade do Windows ou o compartilhamento em que
/// `raiz` já está. Caminhos de dispositivo, que também chegam à rede, não valem.
pub(super) fn e_permitido(caminho: &Path, raiz: Option<&Path>) -> bool {
    match prefixo(caminho) {
        Some(Prefix::Disk(_)) => true,
        Some(Prefix::UNC(..)) => compartilhamento(caminho) == raiz.and_then(compartilhamento),
        _ => false,
    }
}

fn prefixo(caminho: &Path) -> Option<Prefix<'_>> {
    match caminho.components().next()? {
        Component::Prefix(prefixo) => Some(prefixo.kind()),
        _ => None,
    }
}

fn compartilhamento(caminho: &Path) -> Option<(String, String)> {
    let minusculo = |nome: &std::ffi::OsStr| nome.to_string_lossy().to_lowercase();
    match prefixo(caminho)? {
        Prefix::UNC(servidor, pasta) | Prefix::VerbatimUNC(servidor, pasta) => {
            Some((minusculo(servidor), minusculo(pasta)))
        }
        _ => None,
    }
}

pub(super) fn sem_escapes(texto: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(texto.len());
    let mut resto = texto.as_bytes();
    while let Some((&byte, seguinte)) = resto.split_first() {
        let escape = (byte == b'%').then(|| seguinte.get(..2)).flatten();
        let escape = escape.and_then(|digitos| std::str::from_utf8(digitos).ok());
        match escape.and_then(|digitos| u8::from_str_radix(digitos, 16).ok()) {
            Some(escapado) => {
                bytes.push(escapado);
                resto = &seguinte[2..];
            }
            None => {
                bytes.push(byte);
                resto = seguinte;
            }
        }
    }
    bytes
}
