//! Escolhas da última exportação de imagem.

use super::{gravar_objeto, ignorar_ausente, ler_objeto};
use crate::{
    arquivo::FalhaAoGravar,
    exportacao::{ESCALAS, Formato},
};
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const ARQUIVO: &str = "exportacao.json";
const FORMATO: &str = "formato";
const ESCALA: &str = "escala";
const TRANSPARENTE: &str = "fundoTransparente";
const PASTA: &str = "pasta";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EscolhasDaExportacao {
    pub formato: Formato,
    /// Uma das [`ESCALAS`], só para o PNG.
    pub escala: u8,
    pub transparente: bool,
    /// Da última imagem salva.
    pub pasta: Option<PathBuf>,
}

impl Default for EscolhasDaExportacao {
    fn default() -> Self {
        Self { formato: Formato::Png, escala: 2, transparente: false, pasta: None }
    }
}

impl EscolhasDaExportacao {
    /// O que falta ou não vale fica no padrão.
    pub fn ler(pasta: &Path) -> Self {
        let mut escolhas = Self::default();
        let Ok(Some(itens)) = ler_objeto(&pasta.join(ARQUIVO)) else { return escolhas };
        let formato = itens.get(FORMATO).and_then(Value::as_str);
        if let Some(formato) = Formato::TODOS.into_iter().find(|f| Some(f.extensao()) == formato) {
            escolhas.formato = formato;
        }
        let escala = itens.get(ESCALA).and_then(Value::as_u64);
        if let Some(escala) = ESCALAS.into_iter().find(|&e| Some(u64::from(e)) == escala) {
            escolhas.escala = escala;
        }
        escolhas.transparente = itens.get(TRANSPARENTE).and_then(Value::as_bool).unwrap_or(false);
        escolhas.pasta = itens.get(PASTA).and_then(Value::as_str).map(Into::into);
        escolhas
    }

    pub fn gravar(&self, pasta: &Path, recuperacao: &Path) -> Result<(), FalhaAoGravar> {
        let mut itens = Map::new();
        itens.insert(FORMATO.into(), json!(self.formato.extensao()));
        itens.insert(ESCALA.into(), json!(self.escala));
        itens.insert(TRANSPARENTE.into(), json!(self.transparente));
        // Um caminho que não é Unicode válido não cabe em JSON.
        itens.insert(PASTA.into(), json!(self.pasta.as_ref().and_then(|pasta| pasta.to_str())));
        gravar_objeto(&pasta.join(ARQUIVO), itens, recuperacao)
    }

    /// Esquece tudo, também em disco.
    pub fn apagar(&mut self, pasta: &Path) -> io::Result<()> {
        *self = Self::default();
        ignorar_ausente(fs::remove_file(pasta.join(ARQUIVO)))
    }
}
