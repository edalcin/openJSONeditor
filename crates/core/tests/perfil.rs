//! Preferências e recentes, em pastas temporárias.

use openjsoneditor_core::perfil::{Leitura, Preferencias, RECENTES, Recentes};
use std::{fs, path::Path};

fn preferencias_com(conteudo: &str) -> (Preferencias, Leitura) {
    let pasta = tempfile::tempdir().unwrap();
    fs::write(pasta.path().join("preferencias.json"), conteudo).unwrap();
    let lidas = Preferencias::ler(pasta.path());
    let depois = fs::read_to_string(pasta.path().join("preferencias.json")).unwrap();
    assert_eq!(depois, conteudo, "ler não muda o arquivo");
    lidas
}

#[test]
fn preferencias_voltam_como_foram_gravadas() {
    let raiz = tempfile::tempdir().unwrap();
    let pasta = raiz.path().join("ainda não existe");
    assert_eq!(Preferencias::ler(&pasta), (Preferencias::default(), Leitura::Ausente));

    let preferencias =
        Preferencias { pasta_padrao: Some(r"C:\Dados\ação".into()), restaurar_abas: false };
    preferencias.gravar(&pasta, raiz.path()).unwrap();
    assert_eq!(Preferencias::ler(&pasta), (preferencias, Leitura::Valida));
}

#[test]
fn preferencias_invalidas_dao_lugar_aos_padroes() {
    for conteudo in ["", "{", "[]", "{\"pastaPadrao\": 3}", "{\"restaurarAbas\": 1}"] {
        let esperado = (Preferencias::default(), Leitura::Invalida);
        assert_eq!(preferencias_com(conteudo), esperado, "{conteudo}");
    }
}

#[test]
fn gravar_preferencias_mantem_itens_desconhecidos() {
    let pasta = tempfile::tempdir().unwrap();
    let arquivo = pasta.path().join("preferencias.json");
    fs::write(&arquivo, r#"{"deOutraVersao": [1, 2]}"#).unwrap();
    Preferencias::default().gravar(pasta.path(), pasta.path()).unwrap();
    let gravado: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(arquivo).unwrap()).unwrap();
    assert_eq!(gravado["deOutraVersao"], serde_json::json!([1, 2]));
}

#[test]
fn recentes_guardam_os_ultimos_sem_repetir() {
    let mut recentes = Recentes::default();
    for numero in 0..RECENTES + 2 {
        recentes.registrar(Path::new(&format!(r"C:\Dados\{numero}.json")));
    }
    assert_eq!(recentes.arquivos().len(), RECENTES);
    recentes.registrar(Path::new(r"c:\dados\5.JSON"));
    assert_eq!(recentes.arquivos().len(), RECENTES);
    assert_eq!(recentes.arquivos()[0], Path::new(r"c:\dados\5.JSON"));
    let do_cinco = |caminho: &&std::path::PathBuf| caminho.ends_with("5.json");
    assert_eq!(recentes.arquivos().iter().filter(do_cinco).count(), 0);
}

#[test]
fn limpar_recentes_mantem_a_ultima_pasta_entre_sessoes() {
    let pasta = tempfile::tempdir().unwrap();
    let mut recentes = Recentes::default();
    recentes.registrar(Path::new(r"C:\Dados\a.json"));
    recentes.gravar(pasta.path(), pasta.path()).unwrap();
    assert_eq!(Recentes::ler(pasta.path()), recentes);

    recentes.limpar();
    recentes.gravar(pasta.path(), pasta.path()).unwrap();
    let lidos = Recentes::ler(pasta.path());
    assert!(lidos.arquivos().is_empty());
    assert_eq!(lidos.ultima_pasta(), Some(Path::new(r"C:\Dados")));
}
