//! Embute no executável o ícone, a versão e os dados que o Windows mostra em Propriedades.

use std::{env, process::Command};

fn main() {
    let icone = "../../recursos/icone.ico";
    println!("cargo::rerun-if-changed={icone}");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-env=VERSAO_DO_APLICATIVO={}", versao());
    let mut recursos = winresource::WindowsResource::new();
    // O gpui usa o ícone de número 1 na janela.
    recursos.set_icon_with_id(icone, "1");
    recursos.set("ProductName", "openJSONeditor");
    // Nome do aplicativo em "Abrir com" e no Gerenciador de Tarefas.
    recursos.set("FileDescription", "openJSONeditor");
    recursos.set("LegalCopyright", "Eduardo Dalcin");
    recursos.compile().expect("o rc.exe do SDK do Windows deve gerar os recursos");
}

/// `X.Y.Z` só no build de uma tag, na CI. Os outros são `X.Y.Z-dev (<SHA curto>)`, anteriores a ela.
fn versao() -> String {
    println!("cargo::rerun-if-env-changed=GITHUB_REF_TYPE");
    println!("cargo::rerun-if-env-changed=GITHUB_SHA");
    // Muda a cada commit.
    println!("cargo::rerun-if-changed=../../.git/logs/HEAD");
    let versao = env::var("CARGO_PKG_VERSION").expect("o Cargo sempre informa a versão");
    if env::var("GITHUB_REF_TYPE").is_ok_and(|tipo| tipo == "tag") {
        return versao;
    }
    let commit = Command::new("git").args(["rev-parse", "--short", "HEAD"]).output().ok();
    let commit = commit.filter(|saida| saida.status.success());
    match commit.and_then(|saida| String::from_utf8(saida.stdout).ok()) {
        Some(commit) => format!("{versao}-dev ({})", commit.trim()),
        None => format!("{versao}-dev"),
    }
}
