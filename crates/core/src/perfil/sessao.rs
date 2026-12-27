//! Abas da última sessão e Rascunhos dos Documentos com alterações não salvas.

use super::{
    gravar_objeto, ignorar_ausente, ler_objeto,
    por_arquivo::{Arranjo, Associacao, Lembrado as _, ler_chaves},
};
use crate::{
    arquivo::{Codificacao, FalhaAoGravar, Versao, escrever_novo, mesmo_caminho},
    projecao::ChavesOcultas,
};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, BufWriter, Write as _},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const ARQUIVO_DA_SESSAO: &str = "sessao.json";
const PASTA_DOS_RASCUNHOS: &str = "rascunhos";
const EXTENSAO: &str = "rascunho";

/// Uma aba, como estava na última sessão.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AbaGuardada {
    pub arquivo: Option<PathBuf>,
    /// Número no nome de um Documento sem arquivo.
    pub numero: usize,
    /// Nome do Rascunho. Ao ler a sessão, só está presente se o Rascunho existe.
    pub rascunho: Option<String>,
    /// Canto superior esquerdo e zoom da vista do Diagrama.
    pub vista: Option<[f64; 3]>,
    /// Chaves ocultas de um Documento sem arquivo. As dos outros ficam em [`OcultosPorArquivo`].
    ///
    /// [`OcultosPorArquivo`]: super::OcultosPorArquivo
    pub ocultas: ChavesOcultas,
    /// Também só de um Documento sem arquivo.
    pub arranjo: Arranjo,
    /// Também só de um Documento sem arquivo.
    pub associacao: Associacao,
    /// Número da aba sem arquivo que é o schema deste Documento, no lugar do de `associacao`.
    pub esquema_em_aba: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sessao {
    pub abas: Vec<AbaGuardada>,
    pub ativa: usize,
}

impl Sessao {
    /// Lê a última sessão. Um Rascunho que ela não conhece, como o de uma falha antes de ela ser
    /// gravada, vira uma aba no fim.
    pub fn ler(pasta: &Path) -> Self {
        let itens = ler_objeto(&pasta.join(ARQUIVO_DA_SESSAO)).ok().flatten().unwrap_or_default();
        let abas = itens.get("abas").and_then(Value::as_array).into_iter().flatten();
        let rascunhos = Rascunhos::em(pasta);
        let mut soltos = rascunhos.nomes();
        let mut abas: Vec<AbaGuardada> = abas.map(ler_aba).collect();
        for aba in &mut abas {
            aba.rascunho = aba.rascunho.take().filter(|nome| soltos.remove(nome));
        }
        for nome in soltos {
            let Ok(rascunho) = rascunhos.cabecalho(&nome) else { continue };
            // O arquivo pode já ter uma aba, que não pode ser repetida.
            let aba = abas.iter_mut().find(|aba| {
                let arquivos = aba.arquivo.as_ref().zip(rascunho.arquivo.as_ref());
                aba.rascunho.is_none() && arquivos.is_some_and(|(a, b)| mesmo_caminho(a, b))
            });
            match aba {
                Some(aba) => aba.rascunho = Some(nome),
                None => abas.push(AbaGuardada {
                    arquivo: rascunho.arquivo,
                    numero: rascunho.numero,
                    rascunho: Some(nome),
                    ..Default::default()
                }),
            }
        }
        let ativa = itens.get("ativa").and_then(Value::as_u64).unwrap_or(0) as usize;
        Self { ativa: ativa.min(abas.len().saturating_sub(1)), abas }
    }

    pub fn gravar(&self, pasta: &Path, recuperacao: &Path) -> Result<(), FalhaAoGravar> {
        let abas = self.abas.iter().map(|aba| {
            json!({
                "arquivo": em_json(aba.arquivo.as_deref()),
                "numero": aba.numero,
                "rascunho": aba.rascunho,
                "vista": aba.vista,
                "ocultas": *aba.ocultas,
                "visoes": aba.arranjo.escrever(),
                "schema": aba.associacao.escrever(),
                "schemaEmAba": aba.esquema_em_aba,
            })
        });
        let mut itens = Map::new();
        itens.insert("abas".into(), abas.collect());
        itens.insert("ativa".into(), json!(self.ativa));
        gravar_objeto(&pasta.join(ARQUIVO_DA_SESSAO), itens, recuperacao)
    }

    /// Esquece as abas. Os Rascunhos ficam.
    pub fn apagar(pasta: &Path) -> io::Result<()> {
        ignorar_ausente(fs::remove_file(pasta.join(ARQUIVO_DA_SESSAO)))
    }
}

fn ler_aba(aba: &Value) -> AbaGuardada {
    let vista = aba["vista"].as_array().and_then(|vista| {
        let numeros: Option<Vec<f64>> = vista.iter().map(Value::as_f64).collect();
        numeros?.try_into().ok()
    });
    AbaGuardada {
        arquivo: aba["arquivo"].as_str().map(Into::into),
        numero: ler_numero(&aba["numero"]),
        rascunho: aba["rascunho"].as_str().map(Into::into),
        vista,
        ocultas: ler_chaves(&aba["ocultas"]),
        arranjo: Arranjo::ler(&aba["visoes"]),
        associacao: Associacao::ler(&aba["schema"]),
        esquema_em_aba: aba["schemaEmAba"].as_u64().map(|numero| numero as usize),
    }
}

fn ler_numero(numero: &Value) -> usize {
    numero.as_u64().unwrap_or(1).max(1) as usize
}

/// Um caminho que não é Unicode válido não cabe em JSON: a aba volta sem arquivo.
fn em_json(caminho: Option<&Path>) -> Option<&str> {
    caminho.and_then(Path::to_str)
}

/// De onde veio o Documento de um Rascunho. Fica junto do Texto, para valer sem a sessão.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rascunho {
    pub arquivo: Option<PathBuf>,
    pub numero: usize,
    pub codificacao: Codificacao,
    /// O arquivo sobre o qual as alterações foram feitas.
    pub base: Option<Versao>,
}

/// A pasta dos Rascunhos.
#[derive(Clone, Debug)]
pub struct Rascunhos {
    pasta: PathBuf,
}

impl Rascunhos {
    pub fn em(pasta: &Path) -> Self {
        Self { pasta: pasta.join(PASTA_DOS_RASCUNHOS) }
    }

    /// Nome que nenhum outro Rascunho tem.
    pub fn nome_novo() -> String {
        static PROXIMO: AtomicU32 = AtomicU32::new(0);
        let agora = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        format!("{:x}-{:x}", agora.as_nanos(), PROXIMO.fetch_add(1, Ordering::Relaxed))
    }

    /// Grava o Texto, dado em partes, no lugar do Rascunho anterior, que só some no fim.
    pub fn gravar<'a>(
        &self,
        nome: &str,
        rascunho: &Rascunho,
        texto: impl Iterator<Item = &'a str>,
    ) -> io::Result<()> {
        let destino = self.caminho(nome)?;
        fs::create_dir_all(&self.pasta)?;
        let temporario = escrever_novo(&self.pasta, |arquivo| {
            let mut saida = BufWriter::with_capacity(256 * 1024, arquivo);
            writeln!(saida, "{}", escrever_cabecalho(rascunho))?;
            for parte in texto {
                saida.write_all(parte.as_bytes())?;
            }
            saida.flush()
        })?;
        fs::rename(&temporario, destino).inspect_err(|_| {
            let _ = fs::remove_file(&temporario);
        })
    }

    /// Lê o Rascunho inteiro, sem limite de tamanho: o Texto pode ter crescido depois de aberto.
    pub fn ler(&self, nome: &str) -> io::Result<(Rascunho, String)> {
        let mut bytes = fs::read(self.caminho(nome)?)?;
        let quebra = bytes.iter().position(|&byte| byte == b'\n').ok_or(invalido())?;
        let rascunho = ler_cabecalho(&bytes[..quebra])?;
        bytes.drain(..=quebra);
        Ok((rascunho, String::from_utf8(bytes).map_err(|_| invalido())?))
    }

    pub fn apagar(&self, nome: &str) -> io::Result<()> {
        ignorar_ausente(fs::remove_file(self.caminho(nome)?))
    }

    /// Apaga o que uma gravação interrompida deixou. Só com a certeza de que não há outra em curso.
    pub fn limpar_restos(&self) {
        for caminho in self.arquivos() {
            if caminho.extension().is_some_and(|extensao| extensao == "tmp") {
                let _ = fs::remove_file(caminho);
            }
        }
    }

    /// Apaga todos, inclusive os que nenhuma aba usa. Tenta cada um, e devolve a primeira falha.
    pub fn apagar_todos(&self) -> io::Result<()> {
        self.limpar_restos();
        let tentativas: Vec<_> = self.nomes().iter().map(|nome| self.apagar(nome)).collect();
        tentativas.into_iter().collect()
    }

    fn cabecalho(&self, nome: &str) -> io::Result<Rascunho> {
        let mut linha = Vec::new();
        let arquivo = fs::File::open(self.caminho(nome)?)?;
        io::BufRead::read_until(&mut io::BufReader::new(arquivo), b'\n', &mut linha)?;
        ler_cabecalho(&linha)
    }

    fn nomes(&self) -> BTreeSet<String> {
        let rascunhos = self
            .arquivos()
            .filter(|caminho| caminho.extension().is_some_and(|extensao| extensao == EXTENSAO));
        rascunhos.filter_map(|caminho| Some(caminho.file_stem()?.to_str()?.to_owned())).collect()
    }

    fn arquivos(&self) -> impl Iterator<Item = PathBuf> + use<> {
        fs::read_dir(&self.pasta).into_iter().flatten().flatten().map(|arquivo| arquivo.path())
    }

    /// O nome vem do arquivo da sessão: não pode levar para fora da pasta.
    fn caminho(&self, nome: &str) -> io::Result<PathBuf> {
        let valido = !nome.is_empty()
            && nome.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if !valido {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(self.pasta.join(nome).with_extension(EXTENSAO))
    }
}

fn invalido() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

const CODIFICACOES: [(Codificacao, &str); 4] = [
    (Codificacao::Utf8, "utf-8"),
    (Codificacao::Utf8ComBom, "utf-8-bom"),
    (Codificacao::Utf16Le, "utf-16le"),
    (Codificacao::Utf16Be, "utf-16be"),
];

/// Em uma linha só, que termina onde o Texto começa.
fn escrever_cabecalho(rascunho: &Rascunho) -> Value {
    let codificacao = CODIFICACOES.iter().find(|(tipo, _)| *tipo == rascunho.codificacao);
    json!({
        "arquivo": em_json(rascunho.arquivo.as_deref()),
        "numero": rascunho.numero,
        "codificacao": codificacao.map(|(_, nome)| nome),
        "base": rascunho.base.map(|base| [base.tamanho, base.modificado, base.resumo]),
    })
}

fn ler_cabecalho(linha: &[u8]) -> io::Result<Rascunho> {
    let itens: Value = serde_json::from_slice(linha).map_err(|_| invalido())?;
    let codificacao = CODIFICACOES
        .iter()
        .find(|(_, nome)| itens["codificacao"] == *nome)
        .map(|(tipo, _)| *tipo)
        .ok_or(invalido())?;
    let base = itens["base"].as_array().and_then(|base| {
        let [tamanho, modificado, resumo] = base.as_slice() else { return None };
        Some(Versao {
            tamanho: tamanho.as_u64()?,
            modificado: modificado.as_u64()?,
            resumo: resumo.as_u64()?,
        })
    });
    Ok(Rascunho {
        arquivo: itens["arquivo"].as_str().map(Into::into),
        numero: ler_numero(&itens["numero"]),
        codificacao,
        base,
    })
}
