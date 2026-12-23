//! Documentos sorteados para os testes de propriedade.

use openjsoneditor_core::analise::{Estrutura, Tipo};
use proptest::prelude::*;

/// Documento gerado, com cada parte como deve aparecer no Texto.
#[derive(Clone, Debug, PartialEq)]
pub enum Valor {
    Simples(Tipo, String),
    Array(Vec<Valor>),
    Objeto(Vec<(String, Valor)>),
}

fn texto_json() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(r#""""#.to_owned()),
        Just(r#""\ud800 \"/*\\""#.to_owned()),
        "[a-c]{1,2}".prop_map(|texto| format!("\"{texto}\"")),
        any::<String>().prop_map(|texto| serde_json::to_string(&texto).unwrap()),
    ]
}

pub fn valor() -> impl Strategy<Value = Valor> {
    let simples = prop_oneof![
        texto_json().prop_map(|texto| Valor::Simples(Tipo::Texto, texto)),
        "-?(0|[1-9][0-9]{0,20})(\\.[0-9]{1,5})?([eE][+-]?[0-9]{1,3})?"
            .prop_map(|numero| Valor::Simples(Tipo::Numero, numero)),
        any::<bool>().prop_map(|valor| Valor::Simples(Tipo::Booleano, valor.to_string())),
        Just(Valor::Simples(Tipo::Nulo, "null".to_owned())),
    ];
    simples.prop_recursive(5, 60, 6, |interno| {
        prop_oneof![
            prop::collection::vec(interno.clone(), 0..6).prop_map(Valor::Array),
            prop::collection::vec((texto_json(), interno), 0..6).prop_map(Valor::Objeto),
        ]
    })
}

/// O que separa duas partes do Texto: espaços e, às vezes, um comentário.
pub fn separador() -> impl Strategy<Value = (String, Option<String>)> {
    let comentario = prop_oneof![
        8 => Just(None),
        1 => "//[a-z\"{},é ]{0,8}".prop_map(Some),
        1 => "/\\*[a-z\"{},é\n]{0,8}\\*/".prop_map(Some),
    ];
    ("[ \t\r\n]{0,3}", comentario)
}

/// Escreve o Documento gerado, com os separadores e as vírgulas finais sorteados.
struct Escritor<'a> {
    texto: String,
    comentarios: Vec<String>,
    separadores: std::iter::Cycle<std::slice::Iter<'a, (String, Option<String>)>>,
    virgulas_finais: std::iter::Cycle<std::slice::Iter<'a, bool>>,
}

impl Escritor<'_> {
    fn separar(&mut self) {
        let (espacos, comentario) = self.separadores.next().unwrap();
        self.texto += espacos;
        if let Some(comentario) = comentario {
            self.texto += comentario;
            self.comentarios.push(comentario.clone());
            if comentario.starts_with("//") {
                self.texto += "\n";
            }
        }
    }

    fn parte(&mut self, parte: &str) {
        self.texto += parte;
        self.separar();
    }

    fn valor(&mut self, valor: &Valor) {
        match valor {
            Valor::Simples(_, literal) => self.parte(literal),
            Valor::Array(itens) => {
                self.parte("[");
                for (i, item) in itens.iter().enumerate() {
                    self.valor(item);
                    self.virgula(i + 1 == itens.len());
                }
                self.parte("]");
            }
            Valor::Objeto(campos) => {
                self.parte("{");
                for (i, (chave, valor)) in campos.iter().enumerate() {
                    self.parte(chave);
                    self.parte(":");
                    self.valor(valor);
                    self.virgula(i + 1 == campos.len());
                }
                self.parte("}");
            }
        }
    }

    fn virgula(&mut self, ultimo: bool) {
        if !ultimo || *self.virgulas_finais.next().unwrap() {
            self.parte(",");
        }
    }
}

/// Refaz o Documento só a partir das posições.
pub fn reconstruir(texto: &str, estrutura: &Estrutura, indice: usize) -> Valor {
    let item = estrutura.item(indice);
    let escrito = &texto[item.valor.intervalo()];
    let filhos = estrutura.filhos(indice);
    match item.tipo {
        Tipo::Array => {
            assert!(escrito.starts_with('[') && escrito.ends_with(']'), "{escrito}");
            Valor::Array(filhos.map(|filho| reconstruir(texto, estrutura, filho)).collect())
        }
        Tipo::Objeto => {
            assert!(escrito.starts_with('{') && escrito.ends_with('}'), "{escrito}");
            let campo = |filho| {
                let chave = estrutura.item(filho).chave.unwrap();
                (texto[chave.intervalo()].to_owned(), reconstruir(texto, estrutura, filho))
            };
            Valor::Objeto(filhos.map(campo).collect())
        }
        tipo => Valor::Simples(tipo, escrito.to_owned()),
    }
}

/// Texto do Documento e os seus comentários, na ordem.
pub fn escrever(
    valor: &Valor,
    separadores: &[(String, Option<String>)],
    virgulas_finais: &[bool],
) -> (String, Vec<String>) {
    let mut escritor = Escritor {
        texto: String::new(),
        comentarios: Vec::new(),
        separadores: separadores.iter().cycle(),
        virgulas_finais: virgulas_finais.iter().cycle(),
    };
    escritor.separar();
    escritor.valor(valor);
    (escritor.texto, escritor.comentarios)
}
