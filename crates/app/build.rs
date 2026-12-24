//! Embute no executável o ícone, a versão, as licenças e os dados que o Windows mostra em Propriedades.

use std::{
    env, fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn main() {
    let icone = "../../recursos/icone.ico";
    println!("cargo::rerun-if-changed={icone}");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-env=VERSAO_DO_APLICATIVO={}", versao());
    println!("cargo::rustc-env=DATA_DA_COMPILACAO={}", hoje());
    licencas();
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
    if de_uma_tag() {
        return versao;
    }
    let commit = Command::new("git").args(["rev-parse", "--short", "HEAD"]).output().ok();
    let commit = commit.filter(|saida| saida.status.success());
    match commit.and_then(|saida| String::from_utf8(saida.stdout).ok()) {
        Some(commit) => format!("{versao}-dev ({})", commit.trim()),
        None => format!("{versao}-dev"),
    }
}

fn de_uma_tag() -> bool {
    env::var("GITHUB_REF_TYPE").is_ok_and(|tipo| tipo == "tag")
}

/// Copia o arquivo gerado pelo `cargo-about`, que uma versão publicada tem de trazer.
fn licencas() {
    println!("cargo::rerun-if-env-changed=LICENCAS_DE_TERCEIROS");
    let destino = Path::new(&env::var_os("OUT_DIR").expect("o Cargo sempre informa a pasta"))
        .join("licencas.txt");
    match env::var_os("LICENCAS_DE_TERCEIROS") {
        Some(origem) => {
            println!("cargo::rerun-if-changed={}", Path::new(&origem).display());
            fs::copy(&origem, destino).expect("LICENCAS_DE_TERCEIROS deve ser um arquivo");
        }
        None => {
            // O Clippy também roda na tag, mas não gera o que será publicado.
            let publicavel = de_uma_tag() && env::var("PROFILE").is_ok_and(|p| p == "release");
            assert!(!publicavel, "falta LICENCAS_DE_TERCEIROS no build de uma tag");
            let aviso = "Este build de desenvolvimento não traz as licenças de terceiros.\n";
            fs::write(destino, aviso).expect("a pasta de saída aceita gravação");
        }
    }
}

/// Dia de hoje em UTC, como `2026-12-21`.
fn hoje() -> String {
    let desde_1970 = SystemTime::now().duration_since(UNIX_EPOCH).expect("o relógio está certo");
    let mut dia = desde_1970.as_secs() / 86_400;
    let bissexto =
        |ano: u64| ano.is_multiple_of(4) && !ano.is_multiple_of(100) || ano.is_multiple_of(400);
    let mut ano = 1970;
    while dia >= 365 + u64::from(bissexto(ano)) {
        dia -= 365 + u64::from(bissexto(ano));
        ano += 1;
    }
    let mut mes = 1;
    for dias in [31, 28 + u64::from(bissexto(ano)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if dia < dias {
            break;
        }
        dia -= dias;
        mes += 1;
    }
    format!("{ano}-{mes:02}-{:02}", dia + 1)
}
