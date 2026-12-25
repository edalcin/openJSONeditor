//! Última versão sem Erro de um Documento, e como reconhecer nela os itens de outra versão.

use crate::analise::{Aviso, Estrutura, Falha, Item, Tipo, analisar, caracteres, sem_escapes};
use std::{
    borrow::Cow,
    ops::Range,
    sync::{Arc, atomic::AtomicBool},
};

/// Texto sem Erro, com a sua estrutura.
#[derive(Debug, Default)]
pub struct Conteudo {
    texto: String,
    estrutura: Estrutura,
}

impl Conteudo {
    pub fn analisar(texto: String, cancelar: &AtomicBool) -> Result<Self, Falha> {
        let estrutura = analisar(&texto, cancelar)?;
        Ok(Self { texto, estrutura })
    }

    pub fn texto(&self) -> &str {
        &self.texto
    }

    pub fn estrutura(&self) -> &Estrutura {
        &self.estrutura
    }

    pub(crate) fn acrescentar_avisos(&mut self, avisos: Vec<Aviso>) {
        self.estrutura.acrescentar_avisos(avisos);
    }

    pub fn item(&self, indice: usize) -> &Item {
        self.estrutura.item(indice)
    }

    /// Valor como foi escrito.
    pub fn valor(&self, indice: usize) -> &str {
        &self.texto[self.item(indice).valor.intervalo()]
    }

    /// Chave sem aspas nem escapes. Vazia se o item não está em um objeto.
    pub fn chave(&self, indice: usize) -> impl Iterator<Item = char> {
        self.chave_escrita(indice).into_iter().flat_map(caracteres)
    }

    /// Chave com as aspas e os escapes.
    pub(crate) fn chave_escrita(&self, indice: usize) -> Option<&str> {
        Some(&self.texto[self.item(indice).chave?.intervalo()])
    }

    fn chave_para_comparar(&self, indice: usize) -> Option<Cow<'_, [u8]>> {
        self.chave_escrita(indice).map(sem_escapes)
    }

    /// Valor simples como o usuário o edita: um texto sai sem aspas nem escapes.
    ///
    /// Ausente se ele é composto, `null` ou um texto com metade de um par substituto, que se
    /// perderia ao ser escrito de novo.
    pub fn valor_editavel(&self, indice: usize) -> Option<String> {
        let escrito = self.valor(indice);
        match self.item(indice).tipo {
            Tipo::Texto => String::from_utf8(sem_escapes(escrito).into_owned()).ok(),
            Tipo::Numero | Tipo::Booleano => Some(escrito.to_owned()),
            Tipo::Nulo | Tipo::Objeto | Tipo::Array => None,
        }
    }

    /// Chave como o usuário a edita, sem aspas nem escapes.
    ///
    /// Ausente se o item não está em um objeto, ou se ela tem metade de um par substituto, que se
    /// perderia ao ser escrita de novo.
    pub fn chave_editavel(&self, indice: usize) -> Option<String> {
        String::from_utf8(self.chave_para_comparar(indice)?.into_owned()).ok()
    }

    /// Compara a chave do item com um texto sem escapes.
    pub(crate) fn chave_igual(&self, indice: usize, chave: &str) -> bool {
        self.chave_para_comparar(indice).is_some_and(|atual| *atual == *chave.as_bytes())
    }

    /// Caminho normalizado do RFC 9535, como `$['itens'][1]['nome']`.
    ///
    /// Ausente se uma das chaves tem metade de um par substituto, que ele não representa.
    pub fn jsonpath(&self, indice: usize) -> Option<String> {
        let caminho = self.caminho(indice);
        let representavel = |passo: &Passo| match passo {
            Passo::Chave { chave, .. } => std::str::from_utf8(chave).is_ok(),
            Passo::Indice(_) => true,
        };
        caminho.iter().all(representavel).then(|| escrever_caminho(&caminho, false))
    }

    /// Caminho para ler, como `$.itens[1].nome`. Só usa aspas nas chaves que precisam delas.
    pub fn caminho_legivel(&self, indice: usize) -> String {
        escrever_caminho(&self.caminho(indice), true)
    }

    fn caminho(&self, alvo: usize) -> Vec<Passo<'_>> {
        let mut caminho = Vec::new();
        let Some(mut atual) = self.estrutura.raiz() else { return caminho };
        while atual != alvo {
            let antes = self.estrutura.filhos(atual).take_while(|&filho| filho <= alvo);
            let Some((indice, filho)) = antes.enumerate().last() else { break };
            caminho.push(match self.chave_para_comparar(filho) {
                Some(chave) => {
                    let iguais =
                        self.estrutura.filhos(atual).take(indice).filter(|&irmao| {
                            self.chave_para_comparar(irmao).as_ref() == Some(&chave)
                        });
                    Passo::Chave { ocorrencia: iguais.count(), chave }
                }
                None => Passo::Indice(indice),
            });
            atual = filho;
        }
        caminho
    }

    fn no_caminho(&self, caminho: &[Passo]) -> Option<usize> {
        caminho.iter().try_fold(self.estrutura.raiz()?, |atual, passo| {
            let tipo = self.item(atual).tipo;
            let mut filhos = self.estrutura.filhos(atual);
            match passo {
                Passo::Chave { chave, ocorrencia } if tipo == Tipo::Objeto => filhos
                    .filter(|&filho| self.chave_para_comparar(filho).as_ref() == Some(chave))
                    .nth(*ocorrencia),
                Passo::Indice(indice) if tipo == Tipo::Array => filhos.nth(*indice),
                _ => None,
            }
        })
    }
}

/// Passo do caminho da raiz até um item.
enum Passo<'a> {
    Chave {
        chave: Cow<'a, [u8]>,
        /// Quantas chaves iguais vêm antes no mesmo objeto.
        ocorrencia: usize,
    },
    Indice(usize),
}

/// Escreve o caminho com aspas em todas as chaves ou, `com_pontos`, só nas que precisam delas.
fn escrever_caminho(caminho: &[Passo], com_pontos: bool) -> String {
    let mut escrito = "$".to_owned();
    for passo in caminho {
        let chave = match passo {
            Passo::Chave { chave, .. } => String::from_utf8_lossy(chave),
            Passo::Indice(indice) => {
                escrito += &format!("[{indice}]");
                continue;
            }
        };
        let de_nome = |letra: char| letra.is_alphanumeric() || letra == '_';
        if com_pontos
            && chave.starts_with(|c: char| de_nome(c) && !c.is_ascii_digit())
            && chave.chars().all(de_nome)
        {
            escrito.push('.');
            escrito.push_str(&chave);
            continue;
        }
        escrito.push_str("['");
        for caractere in chave.chars() {
            match caractere {
                '\'' => escrito.push_str("\\'"),
                '\\' => escrito.push_str("\\\\"),
                '\n' => escrito.push_str("\\n"),
                '\r' => escrito.push_str("\\r"),
                '\t' => escrito.push_str("\\t"),
                '\u{8}' => escrito.push_str("\\b"),
                '\u{c}' => escrito.push_str("\\f"),
                '\0'..' ' => escrito += &format!("\\u{:04x}", caractere as u32),
                _ => escrito.push(caractere),
            }
        }
        escrito.push_str("']");
    }
    escrito
}

/// Troca de um trecho do Texto, em bytes UTF-8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mudanca {
    inicio: usize,
    fim_antigo: usize,
    fim_novo: usize,
    /// Partes do trecho que continuam no novo. Ausente se não se sabe quais são.
    blocos: Option<Arc<[Bloco]>>,
}

/// Parte de um trecho trocado que continua no Texto, talvez em outro lugar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bloco {
    pub antes: usize,
    pub depois: usize,
    pub tamanho: usize,
}

/// Por que uma posição não tem correspondente depois de uma troca.
enum Perda {
    /// O que estava nela saiu do Texto.
    Removida,
    /// O trecho foi reescrito, e só o caminho pode reconhecer o que havia nele.
    Reescrita,
}

impl Mudanca {
    /// Troca feita no editor de Texto.
    pub fn nova(inicio: usize, fim_antigo: usize, fim_novo: usize) -> Self {
        Self { inicio, fim_antigo, fim_novo, blocos: None }
    }

    pub(crate) fn exata(
        inicio: usize,
        fim_antigo: usize,
        fim_novo: usize,
        blocos: Arc<[Bloco]>,
    ) -> Self {
        Self { inicio, fim_antigo, fim_novo, blocos: Some(blocos) }
    }

    /// Informa se as duas trocam o mesmo trecho por outro do mesmo tamanho.
    pub fn mesmo_trecho(&self, outra: &Self) -> bool {
        let trecho = |mudanca: &Self| (mudanca.inicio, mudanca.fim_antigo, mudanca.fim_novo);
        trecho(self) == trecho(outra)
    }

    /// Nova posição de um byte do Texto.
    fn mover(&self, posicao: usize) -> Result<usize, Perda> {
        if posicao < self.inicio {
            return Ok(posicao);
        }
        if posicao >= self.fim_antigo {
            return Ok(posicao - self.fim_antigo + self.fim_novo);
        }
        let blocos = self.blocos.as_ref().ok_or(Perda::Reescrita)?;
        let bloco = blocos
            .iter()
            .find(|bloco| (bloco.antes..bloco.antes + bloco.tamanho).contains(&posicao));
        bloco.map(|bloco| posicao - bloco.antes + bloco.depois).ok_or(Perda::Removida)
    }

    pub(crate) fn trecho_novo(&self) -> Range<usize> {
        self.inicio..self.fim_novo
    }

    pub(crate) fn invertida(&self) -> Self {
        let inverter = |bloco: &Bloco| Bloco { antes: bloco.depois, depois: bloco.antes, ..*bloco };
        Self {
            inicio: self.inicio,
            fim_antigo: self.fim_novo,
            fim_novo: self.fim_antigo,
            blocos: self.blocos.as_ref().map(|blocos| blocos.iter().map(inverter).collect()),
        }
    }
}

/// Item de `novo` que era o item `indice` de `antigo`.
///
/// `mudancas` levam do Texto antigo ao novo, em ordem. O item é reconhecido pela posição e, se uma
/// troca no editor reescreveu o seu começo, pelo caminho no Documento.
pub fn acompanhar(
    indice: usize,
    antigo: &Conteudo,
    novo: &Conteudo,
    mudancas: &[Mudanca],
) -> Option<usize> {
    seguir(indice, antigo, novo, mudancas.iter().cloned())
}

/// Item de `antigo` que veio a ser o item `indice` de `novo`. Inverso de [`acompanhar`].
pub fn origem(
    indice: usize,
    antigo: &Conteudo,
    novo: &Conteudo,
    mudancas: &[Mudanca],
) -> Option<usize> {
    seguir(indice, novo, antigo, mudancas.iter().rev().map(|mudanca| mudanca.invertida()))
}

/// Onde uma posição do Texto antigo ficou no novo. Ausente se ela foi reescrita.
pub fn avancar(posicao: usize, mudancas: &[Mudanca]) -> Option<usize> {
    mudancas.iter().try_fold(posicao, |posicao, mudanca| mudanca.mover(posicao)).ok()
}

/// Onde uma posição do Texto novo estava no antigo. Inverso de [`avancar`].
pub fn recuar(posicao: usize, mudancas: &[Mudanca]) -> Option<usize> {
    let mut inversas = mudancas.iter().rev().map(|mudanca| mudanca.invertida());
    inversas.try_fold(posicao, |posicao, mudanca| mudanca.mover(posicao)).ok()
}

fn seguir(
    indice: usize,
    de: &Conteudo,
    para: &Conteudo,
    mut mudancas: impl Iterator<Item = Mudanca>,
) -> Option<usize> {
    let inicio = de.item(indice).valor.intervalo().start;
    match mudancas.try_fold(inicio, |posicao, mudanca| mudanca.mover(posicao)) {
        Ok(posicao) => para.estrutura.item_em(posicao),
        Err(Perda::Reescrita) => para.no_caminho(&de.caminho(indice)),
        Err(Perda::Removida) => None,
    }
}
