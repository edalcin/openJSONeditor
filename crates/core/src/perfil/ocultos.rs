//! Chaves ocultas de cada arquivo.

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

/// De quantos arquivos as chaves ocultas são lembradas.
pub const ARQUIVOS_COM_OCULTOS: usize = 200;

const ARQUIVO: &str = "campos-ocultos.json";
const ARQUIVOS: &str = "arquivos";

/// Chaves que o Diagrama não mostra em cada arquivo, do que mudou por último ao mais antigo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OcultosPorArquivo(Vec<(PathBuf, ChavesOcultas)>);

impl OcultosPorArquivo {
    /// Um arquivo ausente ou inválido vale como nada oculto.
    pub fn ler(pasta: &Path) -> Self {
        let itens = ler_objeto(&pasta.join(ARQUIVO)).ok().flatten().unwrap_or_default();
        let arquivos = itens.get(ARQUIVOS).and_then(Value::as_array).into_iter().flatten();
        let arquivos = arquivos.filter_map(|item| {
            Some((item["arquivo"].as_str()?.into(), ler_chaves(&item["chaves"])))
        });
        Self(arquivos.take(ARQUIVOS_COM_OCULTOS).collect())
    }

    pub fn gravar(&self, pasta: &Path, recuperacao: &Path) -> Result<(), FalhaAoGravar> {
        // Um caminho que não é Unicode válido não cabe em JSON.
        let arquivos = self.0.iter().filter_map(|(arquivo, chaves)| {
            Some(json!({ "arquivo": arquivo.to_str()?, "chaves": **chaves }))
        });
        let mut itens = Map::new();
        itens.insert(ARQUIVOS.into(), arquivos.collect());
        gravar_objeto(&pasta.join(ARQUIVO), itens, recuperacao)
    }

    pub fn do_arquivo(&self, caminho: &Path) -> ChavesOcultas {
        let achado = self.0.iter().find(|(arquivo, _)| mesmo_caminho(arquivo, caminho));
        achado.map(|(_, chaves)| chaves.clone()).unwrap_or_default()
    }

    /// Lembra as chaves do arquivo no lugar das que havia.
    pub fn lembrar(&mut self, caminho: &Path, chaves: ChavesOcultas) {
        self.0.retain(|(arquivo, _)| !mesmo_caminho(arquivo, caminho));
        if !chaves.is_empty() {
            self.0.insert(0, (caminho.to_owned(), chaves));
            self.0.truncate(ARQUIVOS_COM_OCULTOS);
        }
    }

    /// Esquece tudo, também em disco.
    pub fn apagar(&mut self, pasta: &Path) -> io::Result<()> {
        self.0.clear();
        ignorar_ausente(fs::remove_file(pasta.join(ARQUIVO)))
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
