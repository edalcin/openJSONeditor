//! JSON Schema, sem rede: validar um Documento, gerar um schema e resolver os `$ref` de outro.
//!
//! Quem usa diz como ler cada arquivo, porque o Texto de uma aba aberta vale mais que o disco.

mod carga;
mod endereco;
mod escrita;
mod gerar;
mod regra;
mod resolver;
mod valor;

use crate::{
    analise::{Erro, Tipo, Trecho},
    arquivo::FalhaAoAbrir,
    conteudo::{Conteudo, Mudanca, acompanhar},
};
use carga::Carga;
pub use gerar::gerar;
use jsonschema::{ValidationError, Validator, error::ValidationErrorKind};
pub use regra::{Regra, TipoPedido};
pub use resolver::{Resolvido, resolver};
use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use valor::{Localizador, converter, profundidade};

/// Quantas Violações são guardadas. Mais que isso não ajuda a corrigir, e pesa na interface.
pub const VIOLACOES: usize = 1000;

/// Níveis de objetos e arrays de um Documento que pode ser validado.
pub const PROFUNDIDADE: usize = 512;

/// Bytes de um Documento gerado ou com os `$ref` resolvidos, que podem crescer sem fim.
pub const CRIADO_MAXIMO: usize = 50 * 1024 * 1024;

/// Pilha da validação, que é recursiva. O Windows só ocupa a parte usada.
const PILHA: usize = 256 * 1024 * 1024;

/// De onde vem o texto de um schema.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Origem {
    Arquivo(PathBuf),
    /// Aba sem arquivo, pelo número dela.
    Aba(usize),
}

/// Lê o texto de um schema.
pub type Fonte<'a> = dyn Fn(&Origem) -> Result<String, FalhaAoAbrir> + Sync + 'a;

/// Por que o schema não pode ser usado, e onde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problema {
    pub origem: Origem,
    pub trecho: Option<Trecho>,
    pub motivo: MotivoDoProblema,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MotivoDoProblema {
    Acesso(FalhaAoAbrir),
    Erro(Erro),
    Vazio,
    /// Tem níveis demais.
    Profundo,
    /// Não segue as regras de um schema.
    Invalido(Regra),
    /// Não é uma URI.
    ReferenciaInvalida(String),
    ReferenciaInacessivel(String, FalhaAoAbrir),
    /// Aponta para outro arquivo, mas o schema ainda não tem uma pasta.
    ReferenciaSemPasta(String),
    /// O arquivo existe, mas não tem o que ela aponta.
    ReferenciaSemAlvo(String),
    /// O validador falhou.
    Interno,
}

/// Algo que o schema pede e que não é conferido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvisoDoEsquema {
    pub origem: Origem,
    pub trecho: Option<Trecho>,
    pub tipo: TipoDeAvisoDoEsquema,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TipoDeAvisoDoEsquema {
    /// `$ref` remota, que aceita tudo.
    ReferenciaRemota(String),
    /// `$schema` que não é de uma das versões aceitas. Vale 2020-12.
    VersaoDesconhecida(String),
}

/// Schema pronto para validar.
pub struct Esquema {
    validador: Validator,
    avisos: Vec<AvisoDoEsquema>,
}

/// O schema, ou por que ele não serve, e tudo o que foi lido ou procurado para saber isso.
pub struct Carregado {
    pub esquema: Result<Esquema, Problema>,
    pub lidos: Vec<Origem>,
}

impl Esquema {
    pub fn carregar(origem: &Origem, fonte: &Fonte) -> Carregado {
        com_pilha(|| {
            let mut carga = Carga::nova(fonte);
            let esquema = carga.executar(origem).and_then(|(uri, valor, recursos)| {
                let opcoes = jsonschema::options().with_base_uri(uri).with_retriever(recursos);
                let validador =
                    opcoes.build(&valor).map_err(|erro| carga.problema_ao_compilar(&erro))?;
                Ok(Self { validador, avisos: std::mem::take(&mut carga.avisos) })
            });
            Carregado { esquema, lidos: carga.lidos }
        })
        .unwrap_or_else(|| {
            let motivo = MotivoDoProblema::Interno;
            let problema = Problema { origem: origem.clone(), trecho: None, motivo };
            Carregado { esquema: Err(problema), lidos: vec![origem.clone()] }
        })
    }

    pub fn avisos(&self) -> &[AvisoDoEsquema] {
        &self.avisos
    }

    pub fn validar(
        &self,
        conteudo: &Conteudo,
        cancelar: &AtomicBool,
    ) -> Result<Violacoes, FalhaAoValidar> {
        let Some(raiz) = conteudo.estrutura().raiz() else { return Ok(Violacoes::default()) };
        if profundidade(conteudo) > PROFUNDIDADE {
            return Err(FalhaAoValidar::Profundo);
        }
        com_pilha(|| {
            let valor = converter(conteudo, raiz, cancelar).ok_or(FalhaAoValidar::Cancelada)?;
            let mut violacoes = Violacoes::default();
            let mut localizador = Localizador::novo(conteudo);
            for erro in self.validador.iter_errors(&valor) {
                if cancelar.load(Ordering::Relaxed) {
                    return Err(FalhaAoValidar::Cancelada);
                }
                violacoes.acrescentar(&erro, &mut localizador, conteudo);
                if violacoes.lista.len() > VIOLACOES {
                    violacoes.lista.truncate(VIOLACOES);
                    violacoes.mais = true;
                    break;
                }
            }
            violacoes.lista.sort_by_key(|violacao| violacao.item);
            Ok(violacoes)
        })
        .unwrap_or(Err(FalhaAoValidar::Interna))
    }
}

/// Executa com uma pilha grande. `None` se o validador falhar, o que não pode fechar o aplicativo.
fn com_pilha<T: Send>(executar: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|escopo| {
        std::thread::Builder::new()
            .stack_size(PILHA)
            .spawn_scoped(escopo, executar)
            .ok()?
            .join()
            .ok()
    })
}

/// Por que um Documento novo não foi criado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FalhaAoCriar {
    Cancelada,
    /// Passaria de [`CRIADO_MAXIMO`].
    Grande,
    /// Passa de [`PROFUNDIDADE`].
    Profundo,
    /// Não há `$ref` para resolver.
    SemReferencia,
    /// O schema, ou um arquivo que ele referencia, não pôde ser usado.
    Problema(Problema),
    Interna,
}

impl From<Problema> for FalhaAoCriar {
    fn from(problema: Problema) -> Self {
        Self::Problema(problema)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FalhaAoValidar {
    Cancelada,
    /// Passa de [`PROFUNDIDADE`].
    Profundo,
    Interna,
}

/// Um valor que não cumpre uma regra do schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violacao {
    pub item: usize,
    /// O problema é a chave, e não o valor.
    pub na_chave: bool,
    pub regra: Regra,
}

impl Violacao {
    /// O que sublinhar no Texto: a chave, o valor simples ou só o que abre um objeto ou array, que
    /// pode ocupar o Documento inteiro.
    pub fn trecho(&self, conteudo: &Conteudo) -> Range<usize> {
        let item = conteudo.item(self.item);
        let valor = item.valor.intervalo();
        match item.chave {
            Some(chave) if self.na_chave => chave.intervalo(),
            _ if matches!(item.tipo, Tipo::Objeto | Tipo::Array) => valor.start..valor.start + 1,
            _ => valor,
        }
    }
}

/// O que não cumpre o schema em uma versão do Documento, na ordem dele.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Violacoes {
    lista: Vec<Violacao>,
    /// Há mais do que as guardadas.
    mais: bool,
}

impl Violacoes {
    pub fn lista(&self) -> &[Violacao] {
        &self.lista
    }

    pub fn mais(&self) -> bool {
        self.mais
    }

    /// As de um item e do que há dentro do intervalo de itens.
    pub fn em(&self, itens: Range<usize>) -> &[Violacao] {
        let ate = |fim: usize| self.lista.partition_point(|violacao| violacao.item < fim);
        self.lista.get(ate(itens.start)..ate(itens.end)).unwrap_or_default()
    }

    pub fn do_item(&self, item: usize) -> &[Violacao] {
        self.em(item..item + 1)
    }

    /// As mesmas em outra versão do Documento, enquanto ela não é validada.
    pub fn acompanhar(&self, antigo: &Conteudo, novo: &Conteudo, mudancas: &[Mudanca]) -> Self {
        let mut lista: Vec<Violacao> = self
            .lista
            .iter()
            .filter_map(|violacao| {
                let item = acompanhar(violacao.item, antigo, novo, mudancas)?;
                Some(Violacao { item, ..violacao.clone() })
            })
            .collect();
        lista.sort_by_key(|violacao| violacao.item);
        Self { lista, mais: self.mais }
    }

    fn acrescentar(
        &mut self,
        erro: &ValidationError,
        localizador: &mut Localizador,
        conteudo: &Conteudo,
    ) {
        let Some(item) = localizador.item(erro.instance_path().as_str()) else { return };
        let regra = Regra::de(erro.kind());
        let filhos: Vec<usize> = match erro.kind() {
            // A Violação é de cada chave, e não do objeto.
            ValidationErrorKind::AdditionalProperties { unexpected }
            | ValidationErrorKind::UnevaluatedProperties { unexpected } => {
                unexpected.iter().filter_map(|chave| localizador.filho(item, chave)).collect()
            }
            ValidationErrorKind::PropertyNames { .. } => match &regra {
                Regra::NomeDaChave { chave, .. } => {
                    localizador.filho(item, chave).into_iter().collect()
                }
                _ => Vec::new(),
            },
            ValidationErrorKind::AdditionalItems { limit } => {
                conteudo.estrutura().filhos(item).skip(*limit).take(1).collect()
            }
            _ => Vec::new(),
        };
        if filhos.is_empty() {
            self.lista.push(Violacao { item, na_chave: false, regra });
            return;
        }
        let na_chave = conteudo.item(item).tipo == Tipo::Objeto;
        let violacao = |item| Violacao { item, na_chave, regra: regra.clone() };
        self.lista.extend(filhos.into_iter().map(violacao));
    }
}

/// O schema que o próprio Documento pede, pela chave `$schema` do topo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EsquemaDeclarado {
    Arquivo(PathBuf),
    /// Não é carregado.
    Remoto(String),
}

impl EsquemaDeclarado {
    /// Um caminho relativo só vale em um Documento com arquivo. Um de rede é remoto, a não ser no
    /// compartilhamento em que o Documento está. A URL de uma versão do padrão diz que o Documento é
    /// um schema, e não que ele tem um.
    pub fn de(conteudo: &Conteudo, caminho: Option<&Path>) -> Option<Self> {
        let raiz = conteudo.estrutura().raiz()?;
        let declarado = Localizador::novo(conteudo).filho(raiz, "$schema")?;
        if conteudo.item(raiz).tipo != Tipo::Objeto || conteudo.item(declarado).tipo != Tipo::Texto
        {
            return None;
        }
        let escrito = conteudo.valor_editavel(declarado)?;
        if escrito.trim().is_empty() {
            return None;
        }
        let referencia = endereco::tolerar(escrito.trim());
        if carga::do_padrao(&referencia) {
            return None;
        }
        let declarar = |arquivo: PathBuf| match endereco::e_permitido(&arquivo, caminho) {
            true => Self::Arquivo(arquivo),
            false => Self::Remoto(escrito.clone()),
        };
        if let Some(arquivo) = endereco::para_o_caminho(&referencia) {
            return Some(declarar(arquivo));
        }
        if referencia.split_once(':').is_some_and(|(tipo, _)| !tipo.contains(['/', '#', '?'])) {
            return Some(Self::Remoto(escrito.clone()));
        }
        let (uri, _) = carga::resolver(&endereco::do_caminho(caminho?), &referencia)?;
        endereco::para_o_caminho(&uri).map(declarar)
    }
}
