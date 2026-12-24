//! Dados do aplicativo no perfil do usuário: preferências, recentes, sessão, Rascunhos e log.
//!
//! As pastas entram por parâmetro. Todas são criadas na primeira gravação.

mod registro;
mod sessao;

use crate::arquivo::{self, FalhaAoAbrir, FalhaAoGravar, Motivo, mesmo_caminho};
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub use registro::{Ocorrencia, Registro, TAMANHO_DO_REGISTRO};
pub use sessao::{AbaGuardada, Rascunho, Rascunhos, Sessao};

/// Quantos arquivos recentes são lembrados.
pub const RECENTES: usize = 10;

const ARQUIVO_DE_PREFERENCIAS: &str = "preferencias.json";
const ARQUIVO_DE_RECENTES: &str = "recentes.json";
const PASTA_PADRAO: &str = "pastaPadrao";
const RESTAURAR_ABAS: &str = "restaurarAbas";
const ARQUIVOS: &str = "arquivos";
const ULTIMA_PASTA: &str = "ultimaPasta";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferencias {
    /// Onde "Abrir" e "Salvar como" começam na falta de outra. Ausente, vale Documentos.
    pub pasta_padrao: Option<PathBuf>,
    /// Trazer de volta as abas e as alterações não salvas. Desligada, nenhum Rascunho é gravado.
    pub restaurar_abas: bool,
}

impl Default for Preferencias {
    fn default() -> Self {
        Self { pasta_padrao: None, restaurar_abas: true }
    }
}

/// O que foi encontrado no arquivo de preferências.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leitura {
    Ausente,
    /// O arquivo, ou algum item dele, não pôde ser usado, e valem os padrões no lugar.
    Invalida,
    Valida,
}

impl Preferencias {
    pub fn ler(pasta: &Path) -> (Self, Leitura) {
        let padrao = Self::default();
        let mut itens = match ler_objeto(&pasta.join(ARQUIVO_DE_PREFERENCIAS)) {
            Ok(Some(itens)) => itens,
            Ok(None) => return (padrao, Leitura::Ausente),
            Err(()) => return (padrao, Leitura::Invalida),
        };
        let pasta_padrao = match itens.remove(PASTA_PADRAO) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(pasta)) => Ok(Some(pasta.into())),
            Some(_) => Err(()),
        };
        let restaurar_abas = match itens.remove(RESTAURAR_ABAS) {
            None => Ok(padrao.restaurar_abas),
            Some(Value::Bool(restaurar)) => Ok(restaurar),
            Some(_) => Err(()),
        };
        let valida = pasta_padrao.is_ok() && restaurar_abas.is_ok();
        let lidas = Self {
            pasta_padrao: pasta_padrao.unwrap_or_default(),
            restaurar_abas: restaurar_abas.unwrap_or(padrao.restaurar_abas),
        };
        (lidas, if valida { Leitura::Valida } else { Leitura::Invalida })
    }

    /// Grava as preferências e mantém os itens do arquivo que esta versão não conhece.
    ///
    /// Um arquivo que não é um objeto JSON é substituído.
    pub fn gravar(&self, pasta: &Path, recuperacao: &Path) -> Result<(), FalhaAoGravar> {
        let caminho = pasta.join(ARQUIVO_DE_PREFERENCIAS);
        let mut itens = ler_objeto(&caminho).ok().flatten().unwrap_or_default();
        itens.insert(PASTA_PADRAO.into(), json!(self.pasta_padrao));
        itens.insert(RESTAURAR_ABAS.into(), json!(self.restaurar_abas));
        gravar_objeto(&caminho, itens, recuperacao)
    }
}

/// Últimos arquivos abertos ou salvos, do mais novo ao mais antigo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recentes {
    arquivos: Vec<PathBuf>,
    ultima_pasta: Option<PathBuf>,
}

impl Recentes {
    /// Um arquivo ausente ou inválido vale como lista vazia.
    pub fn ler(pasta: &Path) -> Self {
        let Ok(Some(itens)) = ler_objeto(&pasta.join(ARQUIVO_DE_RECENTES)) else {
            return Self::default();
        };
        let arquivos = itens.get(ARQUIVOS).and_then(Value::as_array).into_iter().flatten();
        Self {
            arquivos: arquivos.filter_map(Value::as_str).map(Into::into).take(RECENTES).collect(),
            ultima_pasta: itens.get(ULTIMA_PASTA).and_then(Value::as_str).map(Into::into),
        }
    }

    pub fn gravar(&self, pasta: &Path, recuperacao: &Path) -> Result<(), FalhaAoGravar> {
        // Um caminho que não é Unicode válido não cabe em JSON.
        let arquivos: Vec<&str> = self.arquivos.iter().filter_map(|c| c.to_str()).collect();
        let mut itens = Map::new();
        itens.insert(ARQUIVOS.into(), json!(arquivos));
        let ultima_pasta = self.ultima_pasta.as_ref().and_then(|pasta| pasta.to_str());
        itens.insert(ULTIMA_PASTA.into(), json!(ultima_pasta));
        gravar_objeto(&pasta.join(ARQUIVO_DE_RECENTES), itens, recuperacao)
    }

    pub fn arquivos(&self) -> &[PathBuf] {
        &self.arquivos
    }

    /// Pasta do último arquivo aberto ou salvo. Continua depois de limpar a lista.
    pub fn ultima_pasta(&self) -> Option<&Path> {
        self.ultima_pasta.as_deref()
    }

    /// Põe o arquivo no topo da lista.
    pub fn registrar(&mut self, caminho: &Path) {
        self.arquivos.retain(|recente| !mesmo_caminho(recente, caminho));
        self.arquivos.insert(0, caminho.to_owned());
        self.arquivos.truncate(RECENTES);
        self.ultima_pasta = caminho.parent().map(Path::to_owned);
    }

    pub fn limpar(&mut self) {
        self.arquivos.clear();
    }
}

/// `None` se o arquivo não existe, e erro se não dá para ler um objeto JSON nele.
fn ler_objeto(caminho: &Path) -> Result<Option<Map<String, Value>>, ()> {
    match arquivo::ler(caminho) {
        Ok(lido) => serde_json::from_str(&lido.texto).map(Some).map_err(|_| ()),
        Err(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado)) => Ok(None),
        Err(_) => Err(()),
    }
}

fn gravar_objeto(
    caminho: &Path,
    itens: Map<String, Value>,
    recuperacao: &Path,
) -> Result<(), FalhaAoGravar> {
    if let Some(pasta) = caminho.parent() {
        fs::create_dir_all(pasta)?;
    }
    let texto = format!("{:#}\n", Value::Object(itens));
    arquivo::gravar(caminho, texto.as_bytes(), recuperacao)
}
