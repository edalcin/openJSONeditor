//! Consulta e download de uma versão nova contra um servidor local.

use openjsoneditor_core::atualizacao::{
    ErroDeDownload, FalhaAoAtualizar, Fonte, Versao, baixar_instalador, procurar,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead as _, BufReader, Write as _},
    net::TcpListener,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

/// SHA-256 de "abc", do FIPS 180-2.
const SHA256_DE_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// Publica `v{numero}` com um instalador de conteúdo `instalador`.
///
/// `ajustar` muda a resposta da consulta antes de servi-la.
fn publicar(numero: &str, instalador: &'static str, ajustar: impl FnOnce(&mut Value)) -> Fonte {
    let servidor = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", servidor.local_addr().unwrap());
    let fonte =
        Fonte { consulta: format!("{base}/latest"), instaladores: format!("{base}/download/") };
    let mut release = json!({
        "tag_name": format!("v{numero}"),
        "assets": [
            {"name": "LEIAME.txt", "size": 1, "digest": null,
             "browser_download_url": format!("{base}/download/LEIAME.txt")},
            {"name": "openJSONeditor.msi", "size": 3, "digest": format!("sha256:{SHA256_DE_ABC}"),
             "browser_download_url": format!("{base}/download/openJSONeditor.msi")},
        ],
    });
    ajustar(&mut release);
    thread::spawn(move || {
        for conexao in servidor.incoming() {
            let mut conexao = conexao.unwrap();
            let mut linhas = BufReader::new(conexao.try_clone().unwrap()).lines();
            let pedido = linhas.next().unwrap().unwrap();
            for linha in linhas {
                if linha.unwrap().is_empty() {
                    break;
                }
            }
            let corpo =
                if pedido.contains("/latest") { release.to_string() } else { instalador.into() };
            let tamanho = corpo.len();
            write!(
                conexao,
                "HTTP/1.1 200 OK\r\nContent-Length: {tamanho}\r\nConnection: close\r\n\r\n{corpo}"
            )
            .unwrap();
        }
    });
    fonte
}

fn consultar(fonte: &Fonte, instalada: &str) -> Result<Option<Versao>, FalhaAoAtualizar> {
    procurar(fonte, instalada, &AtomicBool::new(false))
}

fn vazia(pasta: &Path) -> bool {
    fs::read_dir(pasta).unwrap().next().is_none()
}

#[test]
fn so_oferece_versao_mais_nova_que_a_instalada() {
    for (publicada, instalada, oferece) in [
        ("0.2.0", "0.1.0", true),
        ("0.10.0", "0.9.9", true),
        ("0.2.0", "0.2.0", false),
        ("0.2.0", "0.2.1", false),
        ("0.2.0", "0.2.0-dev (abc1234)", true),
        ("0.2.0", "0.3.0-dev (abc1234)", false),
    ] {
        let versao = consultar(&publicar(publicada, "abc", |_| {}), instalada).unwrap();
        assert_eq!(versao.is_some(), oferece, "{publicada} sobre {instalada}");
    }
}

#[test]
fn baixa_e_confere_o_instalador_publicado() {
    let versao = consultar(&publicar("0.2.0", "abc", |_| {}), "0.1.0").unwrap().unwrap();
    assert_eq!(versao.numero, "0.2.0");

    let pasta = tempfile::tempdir().unwrap();
    let msi = baixar_instalador(&versao, pasta.path(), &AtomicBool::new(false), |_| {}).unwrap();

    assert_eq!(fs::read_to_string(&msi).unwrap(), "abc");
    assert_eq!(msi.extension().unwrap(), "msi");
}

#[test]
fn descarta_instalador_diferente_do_publicado() {
    // O segundo tem mais bytes do que o anunciado na consulta.
    for conteudo in ["abd", "abcd"] {
        let versao = consultar(&publicar("0.2.0", conteudo, |_| {}), "0.1.0").unwrap().unwrap();
        let pasta = tempfile::tempdir().unwrap();
        let falha = baixar_instalador(&versao, pasta.path(), &AtomicBool::new(false), |_| {});
        assert!(
            matches!(
                falha,
                Err(FalhaAoAtualizar::NaoConfere
                    | FalhaAoAtualizar::Download(ErroDeDownload::GrandeDemais))
            ),
            "{conteudo}: {falha:?}"
        );
        assert!(vazia(pasta.path()), "{conteudo}");
    }
}

#[test]
fn recusa_release_que_nao_da_para_conferir() {
    let falha = |ajustar: fn(&mut Value)| {
        consultar(&publicar("0.2.0", "abc", ajustar), "0.1.0").unwrap_err()
    };
    assert!(matches!(
        falha(|release| release["assets"][1]["digest"] = Value::Null),
        FalhaAoAtualizar::SemDigest
    ));
    assert!(matches!(
        falha(|release| {
            release["assets"][1]["browser_download_url"] = json!("https://example.com/a.msi");
        }),
        FalhaAoAtualizar::SemInstalador
    ));
    assert!(matches!(
        falha(|release| release["assets"] = json!([])),
        FalhaAoAtualizar::SemInstalador
    ));
    for tag in [r"v0.2.0\..\x", "v0.2", "0.2.0", "v0.2.0-beta"] {
        let fonte = publicar("0.2.0", "abc", |release| release["tag_name"] = json!(tag));
        assert!(
            matches!(consultar(&fonte, "0.1.0"), Err(FalhaAoAtualizar::RespostaInesperada)),
            "{tag}"
        );
    }
}

#[test]
fn sem_servidor_informa_falha_de_rede() {
    // A porta é liberada, e ninguém mais a atende.
    let endereco = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let fonte = Fonte { consulta: format!("http://{endereco}/"), instaladores: String::new() };
    let falha = consultar(&fonte, "0.1.0");
    assert!(matches!(falha, Err(FalhaAoAtualizar::Download(ErroDeDownload::Rede(_)))), "{falha:?}");
}

#[test]
fn cancelar_o_download_nao_deixa_nada_no_disco() {
    let versao = consultar(&publicar("0.2.0", "abc", |_| {}), "0.1.0").unwrap().unwrap();
    let pasta = tempfile::tempdir().unwrap();
    let cancelar = AtomicBool::new(false);
    // Chega com o arquivo já criado e parte do conteúdo gravada.
    let falha = baixar_instalador(&versao, pasta.path(), &cancelar, |_| {
        cancelar.store(true, Ordering::Relaxed);
    });
    assert!(
        matches!(falha, Err(FalhaAoAtualizar::Download(ErroDeDownload::Cancelado))),
        "{falha:?}"
    );
    assert!(vazia(pasta.path()));
}
