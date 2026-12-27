//! O que cada Violação desrespeita, para a interface descrever no idioma dela.

use jsonschema::{
    JsonType,
    error::{TypeKind, ValidationErrorKind},
};
use serde_json::Value;

/// Corte de um valor do schema em uma mensagem, em caracteres.
const VALOR_MOSTRADO: usize = 80;
/// Quantas opções de um `enum` a mensagem mostra.
const OPCOES_MOSTRADAS: usize = 10;

/// Tipo que um schema pode pedir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoPedido {
    Objeto,
    Array,
    Texto,
    Numero,
    Inteiro,
    Booleano,
    Nulo,
}

impl From<JsonType> for TipoPedido {
    fn from(tipo: JsonType) -> Self {
        match tipo {
            JsonType::Object => Self::Objeto,
            JsonType::Array => Self::Array,
            JsonType::String => Self::Texto,
            JsonType::Number => Self::Numero,
            JsonType::Integer => Self::Inteiro,
            JsonType::Boolean => Self::Booleano,
            JsonType::Null => Self::Nulo,
        }
    }
}

/// Regra do schema que um valor não cumpre. Os valores do schema vêm como JSON, já cortados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Regra {
    Tipo(Vec<TipoPedido>),
    /// Falta a chave.
    Obrigatorio(String),
    /// A chave não está entre as aceitas.
    ChaveNaoAceita,
    /// O nome da chave não cumpre a regra.
    NomeDaChave {
        chave: String,
        regra: Box<Regra>,
    },
    /// O valor não está entre os aceitos.
    ItemNaoAceito,
    /// Itens além dos descritos no schema.
    ItensDemais(u64),
    Opcoes {
        opcoes: Vec<String>,
        mais: bool,
    },
    Constante(String),
    Minimo(String),
    Maximo(String),
    MaiorQue(String),
    MenorQue(String),
    MultiploDe(String),
    MinimoDeCaracteres(u64),
    MaximoDeCaracteres(u64),
    MinimoDeItens(u64),
    MaximoDeItens(u64),
    MinimoDeChaves(u64),
    MaximoDeChaves(u64),
    MinimoDeCorrespondentes(u64),
    MaximoDeCorrespondentes(u64),
    ItensRepetidos,
    Formato(String),
    Padrao(String),
    /// A expressão do schema é complexa demais para este texto.
    PadraoComplexo,
    Conteudo(String),
    NenhumaAlternativa,
    MaisDeUmaAlternativa,
    /// Corresponde ao que o schema exclui.
    Excluido,
    Proibido,
    Outra(String),
}

fn cortar(texto: String, maximo: usize) -> String {
    match texto.char_indices().nth(maximo) {
        Some((fim, _)) => format!("{}…", &texto[..fim]),
        None => texto,
    }
}

fn mostrar(valor: &Value) -> String {
    cortar(valor.to_string(), VALOR_MOSTRADO)
}

impl Regra {
    /// Os casos em que uma regra marca mais de um item são desfeitos antes.
    pub(super) fn de(tipo: &ValidationErrorKind) -> Self {
        use ValidationErrorKind as T;
        match tipo {
            T::Type { kind: TypeKind::Single(tipo) } => Self::Tipo(vec![(*tipo).into()]),
            T::Type { kind: TypeKind::Multiple(tipos) } => {
                Self::Tipo(tipos.iter().map(Into::into).collect())
            }
            T::Required { property } => Self::Obrigatorio(match property {
                Value::String(chave) => chave.clone(),
                outro => outro.to_string(),
            }),
            T::AdditionalProperties { .. } | T::UnevaluatedProperties { .. } => {
                Self::ChaveNaoAceita
            }
            T::PropertyNames { error } => Self::NomeDaChave {
                chave: match &**error.instance() {
                    Value::String(chave) => chave.clone(),
                    outro => outro.to_string(),
                },
                regra: Box::new(Self::de(error.kind())),
            },
            T::AdditionalItems { limit } => Self::ItensDemais(*limit as u64),
            T::UnevaluatedItems { .. } => Self::ItemNaoAceito,
            T::Enum { options } => {
                let opcoes = options.as_array().map_or(&[][..], Vec::as_slice);
                Self::Opcoes {
                    opcoes: opcoes.iter().take(OPCOES_MOSTRADAS).map(mostrar).collect(),
                    mais: opcoes.len() > OPCOES_MOSTRADAS,
                }
            }
            T::Constant { expected_value } => Self::Constante(mostrar(expected_value)),
            T::Minimum { limit } => Self::Minimo(mostrar(limit)),
            T::Maximum { limit } => Self::Maximo(mostrar(limit)),
            T::ExclusiveMinimum { limit } => Self::MaiorQue(mostrar(limit)),
            T::ExclusiveMaximum { limit } => Self::MenorQue(mostrar(limit)),
            T::MultipleOf { multiple_of } => Self::MultiploDe(multiple_of.to_string()),
            T::MinLength { limit } => Self::MinimoDeCaracteres(*limit),
            T::MaxLength { limit } => Self::MaximoDeCaracteres(*limit),
            T::MinItems { limit } => Self::MinimoDeItens(*limit),
            T::MaxItems { limit } => Self::MaximoDeItens(*limit),
            T::MinProperties { limit } => Self::MinimoDeChaves(*limit),
            T::MaxProperties { limit } => Self::MaximoDeChaves(*limit),
            T::Contains => Self::MinimoDeCorrespondentes(1),
            T::MinContains { limit } => Self::MinimoDeCorrespondentes(*limit),
            T::MaxContains { limit } => Self::MaximoDeCorrespondentes(*limit),
            T::UniqueItems => Self::ItensRepetidos,
            T::Format { format } => Self::Formato(format.clone()),
            T::Pattern { pattern } => Self::Padrao(cortar(pattern.clone(), VALOR_MOSTRADO)),
            T::BacktrackLimitExceeded { .. } => Self::PadraoComplexo,
            T::ContentEncoding { content_encoding } => Self::Conteudo(content_encoding.clone()),
            T::ContentMediaType { content_media_type } => {
                Self::Conteudo(content_media_type.clone())
            }
            T::FromUtf8 { .. } => Self::Conteudo("UTF-8".into()),
            T::AnyOf { .. } | T::OneOfNotValid { .. } => Self::NenhumaAlternativa,
            T::OneOfMultipleValid { .. } => Self::MaisDeUmaAlternativa,
            T::Not { .. } => Self::Excluido,
            T::FalseSchema => Self::Proibido,
            T::Custom { message, .. } => Self::Outra(message.clone()),
            T::Referencing(erro) => Self::Outra(erro.to_string()),
        }
    }
}
