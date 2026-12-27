//! Sessão, Rascunhos e log, em pastas temporárias.

use openjsoneditor_core::{
    arquivo::{Codificacao, Motivo, abrir},
    perfil::{
        AbaGuardada, Arranjo, Associacao, Ocorrencia, Rascunho, Rascunhos, Registro, Sessao,
        TAMANHO_DO_REGISTRO,
    },
};
use std::{collections::BTreeSet, fs, panic::Location, path::Path};

const TEXTO: &str = "{\r\n  \"a\": \"é\"\n}\n";

fn gravar(pasta: &Path, nome: &str, rascunho: &Rascunho, texto: &str) {
    Rascunhos::em(pasta).gravar(nome, rascunho, [texto].into_iter()).unwrap();
}

fn do_arquivo(arquivo: &str) -> Rascunho {
    Rascunho { arquivo: Some(arquivo.into()), numero: 1, ..Default::default() }
}

#[test]
fn rascunho_volta_como_foi_gravado() {
    let pasta = tempfile::tempdir().unwrap();
    let arquivo = pasta.path().join("ação.json");
    fs::write(&arquivo, "[1]").unwrap();
    let rascunho = Rascunho {
        base: Some(abrir(&arquivo).unwrap().1),
        arquivo: Some(arquivo),
        numero: 3,
        codificacao: Codificacao::Utf16Be,
    };
    let rascunhos = Rascunhos::em(pasta.path());
    rascunhos.gravar("a", &rascunho, ["antigo, e mais longo que o novo"].into_iter()).unwrap();
    let (inicio, fim) = TEXTO.split_at(5);
    rascunhos.gravar("a", &rascunho, [inicio, fim].into_iter()).unwrap();
    assert_eq!(rascunhos.ler("a").unwrap(), (rascunho, TEXTO.to_owned()));

    rascunhos.apagar("a").unwrap();
    assert!(rascunhos.ler("a").is_err());
    rascunhos.apagar("a").expect("apagar de novo não é uma falha");
}

#[test]
fn sessao_volta_com_as_abas_e_os_rascunhos_que_existem() {
    let pasta = tempfile::tempdir().unwrap();
    let aba = |arquivo: Option<&str>, numero, rascunho: Option<&str>| AbaGuardada {
        arquivo: arquivo.map(Into::into),
        numero,
        rascunho: rascunho.map(Into::into),
        vista: Some([-1.5, 20., 0.75]),
        ocultas: BTreeSet::from(["é".to_owned(), "b".to_owned()]).into(),
        arranjo: Arranjo { diagrama: false, arvore: true, divisoria: 0.25, ..Default::default() },
        associacao: Associacao { esquema: Some(r"C:\é.json".into()), desligada: true },
        esquema_em_aba: Some(3),
    };
    let sessao = Sessao {
        abas: vec![aba(Some(r"C:\ação.json"), 1, Some("salvo")), aba(None, 2, Some("alterado"))],
        ativa: 1,
    };
    sessao.gravar(pasta.path(), pasta.path()).unwrap();
    gravar(pasta.path(), "alterado", &Rascunho { numero: 2, ..Default::default() }, TEXTO);
    let esperada = Sessao {
        abas: vec![aba(Some(r"C:\ação.json"), 1, None), aba(None, 2, Some("alterado"))],
        ativa: 1,
    };
    assert_eq!(Sessao::ler(pasta.path()), esperada);
}

#[test]
fn rascunho_fora_da_sessao_nao_se_perde() {
    let pasta = tempfile::tempdir().unwrap();
    let aberta = AbaGuardada { arquivo: Some(r"C:\a.json".into()), ..Default::default() };
    let sessao = Sessao { abas: vec![aberta], ativa: 0 };
    sessao.gravar(pasta.path(), pasta.path()).unwrap();
    gravar(pasta.path(), "x", &do_arquivo(r"C:\A.json"), TEXTO);
    gravar(pasta.path(), "y", &do_arquivo(r"C:\b.json"), TEXTO);

    let lida = Sessao::ler(pasta.path());
    let rascunhos: Vec<_> = lida.abas.iter().map(|aba| aba.rascunho.as_deref()).collect();
    assert_eq!(rascunhos, [Some("x"), Some("y")], "um arquivo nunca fica em duas abas");

    // Nem quando o arquivo da sessão está estragado.
    fs::write(pasta.path().join("sessao.json"), "{").unwrap();
    assert_eq!(Sessao::ler(pasta.path()).abas.len(), 2);
}

#[test]
fn o_nome_do_rascunho_nao_sai_da_pasta() {
    let pasta = tempfile::tempdir().unwrap();
    let fora = pasta.path().join("fora.rascunho");
    fs::write(&fora, "").unwrap();
    assert!(Rascunhos::em(pasta.path()).apagar(r"..\fora").is_err());
    assert!(fora.exists());
}

#[test]
fn o_registro_guarda_as_ocorrencias_mais_novas_em_ate_1_mb() {
    let pasta = tempfile::tempdir().unwrap();
    let caminho = pasta.path().join("registro.txt");
    fs::write(&caminho, "linha antiga\n".repeat(TAMANHO_DO_REGISTRO / 13)).unwrap();
    let registro = Registro::novo(pasta.path());
    let falha = Ocorrencia::Falha { operacao: "salvar", motivo: Motivo::DiscoCheio };
    registro.escrever(falha).unwrap();
    registro.escrever(Ocorrencia::Inesperada(Location::caller().into())).unwrap();

    let texto = fs::read_to_string(caminho).unwrap();
    assert!(texto.len() <= TAMANHO_DO_REGISTRO);
    assert!(texto.starts_with("linha antiga\n"), "a primeira linha está inteira");
    let ultimas: Vec<&str> = texto.lines().rev().take(2).collect();
    assert!(ultimas[1].ends_with("falha ao salvar: DiscoCheio"));
    assert!(ultimas[0].contains(" sessao.rs:"), "sem a pasta do código: {}", ultimas[0]);
}
