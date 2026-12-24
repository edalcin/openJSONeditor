//! Codificações e gravação segura, em pastas temporárias.

use openjsoneditor_core::arquivo::{
    Codificacao, Conferencia, FalhaAoAbrir, FalhaAoGravar, Lido, Motivo, TAMANHO_MAXIMO, Versao,
    abrir, codificar, conferir, decodificar, gravar, identidade, ler, mudou, vigiar,
};
use proptest::prelude::*;
use std::{
    fs::{self, File, OpenOptions},
    os::windows::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, SystemTime},
};
use tempfile::TempDir;

const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;

struct Pasta {
    raiz: TempDir,
    arquivo: PathBuf,
    recuperacao: PathBuf,
}

impl Pasta {
    fn com(conteudo: &[u8]) -> Self {
        let raiz = tempfile::tempdir().unwrap();
        let documentos = raiz.path().join("documentos");
        fs::create_dir(&documentos).unwrap();
        let arquivo = documentos.join("ação.json");
        fs::write(&arquivo, conteudo).unwrap();
        Self { arquivo, recuperacao: raiz.path().join("recuperacao"), raiz }
    }

    fn gravar(&self, bytes: &[u8]) -> Result<(), FalhaAoGravar> {
        gravar(&self.arquivo, bytes, &self.recuperacao)
    }

    /// Abre o arquivo como outro programa, que só permite o compartilhamento dado.
    fn abrir_em_outro_programa(&self, compartilhar: u32) -> File {
        OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(compartilhar)
            .open(&self.arquivo)
            .unwrap()
    }

    fn arquivos_em(pasta: &Path) -> Vec<PathBuf> {
        fs::read_dir(pasta)
            .map(|itens| itens.map(|item| item.unwrap().path()).collect())
            .unwrap_or_default()
    }

    fn conferir_sem_sobras(&self) {
        assert_eq!(
            Self::arquivos_em(self.arquivo.parent().unwrap()),
            std::slice::from_ref(&self.arquivo)
        );
        assert!(Self::arquivos_em(&self.recuperacao).is_empty());
    }
}

#[test]
fn le_cada_codificacao_sem_o_bom() {
    let casos: [(&[u8], Codificacao); 4] = [
        (b"\"\xC3\xA9\"", Codificacao::Utf8),
        (b"\xEF\xBB\xBF\"\xC3\xA9\"", Codificacao::Utf8ComBom),
        (b"\xFF\xFE\"\0\xE9\0\"\0", Codificacao::Utf16Le),
        (b"\xFE\xFF\0\"\0\xE9\0\"", Codificacao::Utf16Be),
    ];
    for (bytes, codificacao) in casos {
        let lido = Lido { texto: "\"é\"".into(), codificacao };
        assert_eq!(decodificar(bytes.to_vec()), Some(lido));
    }
}

#[test]
fn recusa_outras_codificacoes() {
    let casos: [(&str, &[u8]); 7] = [
        ("Latin-1", b"\"\xE9\""),
        ("UTF-16 LE sem BOM", b"{\0}\0"),
        ("UTF-16 BE sem BOM", b"\0{\0}"),
        ("UTF-32 LE com BOM", b"\xFF\xFE\0\0{\0\0\0"),
        ("UTF-32 BE com BOM", b"\0\0\xFE\xFF\0\0\0{"),
        ("UTF-16 com número ímpar de bytes", b"\xFF\xFE{\0}"),
        ("UTF-16 com metade de um par", b"\xFF\xFE\x00\xD8"),
    ];
    for (nome, bytes) in casos {
        assert_eq!(decodificar(bytes.to_vec()), None, "{nome}");
    }
}

proptest! {
    /// O que é aceito volta igual, com fins de linha misturados e qualquer outro conteúdo.
    #[test]
    fn salvar_sem_mudar_nada_repete_os_bytes(
        texto in "([a-z\"{}é😀]|\r\n|\n|\r|\u{feff}|\0){0,40}",
        codificacao in prop::sample::select(vec![
            Codificacao::Utf8,
            Codificacao::Utf8ComBom,
            Codificacao::Utf16Le,
            Codificacao::Utf16Be,
        ]),
    ) {
        let bytes = codificar(texto.clone(), codificacao);
        if let Some(lido) = decodificar(bytes.clone()) {
            prop_assert_eq!(codificar(lido.texto, lido.codificacao), bytes);
        } else {
            prop_assert!(texto.contains('\0'));
        }
    }

    #[test]
    fn bytes_quaisquer_sao_recusados_ou_voltam_iguais(
        bytes in prop::collection::vec(any::<u8>(), 0..12),
    ) {
        if let Some(lido) = decodificar(bytes.clone()) {
            prop_assert_eq!(codificar(lido.texto, lido.codificacao), bytes);
        }
    }
}

#[test]
fn recusa_arquivo_acima_do_limite() {
    let pasta = Pasta::com(b"");
    let arquivo = OpenOptions::new().write(true).open(&pasta.arquivo).unwrap();
    arquivo.set_len(TAMANHO_MAXIMO + 1).unwrap();
    assert_eq!(ler(&pasta.arquivo), Err(FalhaAoAbrir::GrandeDemais));
}

#[test]
fn explica_por_que_nao_abriu() {
    let pasta = Pasta::com(b"{}");
    let inexistente = pasta.raiz.path().join("nada.json");
    assert_eq!(ler(&inexistente), Err(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado)));
    let _aberto = pasta.abrir_em_outro_programa(0);
    assert_eq!(ler(&pasta.arquivo), Err(FalhaAoAbrir::Acesso(Motivo::EmUso)));
}

#[test]
fn grava_por_cima_e_cria_arquivo_novo_sem_deixar_sobras() {
    let pasta = Pasta::com(b"antigo, e mais comprido");
    pasta.gravar(b"novo").unwrap();
    assert_eq!(fs::read(&pasta.arquivo).unwrap(), b"novo");
    pasta.conferir_sem_sobras();

    fs::remove_file(&pasta.arquivo).unwrap();
    pasta.gravar(b"criado").unwrap();
    assert_eq!(fs::read(&pasta.arquivo).unwrap(), b"criado");
    pasta.conferir_sem_sobras();
}

#[test]
fn somente_leitura_nao_e_forcado() {
    let pasta = Pasta::com(b"antigo");
    let mut permissoes = fs::metadata(&pasta.arquivo).unwrap().permissions();
    permissoes.set_readonly(true);
    fs::set_permissions(&pasta.arquivo, permissoes.clone()).unwrap();

    let falha = pasta.gravar(b"novo").unwrap_err();
    assert_eq!(falha, FalhaAoGravar { motivo: Motivo::SomenteLeitura, recuperado: None });
    assert_eq!(fs::read(&pasta.arquivo).unwrap(), b"antigo");
    pasta.conferir_sem_sobras();

    // A pasta temporária só pode ser apagada sem o atributo.
    #[allow(clippy::permissions_set_readonly_false)]
    permissoes.set_readonly(false);
    fs::set_permissions(&pasta.arquivo, permissoes).unwrap();
}

#[test]
fn grava_direto_quando_a_troca_e_impedida() {
    let pasta = Pasta::com(b"antigo, e mais comprido");
    // Sem compartilhar a exclusão, o Windows recusa a troca, mas aceita a escrita.
    let aberto = pasta.abrir_em_outro_programa(FILE_SHARE_READ | FILE_SHARE_WRITE);
    pasta.gravar(b"novo").unwrap();
    drop(aberto);
    assert_eq!(fs::read(&pasta.arquivo).unwrap(), b"novo");
    pasta.conferir_sem_sobras();
}

#[test]
fn escrita_interrompida_deixa_uma_copia_na_recuperacao() {
    let pasta = Pasta::com(b"antigo");
    let aberto = pasta.abrir_em_outro_programa(FILE_SHARE_READ | FILE_SHARE_WRITE);
    // Com o conteúdo travado, a abertura funciona e a escrita falha.
    aberto.lock().unwrap();
    let falha = pasta.gravar(b"novo").unwrap_err();
    assert_eq!(falha.motivo, Motivo::EmUso);
    assert_eq!(fs::read(falha.recuperado.unwrap()).unwrap(), b"novo");
}

#[test]
fn sem_copia_na_recuperacao_o_original_nao_e_tocado() {
    let pasta = Pasta::com(b"antigo");
    // Um arquivo no lugar da pasta impede que ela seja criada.
    fs::write(&pasta.recuperacao, b"").unwrap();
    let aberto = pasta.abrir_em_outro_programa(FILE_SHARE_READ | FILE_SHARE_WRITE);
    pasta.gravar(b"novo").unwrap_err();
    drop(aberto);
    assert_eq!(fs::read(&pasta.arquivo).unwrap(), b"antigo");
}

#[test]
fn arquivo_bloqueado_por_outro_programa_fica_intacto() {
    let pasta = Pasta::com(b"antigo");
    let aberto = pasta.abrir_em_outro_programa(FILE_SHARE_READ);
    let falha = pasta.gravar(b"novo").unwrap_err();
    drop(aberto);
    assert_eq!(falha, FalhaAoGravar { motivo: Motivo::EmUso, recuperado: None });
    assert_eq!(fs::read(&pasta.arquivo).unwrap(), b"antigo");
    pasta.conferir_sem_sobras();
}

#[test]
fn o_mesmo_arquivo_tem_uma_so_identidade() {
    let pasta = Pasta::com(b"{}");
    let em_maiusculas = pasta.arquivo.to_string_lossy().to_uppercase();
    assert_eq!(identidade(Path::new(&em_maiusculas)), identidade(&pasta.arquivo));

    // Antes e depois de ser criado.
    let novo = pasta.arquivo.with_file_name("novo.json");
    let antes = identidade(&novo);
    fs::write(&novo, "{}").unwrap();
    assert_eq!(identidade(&novo), antes);
}

/// Regrava o arquivo com outra data, como outro programa faria algum tempo depois.
fn regravar(caminho: &Path, conteudo: &[u8], segundos: u64) {
    fs::write(caminho, conteudo).unwrap();
    let data = SystemTime::now() + Duration::from_secs(segundos);
    File::options().write(true).open(caminho).unwrap().set_modified(data).unwrap();
}

#[test]
fn conferir_percebe_outro_conteudo_do_mesmo_tamanho() {
    let pasta = Pasta::com(b"[1]");
    let (_, aberta) = abrir(&pasta.arquivo).unwrap();
    assert_eq!(conferir(&pasta.arquivo, Some(&aberta), 100), Conferencia::Igual);
    assert!(!mudou(&pasta.arquivo, &[aberta]));

    regravar(&pasta.arquivo, b"[2]", 10);
    let Conferencia::Regravado(nova, Some(lido)) = conferir(&pasta.arquivo, Some(&aberta), 100)
    else {
        panic!("a mudança não foi percebida")
    };
    assert_eq!(lido.texto, "[2]");
    assert!(!nova.mesmo_conteudo(&aberta));
    assert!(mudou(&pasta.arquivo, &[aberta]));
    assert!(!mudou(&pasta.arquivo, &[aberta, nova]));
}

#[test]
fn regravar_o_mesmo_conteudo_nao_e_uma_mudanca() {
    let pasta = Pasta::com(b"[1]");
    let (_, aberta) = abrir(&pasta.arquivo).unwrap();
    regravar(&pasta.arquivo, b"[1]", 10);
    assert!(!mudou(&pasta.arquivo, &[aberta]));
    // Acima do limite o Texto não vem, e o resumo é o mesmo da leitura inteira.
    let Conferencia::Regravado(nova, None) = conferir(&pasta.arquivo, Some(&aberta), 2) else {
        panic!("o Texto não deveria vir")
    };
    assert!(nova.mesmo_conteudo(&aberta));
}

#[test]
fn a_propria_gravacao_nao_e_de_outro_programa() {
    let pasta = Pasta::com(b"[1]");
    pasta.gravar(b"[1, 2]").unwrap();
    let gravada = Versao::gravada(&pasta.arquivo, b"[1, 2]");
    assert_eq!(conferir(&pasta.arquivo, Some(&gravada), 100), Conferencia::Igual);
}

#[test]
fn conferir_distingue_apagado_de_inacessivel() {
    let pasta = Pasta::com(b"[1]");
    let (_, aberta) = abrir(&pasta.arquivo).unwrap();
    regravar(&pasta.arquivo, b"[1, 2]", 10);
    let outro = pasta.abrir_em_outro_programa(0);
    assert_eq!(conferir(&pasta.arquivo, Some(&aberta), 100), Conferencia::Inacessivel);
    // Sem poder comparar, quem vai gravar precisa perguntar.
    assert!(mudou(&pasta.arquivo, &[aberta]));
    drop(outro);

    fs::remove_file(&pasta.arquivo).unwrap();
    assert_eq!(conferir(&pasta.arquivo, Some(&aberta), 100), Conferencia::Ausente);
    assert!(!mudou(&pasta.arquivo, &[aberta]), "salvar recria o arquivo sem perguntar");
}

#[test]
fn a_vigia_avisa_ate_ser_descartada() {
    let pasta = Pasta::com(b"[1]");
    let (envio, avisos) = mpsc::channel();
    let vigia = vigiar(pasta.arquivo.parent().unwrap(), move || {
        let _ = envio.send(());
    })
    .unwrap();
    let prazo = Duration::from_secs(10);
    avisos.recv_timeout(prazo).expect("aviso do começo");
    fs::write(&pasta.arquivo, b"[1, 2]").unwrap();
    avisos.recv_timeout(prazo).expect("aviso da mudança");
    drop(vigia);
    // A thread termina e solta o canal.
    while avisos.recv_timeout(prazo).is_ok() {}
    assert_eq!(avisos.recv_timeout(prazo), Err(mpsc::RecvTimeoutError::Disconnected));
}
