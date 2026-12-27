//! Preferências e recentes, em pastas temporárias.

use openjsoneditor_core::{
    analise::TipoDeAviso,
    arquivo::Motivo,
    exportacao::Formato,
    idioma::Idioma,
    perfil::{
        ARQUIVOS_LEMBRADOS, Arranjo, ArranjosPorArquivo, Associacao, EscolhasDaExportacao,
        EsquemasPorArquivo, Leitura, Ocorrencia, OcultosPorArquivo, Preferencias, RECENTES,
        Rascunho, Rascunhos, Recentes, Registro, Tema,
    },
    projecao::ChavesOcultas,
};
use std::{collections::BTreeSet, fs, path::Path, sync::atomic::AtomicBool};

/// Preferências em que nenhum item tem o valor padrão.
fn outras() -> Preferencias {
    Preferencias {
        idioma: Some(Idioma::Ingles),
        tema: Some(Tema::Escuro),
        pasta_padrao: Some(r"C:\Dados\ação".into()),
        restaurar_abas: false,
        seguir_cursor: false,
        cores_por_chave: false,
        tamanho_da_letra: 20,
    }
}

fn ler_de(conteudo: &str, em_uso: &Preferencias) -> (Preferencias, Leitura) {
    let pasta = tempfile::tempdir().unwrap();
    let arquivo = Preferencias::caminho(pasta.path());
    fs::write(&arquivo, conteudo).unwrap();
    let lidas = Preferencias::ler(pasta.path(), em_uso);
    assert_eq!(fs::read_to_string(arquivo).unwrap(), conteudo, "ler não muda o arquivo");
    lidas
}

fn gravar_em(conteudo: &str, preferencias: &Preferencias) -> String {
    let pasta = tempfile::tempdir().unwrap();
    let arquivo = Preferencias::caminho(pasta.path());
    fs::write(&arquivo, conteudo).unwrap();
    preferencias.gravar(pasta.path(), pasta.path()).unwrap();
    let padrao = Preferencias::default();
    let lidas = Preferencias::ler(pasta.path(), &padrao);
    assert_eq!(lidas, (preferencias.clone(), Leitura::Valida), "{conteudo}");
    fs::read_to_string(arquivo).unwrap()
}

#[test]
fn preferencias_voltam_como_foram_gravadas() {
    let raiz = tempfile::tempdir().unwrap();
    let pasta = raiz.path().join("ainda não existe");
    let padrao = Preferencias::default();
    assert_eq!(Preferencias::ler(&pasta, &padrao), (padrao.clone(), Leitura::Ausente));
    for preferencias in [outras(), padrao.clone()] {
        preferencias.gravar(&pasta, raiz.path()).unwrap();
        assert_eq!(Preferencias::ler(&pasta, &outras()), (preferencias, Leitura::Valida));
    }
}

#[test]
fn um_arquivo_inutil_mantem_as_preferencias_em_uso() {
    for conteudo in ["", "{", "[]", "3"] {
        assert_eq!(ler_de(conteudo, &outras()), (outras(), Leitura::Invalida), "{conteudo}");
        gravar_em(conteudo, &outras());
    }
}

type Mudar = fn(&mut Preferencias);

#[test]
fn um_item_invalido_mantem_so_o_seu_valor_em_uso() {
    let em_uso = outras();
    let casos: [(&str, Mudar); 9] = [
        (r#""idioma": "fr""#, |p| p.idioma = outras().idioma),
        (r#""tema": null"#, |p| p.tema = outras().tema),
        (r#""pastaPadrao": 3"#, |p| p.pasta_padrao = outras().pasta_padrao),
        (r#""restaurarAbas": 1"#, |p| p.restaurar_abas = false),
        (r#""vistaSegueCursor": "não""#, |p| p.seguir_cursor = false),
        (r#""coresPorChave": []"#, |p| p.cores_por_chave = false),
        (r#""tamanhoDaLetra": 9"#, |p| p.tamanho_da_letra = 20),
        (r#""tamanhoDaLetra": 25"#, |p| p.tamanho_da_letra = 20),
        (r#""tamanhoDaLetra": 269"#, |p| p.tamanho_da_letra = 20),
    ];
    for (item, manter) in casos {
        // O que não está no arquivo volta ao padrão.
        let mut esperadas = Preferencias::default();
        manter(&mut esperadas);
        let lidas = ler_de(&format!("{{{item}}}"), &em_uso);
        assert_eq!(lidas, (esperadas, Leitura::Invalida), "{item}");
    }
}

#[test]
fn gravar_preferencias_so_troca_o_que_mudou() {
    let antes = "{\r\n  // Para apresentações\r\n  \"tamanhoDaLetra\": 18, // px\r\n  \
                 \"deOutraVersao\": [1, 2],\r\n  \"idioma\": \"windows\", \"tema\": \"claro\",\r\n  \
                 \"pastaPadrao\": null, \"restaurarAbas\": true,\r\n  \
                 \"vistaSegueCursor\": true, \"coresPorChave\": true,\r\n}";
    let preferencias = Preferencias { tamanho_da_letra: 24, ..Default::default() };
    let depois = gravar_em(antes, &preferencias);
    assert_eq!(depois, antes.replace("18", "24").replace("claro", "windows"));
}

#[test]
fn gravar_preferencias_completa_as_que_faltam() {
    for conteudo in ["{}", r#"{"deOutraVersao": [1, 2]}"#, "{\n  \"tema\": \"claro\"\n}\n"] {
        let depois = gravar_em(conteudo, &outras());
        assert_eq!(depois.contains("deOutraVersao"), conteudo.contains("deOutraVersao"));
    }
}

#[test]
fn preferencias_que_nao_valem_geram_avisos_no_trecho() {
    let texto = r#"{"tema": "verde", "tamanhoDaLetra": 13, "tamanho": 1, "restaurarAbas": 0,}"#;
    let conteudo = Preferencias::analisar(texto.into(), &AtomicBool::new(false)).unwrap();
    let avisos = conteudo.estrutura().avisos().iter();
    let avisos: Vec<_> =
        avisos.map(|aviso| (aviso.tipo, &texto[aviso.trecho.intervalo()])).collect();
    assert_eq!(
        avisos,
        [
            (TipoDeAviso::PreferenciaInvalida, r#""verde""#),
            (TipoDeAviso::PreferenciaDesconhecida, r#""tamanho""#),
            (TipoDeAviso::PreferenciaInvalida, "0"),
            (TipoDeAviso::NaoEstrito, ","),
        ]
    );
}

#[test]
fn apagar_dados_locais_nao_deixa_nada_para_tras() {
    let pasta = tempfile::tempdir().unwrap();
    let local = pasta.path();
    let mut recentes = Recentes::default();
    recentes.registrar(Path::new(r"C:\Dados\a.json"));
    recentes.gravar(local, local).unwrap();
    let mut escolhas = outras_escolhas();
    escolhas.gravar(local, local).unwrap();
    let mut ocultos = OcultosPorArquivo::default();
    ocultos.lembrar(Path::new(r"C:\a.json"), chaves(&["a"]));
    ocultos.gravar(local, local).unwrap();
    let mut arranjos = ArranjosPorArquivo::default();
    let com_a_arvore = Arranjo { arvore: true, ..Default::default() };
    arranjos.lembrar(Path::new(r"C:\a.json"), com_a_arvore);
    arranjos.gravar(local, local).unwrap();
    let mut esquemas = EsquemasPorArquivo::default();
    let desligada = Associacao { desligada: true, ..Default::default() };
    esquemas.lembrar(Path::new(r"C:\a.json"), desligada);
    esquemas.gravar(local, local).unwrap();
    let rascunhos = Rascunhos::em(local);
    for nome in ["um", "dois"] {
        rascunhos.gravar(nome, &Rascunho::default(), ["{}"].into_iter()).unwrap();
    }
    let registro = Registro::novo(local);
    registro.escrever(Ocorrencia::Falha { operacao: "abrir", motivo: Motivo::EmUso }).unwrap();

    // A segunda vez não encontra nada, e não falha.
    for _ in 0..2 {
        recentes.apagar(local).unwrap();
        escolhas.apagar(local).unwrap();
        ocultos.apagar(local).unwrap();
        arranjos.apagar(local).unwrap();
        esquemas.apagar(local).unwrap();
        rascunhos.apagar_todos().unwrap();
        registro.apagar().unwrap();
        assert_eq!(recentes, Recentes::default());
        let restantes = fs::read_dir(local).unwrap().map(|item| item.unwrap().path());
        let arquivos: Vec<_> = restantes.filter(|caminho| caminho.is_file()).collect();
        assert!(arquivos.is_empty(), "{arquivos:?}");
        assert_eq!(fs::read_dir(local.join("rascunhos")).unwrap().count(), 0);
    }
}

fn chaves(nomes: &[&str]) -> ChavesOcultas {
    nomes.iter().map(|&nome| nome.to_owned()).collect::<BTreeSet<_>>().into()
}

#[test]
fn as_chaves_ocultas_voltam_com_o_seu_arquivo() {
    let pasta = tempfile::tempdir().unwrap();
    let (um, outro) = (Path::new(r"C:\Dados\ação.json"), Path::new(r"C:\Dados\b.json"));
    let mut ocultos = OcultosPorArquivo::default();
    ocultos.lembrar(um, chaves(&["antiga"]));
    ocultos.lembrar(outro, chaves(&["b"]));
    ocultos.lembrar(um, chaves(&["é", "\"\n"]));
    ocultos.gravar(pasta.path(), pasta.path()).unwrap();
    let mut lidos = OcultosPorArquivo::ler(pasta.path());
    assert_eq!(lidos, ocultos);
    assert_eq!(lidos.do_arquivo(Path::new(r"c:\dados\AÇÃO.json")), chaves(&["é", "\"\n"]));

    lidos.lembrar(um, chaves(&[]));
    assert_eq!(lidos.do_arquivo(um), chaves(&[]));
    // O que mudou há mais tempo dá lugar aos novos.
    for numero in 0..ARQUIVOS_LEMBRADOS {
        lidos.lembrar(Path::new(&format!(r"C:\{numero}.json")), chaves(&["a"]));
    }
    assert_eq!(lidos.do_arquivo(outro), chaves(&[]));
    assert_eq!(lidos.do_arquivo(Path::new(r"C:\0.json")), chaves(&["a"]));
}

#[test]
fn o_arranjo_das_visoes_volta_com_o_seu_arquivo_e_nunca_sem_visao() {
    let pasta = tempfile::tempdir().unwrap();
    let ler = |arquivo: &str| ArranjosPorArquivo::ler(pasta.path()).do_arquivo(Path::new(arquivo));
    let sem_diagrama = Arranjo {
        diagrama: false,
        tabela: true,
        divisoria: 0.3,
        divisoria_da_tabela: 0.7,
        ..Default::default()
    };
    let mut arranjos = ArranjosPorArquivo::default();
    assert!(arranjos.lembrar(Path::new(r"C:\a.json"), sem_diagrama));
    assert!(!arranjos.lembrar(Path::new(r"C:\A.json"), sem_diagrama), "nada a gravar");
    arranjos.gravar(pasta.path(), pasta.path()).unwrap();
    assert_eq!(ler(r"C:\a.json"), sem_diagrama);
    assert_eq!(ler(r"C:\b.json"), Arranjo::default());

    let invalido = r#"{"arquivos": [
        {"arquivo": "C:\\a.json", "diagrama": false, "arvore": false, "divisoria": 7}
    ]}"#;
    fs::write(pasta.path().join("visoes.json"), invalido).unwrap();
    assert_eq!(ler(r"C:\a.json"), Arranjo::default());
}

#[test]
fn a_associacao_volta_mesmo_com_a_validacao_desligada() {
    let pasta = tempfile::tempdir().unwrap();
    let documento = Path::new(r"C:\Dados\a.json");
    let desligada = Associacao { esquema: Some(r"D:\ação.json".into()), desligada: true };
    let mut esquemas = EsquemasPorArquivo::default();
    esquemas.lembrar(documento, desligada.clone());
    esquemas.gravar(pasta.path(), pasta.path()).unwrap();
    assert_eq!(EsquemasPorArquivo::ler(pasta.path()).do_arquivo(documento), desligada);
}

fn outras_escolhas() -> EscolhasDaExportacao {
    EscolhasDaExportacao {
        formato: Formato::Svg,
        escala: 3,
        transparente: true,
        pasta: Some(r"C:\Dados\ação".into()),
    }
}

#[test]
fn escolhas_da_exportacao_voltam_como_foram_gravadas() {
    let pasta = tempfile::tempdir().unwrap();
    let ler = || EscolhasDaExportacao::ler(pasta.path());
    assert_eq!(ler(), EscolhasDaExportacao::default());
    outras_escolhas().gravar(pasta.path(), pasta.path()).unwrap();
    assert_eq!(ler(), outras_escolhas());

    // Uma escala que não existe não pode chegar ao desenho.
    let invalidas = r#"{"formato": "gif", "escala": 4, "fundoTransparente": true}"#;
    fs::write(pasta.path().join("exportacao.json"), invalidas).unwrap();
    assert_eq!(ler(), EscolhasDaExportacao { transparente: true, ..Default::default() });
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
