//! Lê um schema e tudo o que ele referencia, antes de o validador o compilar.
//!
//! Assim cada problema tem um arquivo e um lugar nele, e nada fica por buscar depois.

use super::{
    AvisoDoEsquema, Fonte, MotivoDoProblema, Origem, Problema, Regra, TipoDeAvisoDoEsquema,
    endereco,
    valor::{Localizador, converter, profundidade},
};
use crate::{
    analise::{Falha, Trecho},
    conteudo::Conteudo,
};
use jsonschema::{Draft, Retrieve, Uri, uri::resolve_against};
use serde_json::{Map, Value};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// Níveis de objetos e arrays de um schema. O validador o percorre com recursão.
const PROFUNDIDADE_DO_ESQUEMA: usize = 128;

/// No lugar de uma referência remota: um schema que aceita tudo. Tirar o `$ref` não serviria,
/// porque até o draft 7 ele anula as regras vizinhas.
const REMOTA: &str = "openjsoneditor:remota";

/// Palavras cujo valor é um mapa de nomes para schemas.
pub(super) const MAPAS: [&str; 6] =
    ["$defs", "definitions", "dependencies", "dependentSchemas", "patternProperties", "properties"];
/// Palavras cujo valor é um dado, e não um schema.
pub(super) const DADOS: [&str; 4] = ["const", "default", "enum", "examples"];

pub(super) struct Arquivo {
    pub(super) origem: Origem,
    pub(super) conteudo: Conteudo,
    pub(super) versao: Draft,
    valor: Value,
}

/// Uma referência escrita em um dos arquivos.
pub(super) struct Referencia {
    pub(super) arquivo: usize,
    /// Do objeto que a contém, e a palavra dela.
    pub(super) ponteiro: String,
    pub(super) palavra: &'static str,
    escrita: String,
    /// Sem o fragmento.
    pub(super) alvo: String,
    pub(super) fragmento: Option<String>,
}

/// Um nome que uma referência pode usar no lugar do ponteiro.
pub(super) struct Ancora {
    pub(super) lugar: (usize, String),
    pub(super) dinamica: bool,
}

/// Se a versão é das que anulam o que está ao lado de um `$ref`.
pub(super) fn antigo(versao: Draft) -> bool {
    matches!(versao, Draft::Draft4 | Draft::Draft6 | Draft::Draft7)
}

pub(super) struct Carga<'a> {
    fonte: &'a Fonte<'a>,
    /// A do schema de onde a leitura começou.
    pub(super) uri: String,
    pub(super) arquivos: Vec<Arquivo>,
    /// Onde está o schema de cada URI: o arquivo e o ponteiro nele.
    pub(super) recursos: HashMap<String, (usize, String)>,
    /// Por URI e nome.
    pub(super) ancoras: HashMap<(String, String), Ancora>,
    pub(super) referencias: Vec<Referencia>,
    /// Pasta de cada `$id` remoto que é de um arquivo local.
    pastas: Vec<(String, PathBuf)>,
    pub(super) lidos: Vec<Origem>,
    pub(super) avisos: Vec<AvisoDoEsquema>,
}

/// O que o validador consulta: só o que já foi lido.
pub(super) struct Recursos(HashMap<String, Value>);

impl Retrieve for Recursos {
    fn retrieve(
        &self,
        uri: &Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        self.0.get(uri.as_str()).cloned().ok_or_else(|| "não carregado".into())
    }
}

impl<'a> Carga<'a> {
    pub(super) fn nova(fonte: &'a Fonte<'a>) -> Self {
        Self {
            fonte,
            uri: String::new(),
            arquivos: Vec::new(),
            recursos: HashMap::new(),
            ancoras: HashMap::new(),
            referencias: Vec::new(),
            pastas: Vec::new(),
            lidos: Vec::new(),
            avisos: Vec::new(),
        }
    }

    /// Lê o schema e o que ele referencia. Devolve a URI, o schema e o resto.
    pub(super) fn executar(
        &mut self,
        origem: &Origem,
    ) -> Result<(String, Value, Recursos), Problema> {
        self.ler_tudo(origem)?;
        self.conferir()?;
        let mut recursos: HashMap<String, Value> = HashMap::from([(REMOTA.into(), true.into())]);
        for (uri, (arquivo, ponteiro)) in &self.recursos {
            if let Some(valor) = self.arquivos[*arquivo].valor.pointer(ponteiro) {
                recursos.insert(uri.clone(), valor.clone());
            }
        }
        Ok((self.uri.clone(), self.arquivos[0].valor.clone(), Recursos(recursos)))
    }

    /// Lê o schema e tudo o que ele referencia, sem conferir as regras.
    pub(super) fn ler_tudo(&mut self, origem: &Origem) -> Result<(), Problema> {
        let uri = match origem {
            Origem::Arquivo(caminho) => endereco::do_caminho(caminho),
            Origem::Aba(numero) => format!("aba:///{numero}"),
        };
        let uri = resolver(&uri, "").map_or(uri, |(uri, _)| uri);
        self.uri = uri.clone();
        self.ler(origem.clone(), uri).map_err(|motivo| Problema {
            origem: origem.clone(),
            trecho: None,
            motivo: MotivoDoProblema::Acesso(motivo),
        })??;
        self.seguir_referencias()
    }

    /// Lê um arquivo e anota o que ele declara e referencia. A falha de fora é a do acesso.
    fn ler(
        &mut self,
        origem: Origem,
        uri: String,
    ) -> Result<Result<(), Problema>, crate::arquivo::FalhaAoAbrir> {
        if !self.lidos.contains(&origem) {
            self.lidos.push(origem.clone());
        }
        let texto = (self.fonte)(&origem)?;
        Ok(self.acrescentar(origem, uri, texto))
    }

    fn acrescentar(&mut self, origem: Origem, uri: String, texto: String) -> Result<(), Problema> {
        let problema = |trecho, motivo| Problema { origem: origem.clone(), trecho, motivo };
        let sem_cancelar = AtomicBool::new(false);
        let conteudo = Conteudo::analisar(texto, &sem_cancelar).map_err(|falha| match falha {
            Falha::Erro(erro) => problema(Some(erro.trecho), MotivoDoProblema::Erro(erro)),
            Falha::Cancelada => unreachable!("o sinal nunca é dado"),
        })?;
        let raiz =
            conteudo.estrutura().raiz().ok_or_else(|| problema(None, MotivoDoProblema::Vazio))?;
        if profundidade(&conteudo) > PROFUNDIDADE_DO_ESQUEMA {
            return Err(problema(None, MotivoDoProblema::Profundo));
        }
        let mut valor = converter(&conteudo, raiz, &sem_cancelar).expect("o sinal nunca é dado");
        let arquivo = self.arquivos.len();
        let declarada = valor.get("$schema").and_then(Value::as_str).map(ToOwned::to_owned);
        let mut versao = Draft::default();
        if let Some(declarada) = declarada {
            versao = Draft::from_schema_uri(&declarada);
            if versao == Draft::Unknown {
                versao = Draft::default();
                valor.as_object_mut().expect("tem `$schema`").remove("$schema");
                self.avisos.push(AvisoDoEsquema {
                    origem: origem.clone(),
                    trecho: trecho_de(&conteudo, "/$schema"),
                    tipo: TipoDeAvisoDoEsquema::VersaoDesconhecida(declarada),
                });
            }
        }
        self.recursos.insert(uri.clone(), (arquivo, String::new()));
        let mut leitura = Leitura {
            arquivo,
            versao,
            ids: Vec::new(),
            ancoras: Vec::new(),
            referencias: Vec::new(),
        };
        let resultado = leitura.percorrer(&mut valor, &mut String::new(), &uri, false);
        if let Err((ponteiro, escrita)) = resultado {
            let trecho = trecho_de(&conteudo, &ponteiro);
            return Err(problema(trecho, MotivoDoProblema::ReferenciaInvalida(escrita)));
        }
        for (id, ponteiro) in leitura.ids {
            if ponteiro.is_empty()
                && let Origem::Arquivo(caminho) = &origem
                && let (Some((pasta, _)), Some(local)) = (id.rsplit_once('/'), caminho.parent())
            {
                self.pastas.push((format!("{pasta}/"), local.to_owned()));
            }
            self.recursos.entry(id).or_insert((arquivo, ponteiro));
        }
        for (uri, nome, ponteiro, dinamica) in leitura.ancoras {
            let ancora = Ancora { lugar: (arquivo, ponteiro), dinamica };
            self.ancoras.entry((uri, nome)).or_insert(ancora);
        }
        self.referencias.extend(leitura.referencias);
        self.arquivos.push(Arquivo { origem, conteudo, versao, valor });
        Ok(())
    }

    /// O arquivo do schema, de onde a leitura começou.
    fn raiz(&self) -> Option<&Path> {
        match &self.arquivos.first()?.origem {
            Origem::Arquivo(caminho) => Some(caminho),
            Origem::Aba(_) => None,
        }
    }

    fn seguir_referencias(&mut self) -> Result<(), Problema> {
        let mut remotas = VecDeque::new();
        let mut proxima = 0;
        loop {
            while proxima < self.referencias.len() {
                let alvo = self.referencias[proxima].alvo.clone();
                if let Some(caminho) = endereco::para_o_caminho(&alvo) {
                    if self.recursos.contains_key(&alvo) {
                        // Já lido.
                    } else if !endereco::e_permitido(&caminho, self.raiz()) {
                        remotas.push_back(proxima);
                    } else {
                        self.ler(Origem::Arquivo(caminho), alvo).map_err(|falha| {
                            self.problema_em(proxima, |escrita| {
                                MotivoDoProblema::ReferenciaInacessivel(escrita, falha)
                            })
                        })??;
                    }
                } else if alvo.starts_with("aba:") && !self.recursos.contains_key(&alvo) {
                    return Err(self.problema_em(proxima, MotivoDoProblema::ReferenciaSemPasta));
                } else if !do_padrao(&alvo) {
                    remotas.push_back(proxima);
                }
                proxima += 1;
            }
            // Só depois de ler o que é local se sabe quais URIs ele declara.
            remotas.retain(|&remota| !self.recursos.contains_key(&self.referencias[remota].alvo));
            let achada = remotas.iter().find_map(|&remota| {
                let alvo = self.referencias[remota].alvo.clone();
                self.no_lugar_de(&alvo).map(|achado| (alvo, achado))
            });
            let Some((alvo, (origem, texto))) = achada else { break };
            self.lidos.push(origem.clone());
            self.acrescentar(origem, alvo, texto)?;
        }
        for remota in remotas {
            self.desligar(remota);
        }
        Ok(())
    }

    /// O arquivo local de uma URI remota, na mesma posição em relação ao `$id` de outro já lido.
    fn no_lugar_de(&self, uri: &str) -> Option<(Origem, String)> {
        self.pastas.iter().find_map(|(remota, local)| {
            let resto = uri.strip_prefix(remota).filter(|resto| !resto.is_empty())?;
            let resto = String::from_utf8(endereco::sem_escapes(resto)).ok()?;
            let relativo = Path::new(&resto);
            // Só para dentro da pasta do schema.
            let dentro = |parte| matches!(parte, std::path::Component::Normal(_));
            if !relativo.components().all(dentro) {
                return None;
            }
            let origem = Origem::Arquivo(local.join(relativo));
            let texto = (self.fonte)(&origem).ok()?;
            Some((origem, texto))
        })
    }

    fn desligar(&mut self, referencia: usize) {
        let Referencia { arquivo, ponteiro, palavra, alvo, .. } = &self.referencias[referencia];
        let Arquivo { origem, conteudo, valor, .. } = &mut self.arquivos[*arquivo];
        if let Some(schema) = valor.pointer_mut(ponteiro).and_then(Value::as_object_mut) {
            schema.insert((*palavra).into(), REMOTA.into());
        }
        self.avisos.push(AvisoDoEsquema {
            origem: origem.clone(),
            trecho: trecho_de(conteudo, &format!("{ponteiro}/{palavra}")),
            tipo: TipoDeAvisoDoEsquema::ReferenciaRemota(alvo.clone()),
        });
    }

    pub(super) fn problema_em(
        &self,
        referencia: usize,
        motivo: impl FnOnce(String) -> MotivoDoProblema,
    ) -> Problema {
        let referencia = &self.referencias[referencia];
        let arquivo = &self.arquivos[referencia.arquivo];
        let ponteiro = format!("{}/{}", referencia.ponteiro, referencia.palavra);
        Problema {
            origem: arquivo.origem.clone(),
            trecho: trecho_de(&arquivo.conteudo, &ponteiro),
            motivo: motivo(referencia.escrita.clone()),
        }
    }

    /// Confere cada arquivo com as regras da versão dele.
    fn conferir(&self) -> Result<(), Problema> {
        for arquivo in &self.arquivos {
            let Err(erro) = jsonschema::meta::validate(&arquivo.valor) else { continue };
            return Err(Problema {
                origem: arquivo.origem.clone(),
                trecho: trecho_de(&arquivo.conteudo, erro.instance_path().as_str()),
                motivo: MotivoDoProblema::Invalido(Regra::de(erro.kind())),
            });
        }
        Ok(())
    }

    /// O que impediu o validador de compilar o schema.
    pub(super) fn problema_ao_compilar(&self, erro: &jsonschema::ValidationError) -> Problema {
        use jsonschema::{ReferencingError as E, error::ValidationErrorKind as T};
        let principal = &self.arquivos[0];
        let fragmento = match erro.kind() {
            T::Referencing(E::PointerToNowhere { pointer }) => Some(pointer),
            T::Referencing(E::InvalidArrayIndex { pointer, .. }) => Some(pointer),
            T::Referencing(E::NoSuchAnchor { anchor }) => Some(anchor),
            _ => None,
        };
        if let Some(fragmento) = fragmento {
            let mesma = |referencia: &Referencia| referencia.fragmento.as_ref() == Some(fragmento);
            return match self.referencias.iter().position(mesma) {
                Some(referencia) => {
                    self.problema_em(referencia, MotivoDoProblema::ReferenciaSemAlvo)
                }
                None => Problema {
                    origem: principal.origem.clone(),
                    trecho: None,
                    motivo: MotivoDoProblema::ReferenciaSemAlvo(format!("#{fragmento}")),
                },
            };
        }
        Problema {
            origem: principal.origem.clone(),
            trecho: trecho_de(&principal.conteudo, erro.instance_path().as_str()),
            motivo: MotivoDoProblema::Invalido(Regra::de(erro.kind())),
        }
    }
}

/// As URIs dos próprios padrões, que o validador já conhece.
pub(super) fn do_padrao(uri: &str) -> bool {
    Draft::from_schema_uri(uri) != Draft::Unknown
        || uri.starts_with("https://json-schema.org/draft/2019-09/meta/")
        || uri.starts_with("https://json-schema.org/draft/2020-12/meta/")
}

fn trecho_de(conteudo: &Conteudo, ponteiro: &str) -> Option<Trecho> {
    let item = Localizador::novo(conteudo).item(ponteiro)?;
    Some(conteudo.item(item).valor)
}

/// A URI sem o fragmento, e ele sem escapes.
pub(super) fn resolver(base: &str, referencia: &str) -> Option<(String, Option<String>)> {
    let base = Uri::parse(base).ok()?;
    let completa = resolve_against(&base, referencia).ok()?;
    let completa = completa.as_str();
    Some(match completa.split_once('#') {
        Some((uri, fragmento)) => {
            let fragmento = String::from_utf8(endereco::sem_escapes(fragmento)).ok()?;
            (uri.to_owned(), Some(fragmento))
        }
        None => (completa.to_owned(), None),
    })
}

/// O que um arquivo declara e referencia.
struct Leitura {
    arquivo: usize,
    versao: Draft,
    ids: Vec<(String, String)>,
    /// URI, nome, ponteiro e se é dinâmica.
    ancoras: Vec<(String, String, String, bool)>,
    referencias: Vec<Referencia>,
}

impl Leitura {
    /// Falha com o ponteiro e o texto de uma referência que não é uma URI.
    fn percorrer(
        &mut self,
        valor: &mut Value,
        ponteiro: &mut String,
        base: &str,
        mapa: bool,
    ) -> Result<(), (String, String)> {
        let tamanho = ponteiro.len();
        match valor {
            Value::Object(itens) => {
                let mut base = base.to_owned();
                if !mapa {
                    self.anotar(itens, ponteiro, &mut base)?;
                }
                for (chave, valor) in itens {
                    if !mapa && DADOS.contains(&chave.as_str()) {
                        continue;
                    }
                    ponteiro.push('/');
                    ponteiro.push_str(&chave.replace('~', "~0").replace('/', "~1"));
                    let mapa = !mapa && MAPAS.contains(&chave.as_str());
                    self.percorrer(valor, ponteiro, &base, mapa)?;
                    ponteiro.truncate(tamanho);
                }
            }
            Value::Array(itens) => {
                for (indice, valor) in itens.iter_mut().enumerate() {
                    ponteiro.push_str(&format!("/{indice}"));
                    self.percorrer(valor, ponteiro, base, false)?;
                    ponteiro.truncate(tamanho);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn anotar(
        &mut self,
        itens: &mut Map<String, Value>,
        ponteiro: &str,
        base: &mut String,
    ) -> Result<(), (String, String)> {
        // Até o draft 7, um `$ref` anula o que está ao lado dele.
        let com_ref = antigo(self.versao) && itens.get("$ref").is_some_and(Value::is_string);
        let palavra = self.versao.id_keyword();
        if !com_ref && let Some(Value::String(id)) = itens.get_mut(palavra) {
            *id = endereco::tolerar(id);
            let invalida = || (format!("{ponteiro}/{palavra}"), id.clone());
            let (uri, fragmento) = resolver(base, id).ok_or_else(invalida)?;
            // Só com o fragmento, é o nome antigo de uma âncora.
            let nome = fragmento.filter(|fragmento| !fragmento.is_empty());
            if nome.is_none() || uri != *base {
                self.ids.push((uri.clone(), ponteiro.to_owned()));
                *base = uri;
            }
            if let Some(nome) = nome {
                self.ancoras.push((base.clone(), nome, ponteiro.to_owned(), false));
            }
        }
        for (palavra, dinamica) in [("$anchor", false), ("$dynamicAnchor", true)] {
            if let Some(Value::String(nome)) = itens.get(palavra) {
                self.ancoras.push((base.clone(), nome.clone(), ponteiro.to_owned(), dinamica));
            }
        }
        for palavra in ["$ref", "$dynamicRef", "$recursiveRef"] {
            let Some(Value::String(referencia)) = itens.get_mut(palavra) else { continue };
            let escrita = std::mem::take(referencia);
            *referencia = endereco::tolerar(&escrita);
            let Some((alvo, fragmento)) = resolver(base, referencia) else {
                return Err((format!("{ponteiro}/{palavra}"), escrita));
            };
            self.referencias.push(Referencia {
                arquivo: self.arquivo,
                ponteiro: ponteiro.to_owned(),
                palavra,
                escrita,
                alvo,
                fragmento,
            });
        }
        Ok(())
    }
}
