//! Download por WinHTTP contra um servidor local.

use openjsoneditor_core::atualizacao::{ErroDeDownload, Progresso, baixar};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread,
    time::{Duration, Instant},
};

/// Atende uma conexão com `responder` e devolve a URL.
fn servir(responder: impl FnOnce(&str, TcpStream) + Send + 'static) -> String {
    let servidor = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/pasta/arquivo.msi?versao=1", servidor.local_addr().unwrap());
    thread::spawn(move || {
        let (mut conexao, _) = servidor.accept().unwrap();
        let mut pedido = Vec::new();
        let mut byte = [0];
        while !pedido.ends_with(b"\r\n\r\n") {
            conexao.read_exact(&mut byte).unwrap();
            pedido.push(byte[0]);
        }
        responder(&String::from_utf8(pedido).unwrap(), conexao);
    });
    url
}

fn cabecalho(tamanho: usize) -> String {
    format!("HTTP/1.1 200 OK\r\nContent-Length: {tamanho}\r\nConnection: close\r\n\r\n")
}

#[test]
fn baixa_o_arquivo_inteiro_e_informa_o_progresso() {
    let conteudo: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let enviado = conteudo.clone();
    let (liberar, liberado) = channel();
    let url = servir(move |pedido, mut conexao| {
        assert!(pedido.starts_with("GET /pasta/arquivo.msi?versao=1 HTTP/1.1\r\n"), "{pedido}");
        conexao.write_all(cabecalho(enviado.len()).as_bytes()).unwrap();
        conexao.write_all(&enviado[..100_000]).unwrap();
        // O resto só sai depois do primeiro progresso, que assim precisa chegar no meio.
        liberado.recv().unwrap();
        conexao.write_all(&enviado[100_000..]).unwrap();
    });
    let pasta = tempfile::tempdir().unwrap();
    let destino = pasta.path().join("arquivo.msi");
    let mut andamento: Vec<Progresso> = Vec::new();

    baixar(&url, &destino, &AtomicBool::new(false), |progresso| {
        andamento.push(progresso);
        let _ = liberar.send(());
    })
    .unwrap();

    assert_eq!(fs::read(&destino).unwrap(), conteudo);
    assert!(andamento[0].recebidos <= 100_000);
    assert!(andamento.is_sorted_by(|a, b| a.recebidos < b.recebidos));
    assert!(andamento.iter().all(|p| p.total == Some(300_000)));
    assert_eq!(andamento.last().unwrap().recebidos, 300_000);
}

#[test]
fn cancela_com_o_servidor_parado_e_apaga_o_arquivo() {
    let (encerrar, encerrado) = channel::<()>();
    let url = servir(move |_, mut conexao| {
        conexao.write_all(cabecalho(1_000_000).as_bytes()).unwrap();
        conexao.write_all(&[7; 70_000]).unwrap();
        // Segura a conexão aberta, sem enviar o resto.
        let _ = encerrado.recv();
    });
    let pasta = tempfile::tempdir().unwrap();
    let destino = pasta.path().join("arquivo.msi");
    let cancelar = AtomicBool::new(false);
    let (recebeu, recebido) = channel();

    let (resultado, espera) = thread::scope(|escopo| {
        let download = escopo.spawn(|| {
            baixar(&url, &destino, &cancelar, |_| {
                let _ = recebeu.send(());
            })
        });
        recebido.recv_timeout(Duration::from_secs(10)).expect("nenhum progresso");
        assert!(destino.exists());
        // Deixa a leitura seguinte ficar presa na rede.
        thread::sleep(Duration::from_millis(300));
        assert!(!download.is_finished());
        let inicio = Instant::now();
        cancelar.store(true, Ordering::Relaxed);
        (download.join().unwrap(), inicio.elapsed())
    });
    drop(encerrar);

    assert!(matches!(resultado, Err(ErroDeDownload::Cancelado)), "{resultado:?}");
    assert!(espera < Duration::from_secs(5), "demorou {espera:?}");
    assert!(!destino.exists());
}

#[test]
fn conexao_interrompida_falha_e_apaga_o_arquivo() {
    let url = servir(|_, mut conexao| {
        conexao.write_all(cabecalho(1_000).as_bytes()).unwrap();
        conexao.write_all(&[7; 400]).unwrap();
    });
    let pasta = tempfile::tempdir().unwrap();
    let destino = pasta.path().join("arquivo.msi");

    let resultado = baixar(&url, &destino, &AtomicBool::new(false), |_| {});

    assert!(
        matches!(resultado, Err(ErroDeDownload::Incompleto | ErroDeDownload::Rede(_))),
        "{resultado:?}"
    );
    assert!(!destino.exists());
}

#[test]
fn resposta_de_erro_nao_toca_no_destino() {
    let url = servir(|_, mut conexao| {
        conexao
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
    });
    let pasta = tempfile::tempdir().unwrap();
    let destino = pasta.path().join("arquivo.msi");
    fs::write(&destino, "anterior").unwrap();

    let resultado = baixar(&url, &destino, &AtomicBool::new(false), |_| {});

    assert!(matches!(resultado, Err(ErroDeDownload::Resposta(404))), "{resultado:?}");
    assert_eq!(fs::read_to_string(&destino).unwrap(), "anterior");
}

#[test]
fn recusa_http_fora_da_maquina_e_url_invalida() {
    let pasta = tempfile::tempdir().unwrap();
    let destino = pasta.path().join("arquivo.msi");
    let baixar = |url| baixar(url, &destino, &AtomicBool::new(false), |_| {});

    for url in ["http://example.com/a.msi", "http://127.0.0.1.example.com/a.msi"] {
        assert!(matches!(baixar(url), Err(ErroDeDownload::UrlInsegura)), "{url}");
    }
    assert!(matches!(baixar("sem esquema"), Err(ErroDeDownload::UrlInvalida)));
}
