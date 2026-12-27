//! Dados do aplicativo no perfil do usuário: preferências, recentes, escolhas da
//! exportação, chaves ocultas, arranjo das Visões, schemas associados, sessão, Rascunhos e log.
//!
//! As pastas entram por parâmetro. Todas são criadas na primeira gravação.

mod exportacao;
mod por_arquivo;
mod preferencias;
mod registro;
mod sessao;

use crate::arquivo::{self, FalhaAoAbrir, FalhaAoGravar, Motivo, mesmo_caminho};
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub use exportacao::EscolhasDaExportacao;
pub use por_arquivo::{
    ARQUIVOS_LEMBRADOS, Arranjo, ArranjosPorArquivo, Associacao, EsquemasPorArquivo, Lembrado,
    OcultosPorArquivo, PorArquivo,
};
pub use preferencias::{Leitura, Preferencias, TAMANHOS_DA_LETRA, Tema};
pub use registro::{Ocorrencia, Registro, TAMANHO_DO_REGISTRO};
pub use sessao::{AbaGuardada, Rascunho, Rascunhos, Sessao};

/// Quantos arquivos recentes são lembrados.
pub const RECENTES: usize = 10;

const ARQUIVO_DE_RECENTES: &str = "recentes.json";
const ARQUIVOS: &str = "arquivos";
const ULTIMA_PASTA: &str = "ultimaPasta";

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

    /// Esquece tudo, também em disco.
    pub fn apagar(&mut self, pasta: &Path) -> io::Result<()> {
        *self = Self::default();
        ignorar_ausente(fs::remove_file(pasta.join(ARQUIVO_DE_RECENTES)))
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

fn ignorar_ausente(resultado: io::Result<()>) -> io::Result<()> {
    resultado.or_else(|erro| match erro.kind() {
        io::ErrorKind::NotFound => Ok(()),
        _ => Err(erro),
    })
}
