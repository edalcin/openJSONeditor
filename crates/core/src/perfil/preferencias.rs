//! Preferências do usuário, em um arquivo JSON que ele também pode editar à mão.

use super::gravar_objeto;
use crate::{
    analise::{Aviso, Falha, Tipo, TipoDeAviso},
    arquivo::{self, Codificacao, FalhaAoAbrir, FalhaAoGravar, Motivo},
    conteudo::Conteudo,
    edicao::{self, Lugar, Troca},
    idioma::Idioma,
};
use serde_json::{Map, Value, json};
use std::{
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

const ARQUIVO: &str = "preferencias.json";

/// Valor de idioma e de tema que segue o do Windows.
const DO_WINDOWS: &str = "windows";

/// Tamanhos aceitos para a letra do Texto, em pixels.
pub const TAMANHOS_DA_LETRA: RangeInclusive<u8> = 10..=24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tema {
    Claro,
    Escuro,
}

const TEMAS: [(Tema, &str); 2] = [(Tema::Claro, "claro"), (Tema::Escuro, "escuro")];
const IDIOMAS: [Idioma; 2] = [Idioma::Portugues, Idioma::Ingles];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferencias {
    /// Ausente, segue o Windows.
    pub idioma: Option<Idioma>,
    /// Ausente, segue o Windows.
    pub tema: Option<Tema>,
    /// Onde "Abrir" e "Salvar como" começam na falta de outra. Ausente, vale Documentos.
    pub pasta_padrao: Option<PathBuf>,
    /// Trazer de volta as abas e as alterações não salvas. Desligada, nenhum Rascunho é gravado.
    pub restaurar_abas: bool,
    /// A vista do Diagrama acompanha o cursor do Texto.
    pub seguir_cursor: bool,
    /// O cabeçalho de cada Nó tem a cor do nome da sua chave.
    pub cores_por_chave: bool,
    /// Em pixels, dentro de [`TAMANHOS_DA_LETRA`].
    pub tamanho_da_letra: u8,
}

impl Default for Preferencias {
    fn default() -> Self {
        Self {
            idioma: None,
            tema: None,
            pasta_padrao: None,
            restaurar_abas: true,
            seguir_cursor: true,
            cores_por_chave: true,
            tamanho_da_letra: 13,
        }
    }
}

/// O que foi encontrado no arquivo de preferências.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leitura {
    Ausente,
    /// O arquivo, ou algum item dele, não pôde ser usado.
    Invalida,
    Valida,
}

/// Como uma preferência aparece no arquivo.
struct Campo {
    chave: &'static str,
    /// Ausente, sem mudar nada, se o valor é inválido.
    ler: fn(&mut Preferencias, &Value) -> Option<()>,
    escrever: fn(&Preferencias) -> Value,
}

/// Na ordem em que são escritas em um arquivo novo.
const CAMPOS: [Campo; 7] = [
    Campo {
        chave: "idioma",
        ler: |preferencias, valor| {
            preferencias.idioma =
                ou_do_windows(valor, |tag| IDIOMAS.into_iter().find(|idioma| idioma.tag() == tag))?;
            Some(())
        },
        escrever: |preferencias| json!(preferencias.idioma.map_or(DO_WINDOWS, Idioma::tag)),
    },
    Campo {
        chave: "tema",
        ler: |preferencias, valor| {
            preferencias.tema = ou_do_windows(valor, |nome| {
                TEMAS.iter().find(|(_, outro)| *outro == nome).map(|(tema, _)| *tema)
            })?;
            Some(())
        },
        escrever: |preferencias| {
            let tema = TEMAS.iter().find(|(tema, _)| Some(*tema) == preferencias.tema);
            json!(tema.map_or(DO_WINDOWS, |(_, nome)| *nome))
        },
    },
    Campo {
        chave: "pastaPadrao",
        ler: |preferencias, valor| {
            preferencias.pasta_padrao = match valor {
                Value::Null => None,
                Value::String(pasta) => Some(pasta.into()),
                _ => return None,
            };
            Some(())
        },
        // Um caminho que não é Unicode válido não cabe em JSON.
        escrever: |preferencias| json!(preferencias.pasta_padrao.as_deref().and_then(Path::to_str)),
    },
    Campo {
        chave: "restaurarAbas",
        ler: |preferencias, valor| {
            preferencias.restaurar_abas = valor.as_bool()?;
            Some(())
        },
        escrever: |preferencias| json!(preferencias.restaurar_abas),
    },
    Campo {
        chave: "vistaSegueCursor",
        ler: |preferencias, valor| {
            preferencias.seguir_cursor = valor.as_bool()?;
            Some(())
        },
        escrever: |preferencias| json!(preferencias.seguir_cursor),
    },
    Campo {
        chave: "coresPorChave",
        ler: |preferencias, valor| {
            preferencias.cores_por_chave = valor.as_bool()?;
            Some(())
        },
        escrever: |preferencias| json!(preferencias.cores_por_chave),
    },
    Campo {
        chave: "tamanhoDaLetra",
        ler: |preferencias, valor| {
            let tamanho = u8::try_from(valor.as_u64()?).ok()?;
            preferencias.tamanho_da_letra =
                Some(tamanho).filter(|tamanho| TAMANHOS_DA_LETRA.contains(tamanho))?;
            Some(())
        },
        escrever: |preferencias| json!(preferencias.tamanho_da_letra),
    },
];

/// `Some(None)` se o valor segue o Windows, e ausente se ele é inválido.
fn ou_do_windows<T>(valor: &Value, achar: impl FnOnce(&str) -> Option<T>) -> Option<Option<T>> {
    match valor.as_str()? {
        DO_WINDOWS => Some(None),
        nome => achar(nome).map(Some),
    }
}

impl Campo {
    /// Item do arquivo com esta chave. Se ela se repete, vale o último.
    fn achar(&self, conteudo: &Conteudo, raiz: usize) -> Option<usize> {
        let itens = conteudo.estrutura().filhos(raiz);
        itens.filter(|&item| conteudo.chave_igual(item, self.chave)).last()
    }
}

/// Um valor com comentários ou vírgulas finais não serve a nenhuma preferência.
fn valor_de(conteudo: &Conteudo, item: usize) -> Option<Value> {
    serde_json::from_str(conteudo.valor(item)).ok()
}

fn analisar(texto: String) -> Option<Conteudo> {
    Conteudo::analisar(texto, &AtomicBool::new(false)).ok()
}

/// O objeto do topo.
fn objeto(conteudo: &Conteudo) -> Option<usize> {
    let raiz = conteudo.estrutura().raiz()?;
    (conteudo.item(raiz).tipo == Tipo::Objeto).then_some(raiz)
}

impl Preferencias {
    pub fn caminho(pasta: &Path) -> PathBuf {
        pasta.join(ARQUIVO)
    }

    /// Lê o arquivo. O que é inválido nele mantém o valor `em_uso`, e o que falta usa o padrão.
    pub fn ler(pasta: &Path, em_uso: &Self) -> (Self, Leitura) {
        let texto = match arquivo::ler(&Self::caminho(pasta)) {
            Ok(lido) => lido.texto,
            Err(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado)) => {
                return (em_uso.clone(), Leitura::Ausente);
            }
            Err(_) => return (em_uso.clone(), Leitura::Invalida),
        };
        let conteudo = analisar(texto);
        let Some((conteudo, raiz)) = conteudo.and_then(|c| objeto(&c).map(|raiz| (c, raiz))) else {
            return (em_uso.clone(), Leitura::Invalida);
        };
        let mut lidas = Self::default();
        let mut leitura = Leitura::Valida;
        for campo in &CAMPOS {
            let Some(item) = campo.achar(&conteudo, raiz) else { continue };
            let valor = valor_de(&conteudo, item);
            if valor.and_then(|valor| (campo.ler)(&mut lidas, &valor)).is_none() {
                (campo.ler)(&mut lidas, &(campo.escrever)(em_uso));
                leitura = Leitura::Invalida;
            }
        }
        (lidas, leitura)
    }

    /// Analisa o Texto do arquivo de preferências, com Avisos também nos itens que não valem.
    pub fn analisar(texto: String, cancelar: &AtomicBool) -> Result<Conteudo, Falha> {
        let mut conteudo = Conteudo::analisar(texto, cancelar)?;
        let avisos = match objeto(&conteudo) {
            Some(raiz) => Self::avisos(&conteudo, raiz),
            None => Vec::new(),
        };
        conteudo.acrescentar_avisos(avisos);
        Ok(conteudo)
    }

    fn avisos(conteudo: &Conteudo, raiz: usize) -> Vec<Aviso> {
        let mut rascunho = Self::default();
        let avisos = conteudo.estrutura().filhos(raiz).filter_map(|item| {
            let campo = CAMPOS.iter().find(|campo| conteudo.chave_igual(item, campo.chave));
            let Some(campo) = campo else {
                let trecho = conteudo.item(item).chave?;
                return Some(Aviso { tipo: TipoDeAviso::PreferenciaDesconhecida, trecho });
            };
            let valor = valor_de(conteudo, item);
            let valido = valor.and_then(|valor| (campo.ler)(&mut rascunho, &valor)).is_some();
            let trecho = conteudo.item(item).valor;
            (!valido).then_some(Aviso { tipo: TipoDeAviso::PreferenciaInvalida, trecho })
        });
        avisos.collect()
    }

    /// Deixa o arquivo com estas preferências, trocando só os valores que são outros.
    ///
    /// Um arquivo que não é um objeto JSON é substituído.
    pub fn gravar(&self, pasta: &Path, recuperacao: &Path) -> Result<(), FalhaAoGravar> {
        let caminho = Self::caminho(pasta);
        let atual = match arquivo::ler(&caminho) {
            Ok(lido) => Some((lido.texto, lido.codificacao)),
            Err(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado)) => None,
            // Pode ser passageiro: o que está no arquivo não pode ser perdido por isso.
            Err(FalhaAoAbrir::Acesso(motivo)) => {
                return Err(FalhaAoGravar { motivo, recuperado: None });
            }
            Err(FalhaAoAbrir::GrandeDemais | FalhaAoAbrir::OutraCodificacao) => None,
        };
        let editado = atual.and_then(|(texto, codificacao)| {
            Some((texto.clone(), self.escrever_em(texto)?, codificacao))
        });
        match editado {
            Some((antes, depois, _)) if antes == depois => Ok(()),
            Some((_, depois, codificacao)) => {
                self.gravar_texto(&caminho, depois, codificacao, recuperacao)
            }
            None => {
                let itens: Map<String, Value> = CAMPOS
                    .iter()
                    .map(|campo| (campo.chave.to_owned(), (campo.escrever)(self)))
                    .collect();
                gravar_objeto(&caminho, itens, recuperacao)
            }
        }
    }

    fn gravar_texto(
        &self,
        caminho: &Path,
        texto: String,
        codificacao: Codificacao,
        recuperacao: &Path,
    ) -> Result<(), FalhaAoGravar> {
        arquivo::gravar(caminho, &arquivo::codificar(texto, codificacao), recuperacao)
    }

    /// Texto do arquivo com estas preferências. Ausente se ele não é um objeto JSON.
    fn escrever_em(&self, mut texto: String) -> Option<String> {
        for campo in &CAMPOS {
            let conteudo = analisar(texto)?;
            let raiz = objeto(&conteudo)?;
            let valor = (campo.escrever)(self);
            let troca = match campo.achar(&conteudo, raiz) {
                Some(item) if valor_de(&conteudo, item).as_ref() == Some(&valor) => None,
                Some(item) => {
                    let trecho = conteudo.item(item).valor.intervalo();
                    Some(Troca::nova(trecho, valor.to_string()))
                }
                None => {
                    let fim = Lugar::NoFim(raiz);
                    let novo = valor.to_string();
                    Some(edicao::inserir(&conteudo, fim, Some(campo.chave), &novo).ok()?.troca)
                }
            };
            texto = conteudo.texto().to_owned();
            if let Some(troca) = troca {
                texto.replace_range(troca.trecho, &troca.novo);
            }
        }
        Some(texto)
    }
}
