//! O que se lembra de cada arquivo: as chaves ocultas, o arranjo das Visões e o schema.

use super::{gravar_objeto, ignorar_ausente, ler_objeto};
use crate::{
    arquivo::{FalhaAoGravar, mesmo_caminho},
    projecao::ChavesOcultas,
};
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// De quantos arquivos cada lista se lembra.
pub const ARQUIVOS_LEMBRADOS: usize = 200;

const ARQUIVOS: &str = "arquivos";

/// Algo que o usuário escolheu para um arquivo. O valor padrão não precisa ser lembrado.
pub trait Lembrado: Clone + Default + PartialEq {
    /// Nome do arquivo do perfil.
    const ARQUIVO: &str;

    fn escrever(&self) -> Map<String, Value>;

    /// O que é inválido vale como o padrão.
    fn ler(itens: &Value) -> Self;
}

/// Do arquivo que mudou por último ao mais antigo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PorArquivo<T>(Vec<(PathBuf, T)>);

/// Chaves que o Diagrama não mostra em cada arquivo.
pub type OcultosPorArquivo = PorArquivo<ChavesOcultas>;
pub type ArranjosPorArquivo = PorArquivo<Arranjo>;
pub type EsquemasPorArquivo = PorArquivo<Associacao>;

impl<T: Lembrado> PorArquivo<T> {
    /// Um arquivo ausente ou inválido vale como nada lembrado.
    pub fn ler(pasta: &Path) -> Self {
        let itens = ler_objeto(&pasta.join(T::ARQUIVO)).ok().flatten().unwrap_or_default();
        let arquivos = itens.get(ARQUIVOS).and_then(Value::as_array).into_iter().flatten();
        let arquivos =
            arquivos.filter_map(|item| Some((item["arquivo"].as_str()?.into(), T::ler(item))));
        Self(arquivos.take(ARQUIVOS_LEMBRADOS).collect())
    }

    pub fn gravar(&self, pasta: &Path, recuperacao: &Path) -> Result<(), FalhaAoGravar> {
        // Um caminho que não é Unicode válido não cabe em JSON.
        let arquivos = self.0.iter().filter_map(|(arquivo, lembrado)| {
            let mut itens = lembrado.escrever();
            itens.insert("arquivo".into(), arquivo.to_str()?.into());
            Some(Value::from(itens))
        });
        let mut itens = Map::new();
        itens.insert(ARQUIVOS.into(), arquivos.collect());
        gravar_objeto(&pasta.join(T::ARQUIVO), itens, recuperacao)
    }

    pub fn do_arquivo(&self, caminho: &Path) -> T {
        let achado = self.0.iter().find(|(arquivo, _)| mesmo_caminho(arquivo, caminho));
        achado.map(|(_, lembrado)| lembrado.clone()).unwrap_or_default()
    }

    /// Põe o que se lembra do arquivo no lugar do que havia. Informa se mudou algo.
    pub fn lembrar(&mut self, caminho: &Path, novo: T) -> bool {
        if self.do_arquivo(caminho) == novo {
            return false;
        }
        self.0.retain(|(arquivo, _)| !mesmo_caminho(arquivo, caminho));
        if novo != T::default() {
            self.0.insert(0, (caminho.to_owned(), novo));
            self.0.truncate(ARQUIVOS_LEMBRADOS);
        }
        true
    }

    /// Esquece tudo, também em disco.
    pub fn apagar(&mut self, pasta: &Path) -> io::Result<()> {
        self.0.clear();
        ignorar_ausente(fs::remove_file(pasta.join(T::ARQUIVO)))
    }
}

impl Lembrado for ChavesOcultas {
    const ARQUIVO: &str = "campos-ocultos.json";

    fn escrever(&self) -> Map<String, Value> {
        Map::from_iter([("chaves".into(), json!(**self))])
    }

    fn ler(itens: &Value) -> Self {
        ler_chaves(&itens["chaves"])
    }
}

/// O que não é um texto é ignorado.
pub(super) fn ler_chaves(chaves: &Value) -> ChavesOcultas {
    let chaves = chaves.as_array().into_iter().flatten();
    chaves
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect::<std::collections::BTreeSet<_>>()
        .into()
}

/// O schema que o usuário escolheu para um Documento.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Associacao {
    /// Ausente se vale o que o próprio Documento declara.
    pub esquema: Option<PathBuf>,
    /// A validação está desligada, com ou sem um schema escolhido.
    pub desligada: bool,
}

impl Lembrado for Associacao {
    const ARQUIVO: &str = "esquemas.json";

    fn escrever(&self) -> Map<String, Value> {
        // Um caminho que não é Unicode válido não cabe em JSON.
        let esquema = self.esquema.as_ref().and_then(|esquema| esquema.to_str());
        Map::from_iter([
            ("esquema".into(), json!(esquema)),
            ("desligada".into(), json!(self.desligada)),
        ])
    }

    fn ler(itens: &Value) -> Self {
        Self {
            esquema: itens["esquema"].as_str().map(Into::into),
            desligada: itens["desligada"].as_bool().unwrap_or(false),
        }
    }
}

/// Visões ligadas e as divisórias entre elas. Há sempre pelo menos uma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arranjo {
    pub diagrama: bool,
    pub arvore: bool,
    pub tabela: bool,
    /// Parte da largura que fica com o Diagrama, ao lado da Árvore, de 0 a 1.
    pub divisoria: f64,
    /// Parte da altura que fica com as Visões acima da Tabela, de 0 a 1.
    pub divisoria_da_tabela: f64,
}

impl Default for Arranjo {
    fn default() -> Self {
        Self {
            diagrama: true,
            arvore: false,
            tabela: false,
            divisoria: 0.5,
            divisoria_da_tabela: 0.5,
        }
    }
}

impl Lembrado for Arranjo {
    const ARQUIVO: &str = "visoes.json";

    fn escrever(&self) -> Map<String, Value> {
        let Self { diagrama, arvore, tabela, divisoria, divisoria_da_tabela } = self;
        Map::from_iter([
            ("diagrama".into(), json!(diagrama)),
            ("arvore".into(), json!(arvore)),
            ("tabela".into(), json!(tabela)),
            ("divisoria".into(), json!(divisoria)),
            ("divisoria_da_tabela".into(), json!(divisoria_da_tabela)),
        ])
    }

    fn ler(itens: &Value) -> Self {
        let arvore = itens["arvore"].as_bool().unwrap_or(false);
        let tabela = itens["tabela"].as_bool().unwrap_or(false);
        let parte = |nome: &str, padrao: f64| {
            itens[nome].as_f64().filter(|parte| (0.0..=1.0).contains(parte)).unwrap_or(padrao)
        };
        let padrao = Self::default();
        Self {
            diagrama: itens["diagrama"].as_bool().unwrap_or(true) || !(arvore || tabela),
            arvore,
            tabela,
            divisoria: parte("divisoria", padrao.divisoria),
            divisoria_da_tabela: parte("divisoria_da_tabela", padrao.divisoria_da_tabela),
        }
    }
}
