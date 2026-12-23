//! Instância única, com um pipe próprio por teste.

use openjsoneditor_core::instancia::{Instancia, entrar};
use std::{path::PathBuf, thread};

#[test]
fn as_proximas_entregam_os_caminhos_a_primeira() {
    let perfil = tempfile::tempdir().unwrap();
    let Instancia::Primeira(mut receptor) = entrar(perfil.path(), &[]) else {
        panic!("deveria ser a primeira");
    };
    // Ao mesmo tempo, como quando o Explorer abre vários arquivos de uma vez.
    let pedidos: Vec<Vec<PathBuf>> = vec![
        vec![],
        vec![r"C:\ação\um dois.json".into()],
        vec![r"\\servidor\pasta\a.json".into(), r"D:\漢字.json".into()],
    ];
    let clientes: Vec<_> = pedidos
        .iter()
        .cloned()
        .map(|pedido| {
            let perfil = perfil.path().to_owned();
            thread::spawn(move || matches!(entrar(&perfil, &pedido), Instancia::Entregue))
        })
        .collect();
    let mut recebidos: Vec<_> = pedidos.iter().map(|_| receptor.receber().unwrap()).collect();
    for cliente in clientes {
        assert!(cliente.join().unwrap());
    }
    recebidos.sort();
    let mut pedidos = pedidos;
    pedidos.sort();
    assert_eq!(recebidos, pedidos);
}

#[test]
fn outro_perfil_ou_o_fim_da_primeira_libera_o_lugar() {
    let (perfil, outro) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let primeira = entrar(perfil.path(), &[]);
    assert!(matches!(primeira, Instancia::Primeira(_)));
    assert!(matches!(entrar(outro.path(), &[]), Instancia::Primeira(_)));
    drop(primeira);
    assert!(matches!(entrar(perfil.path(), &[]), Instancia::Primeira(_)));
}

#[test]
fn uma_instancia_travada_nao_prende_a_proxima() {
    let perfil = tempfile::tempdir().unwrap();
    // Tem o pipe, mas nunca atende.
    let _travada = entrar(perfil.path(), &[]);
    assert!(matches!(entrar(perfil.path(), &[]), Instancia::Isolada));
}
