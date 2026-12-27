//! Escrita de um Documento novo, com recuo de dois espaços, que para se ele cresce demais.

use super::{CRIADO_MAXIMO, FalhaAoCriar, PROFUNDIDADE};
use std::sync::atomic::{AtomicBool, Ordering};

/// Um array só de valores simples que cabe nisto fica em uma linha.
const LISTA_EM_UMA_LINHA: usize = 80;

pub(super) struct Escrita<'a> {
    texto: String,
    /// Fecho de cada objeto ou array aberto, e se ele já tem algo dentro.
    abertos: Vec<(char, bool)>,
    /// A próxima escrita é o valor de uma chave.
    depois_da_chave: bool,
    cancelar: &'a AtomicBool,
}

impl<'a> Escrita<'a> {
    pub(super) fn nova(cancelar: &'a AtomicBool) -> Self {
        Self { texto: String::new(), abertos: Vec::new(), depois_da_chave: false, cancelar }
    }

    fn acrescentar(&mut self, escrito: &str) -> Result<(), FalhaAoCriar> {
        if self.cancelar.load(Ordering::Relaxed) {
            return Err(FalhaAoCriar::Cancelada);
        }
        if self.texto.len() + escrito.len() > CRIADO_MAXIMO {
            return Err(FalhaAoCriar::Grande);
        }
        self.texto.push_str(escrito);
        Ok(())
    }

    fn quebrar(&mut self) -> Result<(), FalhaAoCriar> {
        let recuo = "  ".repeat(self.abertos.len());
        self.acrescentar(&format!("\n{recuo}"))
    }

    /// Separa do vizinho anterior.
    fn separar(&mut self) -> Result<(), FalhaAoCriar> {
        if std::mem::take(&mut self.depois_da_chave) {
            return Ok(());
        }
        let Some((_, com_algo)) = self.abertos.last_mut() else { return Ok(()) };
        if std::mem::replace(com_algo, true) {
            self.acrescentar(",")?;
        }
        self.quebrar()
    }

    pub(super) fn abrir(&mut self, abertura: char) -> Result<(), FalhaAoCriar> {
        self.separar()?;
        self.acrescentar(abertura.encode_utf8(&mut [0; 4]))?;
        self.abertos.push((if abertura == '{' { '}' } else { ']' }, false));
        if self.abertos.len() > PROFUNDIDADE {
            return Err(FalhaAoCriar::Profundo);
        }
        Ok(())
    }

    pub(super) fn fechar(&mut self) -> Result<(), FalhaAoCriar> {
        let (fecho, com_algo) = self.abertos.pop().expect("só fecha o que abriu");
        if com_algo {
            self.quebrar()?;
        }
        self.acrescentar(fecho.encode_utf8(&mut [0; 4]))
    }

    /// Uma chave já com aspas e escapes.
    pub(super) fn chave(&mut self, escrita: &str) -> Result<(), FalhaAoCriar> {
        self.separar()?;
        self.acrescentar(escrita)?;
        self.acrescentar(": ")?;
        self.depois_da_chave = true;
        Ok(())
    }

    /// Um valor simples, como ele aparece no Texto.
    pub(super) fn simples(&mut self, escrito: &str) -> Result<(), FalhaAoCriar> {
        self.separar()?;
        self.acrescentar(escrito)
    }

    pub(super) fn lista<'t>(
        &mut self,
        valores: impl Iterator<Item = &'t str> + Clone,
    ) -> Result<(), FalhaAoCriar> {
        let largura: usize = valores.clone().map(|valor| valor.len() + 2).sum();
        if largura <= LISTA_EM_UMA_LINHA {
            let valores: Vec<_> = valores.collect();
            return self.simples(&format!("[{}]", valores.join(", ")));
        }
        self.abrir('[')?;
        for valor in valores {
            self.simples(valor)?;
        }
        self.fechar()
    }

    pub(super) fn terminar(mut self) -> Result<String, FalhaAoCriar> {
        self.acrescentar("\n")?;
        Ok(self.texto)
    }
}
