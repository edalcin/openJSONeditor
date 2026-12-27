//! Schema que descreve um Documento, com os tipos vistos nele.

use super::{FalhaAoCriar, com_pilha, escrita::Escrita, valor};
use crate::{analise::Tipo, conteudo::Conteudo};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
};

/// Tudo o que foi visto em um lugar do Documento. Itens de um array têm o mesmo lugar.
#[derive(Default)]
struct Forma {
    objeto: Option<Objeto>,
    /// O que há nos itens, se algum foi visto.
    array: Option<Option<Box<Forma>>>,
    texto: bool,
    /// Se todos os números são inteiros.
    numero: Option<bool>,
    booleano: bool,
    nulo: bool,
}

#[derive(Default)]
struct Objeto {
    quantos: usize,
    chaves: Vec<Chave>,
    por_nome: HashMap<String, usize>,
}

struct Chave {
    escrita: String,
    forma: Forma,
    /// Em quantos objetos está, e o último deles.
    vezes: usize,
    ultimo: usize,
}

impl Forma {
    /// É recursiva.
    fn somar(
        &mut self,
        conteudo: &Conteudo,
        item: usize,
        cancelar: &AtomicBool,
    ) -> Result<(), FalhaAoCriar> {
        if cancelar.load(Ordering::Relaxed) {
            return Err(FalhaAoCriar::Cancelada);
        }
        let filhos = conteudo.estrutura().filhos(item);
        match conteudo.item(item).tipo {
            Tipo::Nulo => self.nulo = true,
            Tipo::Booleano => self.booleano = true,
            Tipo::Texto => self.texto = true,
            Tipo::Numero => {
                let inteiro = !conteudo.valor(item).contains(['.', 'e', 'E']);
                self.numero = Some(inteiro && self.numero.unwrap_or(true));
            }
            Tipo::Array => {
                let itens = self.array.get_or_insert_default();
                for filho in filhos {
                    itens.get_or_insert_default().somar(conteudo, filho, cancelar)?;
                }
            }
            Tipo::Objeto => {
                let objeto = self.objeto.get_or_insert_default();
                objeto.quantos += 1;
                for filho in filhos {
                    let chave = objeto.chave(conteudo, filho);
                    chave.forma.somar(conteudo, filho, cancelar)?;
                }
            }
        }
        Ok(())
    }

    fn tipos(&self) -> Vec<&'static str> {
        let numero =
            self.numero.map(|inteiro| if inteiro { r#""integer""# } else { r#""number""# });
        [
            self.objeto.is_some().then_some(r#""object""#),
            self.array.is_some().then_some(r#""array""#),
            self.texto.then_some(r#""string""#),
            numero,
            self.booleano.then_some(r#""boolean""#),
            self.nulo.then_some(r#""null""#),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Escreve as regras, dentro de um objeto já aberto.
    fn escrever(&self, escrita: &mut Escrita) -> Result<(), FalhaAoCriar> {
        escrita.chave(r#""type""#)?;
        match self.tipos()[..] {
            [tipo] => escrita.simples(tipo)?,
            ref tipos => escrita.lista(tipos.iter().copied())?,
        }
        if let Some(objeto) = self.objeto.as_ref().filter(|objeto| !objeto.chaves.is_empty()) {
            escrita.chave(r#""properties""#)?;
            escrita.abrir('{')?;
            for chave in &objeto.chaves {
                escrita.chave(&chave.escrita)?;
                chave.forma.escrever_inteira(escrita)?;
            }
            escrita.fechar()?;
            let sempre = objeto.chaves.iter().filter(|chave| chave.vezes == objeto.quantos);
            let sempre = sempre.map(|chave| chave.escrita.as_str());
            if sempre.clone().next().is_some() {
                escrita.chave(r#""required""#)?;
                escrita.lista(sempre)?;
            }
        }
        if let Some(Some(itens)) = &self.array {
            escrita.chave(r#""items""#)?;
            itens.escrever_inteira(escrita)?;
        }
        Ok(())
    }

    fn escrever_inteira(&self, escrita: &mut Escrita) -> Result<(), FalhaAoCriar> {
        escrita.abrir('{')?;
        self.escrever(escrita)?;
        escrita.fechar()
    }
}

impl Objeto {
    /// Conta a chave uma vez por objeto, mesmo repetida nele.
    fn chave(&mut self, conteudo: &Conteudo, item: usize) -> &mut Chave {
        let nome = valor::chave(conteudo, item);
        let indice = *self.por_nome.entry(nome).or_insert_with(|| {
            let escrita = conteudo.chave_escrita(item).expect("está em um objeto").to_owned();
            self.chaves.push(Chave { escrita, forma: Forma::default(), vezes: 0, ultimo: 0 });
            self.chaves.len() - 1
        });
        let chave = &mut self.chaves[indice];
        if chave.ultimo != self.quantos {
            chave.ultimo = self.quantos;
            chave.vezes += 1;
        }
        chave
    }
}

/// O texto de um schema 2020-12 que o Documento cumpre.
pub fn gerar(conteudo: &Conteudo, cancelar: &AtomicBool) -> Result<String, FalhaAoCriar> {
    if valor::profundidade(conteudo) > super::PROFUNDIDADE {
        return Err(FalhaAoCriar::Profundo);
    }
    com_pilha(|| {
        let mut forma = Forma::default();
        let raiz = conteudo.estrutura().raiz();
        if let Some(raiz) = raiz {
            forma.somar(conteudo, raiz, cancelar)?;
        }
        let mut escrita = Escrita::nova(cancelar);
        escrita.abrir('{')?;
        escrita.chave(r#""$schema""#)?;
        escrita.simples(r#""https://json-schema.org/draft/2020-12/schema""#)?;
        if raiz.is_some() {
            forma.escrever(&mut escrita)?;
        }
        escrita.fechar()?;
        escrita.terminar()
    })
    .unwrap_or(Err(FalhaAoCriar::Interna))
}
