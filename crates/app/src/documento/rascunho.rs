//! Quando o Rascunho do Documento é gravado e apagado.

use super::{Documento, TAMANHO_GRANDE};
use crate::perfil::rascunhos;
use gpui_kit::{component::input::Rope, *};
use openjsoneditor_core::{
    arquivo::Motivo,
    perfil::{Rascunho, Rascunhos},
};
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// Menor tempo entre dois Rascunhos de um Texto grande, ou depois de uma falha.
const INTERVALO_LONGO: Duration = Duration::from_secs(30);

pub(super) struct Guarda {
    nome: String,
    /// Versão do Texto no Rascunho em disco, se há um.
    gravada: Option<u64>,
    em_andamento: bool,
    ultima: Option<Instant>,
    falhou: bool,
    /// Versão do Texto cujo Rascunho o usuário apagou. Só fechar o aplicativo a grava de novo.
    esquecida: Option<u64>,
    pedidos: u64,
    /// Último pedido atendido. Travado durante um, para que um antigo não desfaça o mais novo.
    atendido: Arc<Mutex<u64>>,
}

impl Guarda {
    pub(super) fn nova(existente: Option<String>, versao: u64) -> Self {
        Self {
            gravada: existente.is_some().then_some(versao),
            nome: existente.unwrap_or_else(Rascunhos::nome_novo),
            em_andamento: false,
            ultima: None,
            falhou: false,
            esquecida: None,
            pedidos: 0,
            atendido: Arc::default(),
        }
    }
}

/// Gravar ou apagar um Rascunho. Pode ser atendido em qualquer thread.
pub struct PedidoDeRascunho {
    nome: String,
    numero: u64,
    atendido: Arc<Mutex<u64>>,
    /// Ausente para apagar.
    conteudo: Option<(Rascunho, Rope)>,
}

impl PedidoDeRascunho {
    pub fn atender(self) -> Result<(), Motivo> {
        let mut atendido = self.atendido.lock().unwrap_or_else(PoisonError::into_inner);
        if *atendido > self.numero {
            return Ok(());
        }
        match &self.conteudo {
            Some((rascunho, texto)) => rascunhos().gravar(&self.nome, rascunho, texto.chunks())?,
            None => rascunhos().apagar(&self.nome)?,
        }
        *atendido = self.numero;
        Ok(())
    }
}

impl Documento {
    pub fn nome_do_rascunho(&self) -> &str {
        &self.guarda.nome
    }

    pub fn guardando(&self) -> bool {
        self.guarda.em_andamento
    }

    /// Versão do Texto que deveria estar no Rascunho. Sem `restaurar`, nenhum novo é gravado.
    fn a_guardar(&self, restaurar: bool) -> Option<u64> {
        let versao = if restaurar { Some(self.versao) } else { self.guarda.gravada };
        versao.filter(|_| self.alterado())
    }

    fn pedir(&mut self, guardar: bool, cx: &App) -> PedidoDeRascunho {
        self.guarda.pedidos += 1;
        let conteudo = guardar.then(|| {
            let rascunho = Rascunho {
                arquivo: self.caminho().map(ToOwned::to_owned),
                numero: self.origem.numero,
                codificacao: self.origem.codificacao,
                base: self.disco.base(),
            };
            (rascunho, self.texto.read(cx).text().clone())
        });
        PedidoDeRascunho {
            nome: self.guarda.nome.clone(),
            numero: self.guarda.pedidos,
            atendido: self.guarda.atendido.clone(),
            conteudo,
        }
    }

    /// O que falta para o Rascunho em disco acompanhar o Texto, mesmo com outro em andamento.
    pub fn rascunho_pendente(&mut self, restaurar: bool, cx: &App) -> Option<PedidoDeRascunho> {
        let desejada = self.a_guardar(restaurar);
        (desejada != self.guarda.gravada).then(|| self.pedir(desejada.is_some(), cx))
    }

    /// Põe o Rascunho em dia, em segundo plano. Com `agora`, não espera o intervalo longo.
    pub fn guardar(
        &mut self,
        restaurar: bool,
        agora: bool,
        cx: &mut Context<Self>,
    ) -> Option<Task<Result<(), Motivo>>> {
        if self.guarda.em_andamento {
            return None;
        }
        if self.guarda.esquecida == Some(self.versao) && !agora {
            return None;
        }
        let desejada = self.a_guardar(restaurar);
        let espacado = self.guarda.falhou || self.texto.read(cx).text().len() > TAMANHO_GRANDE;
        let cedo = self.guarda.ultima.is_some_and(|ultima| ultima.elapsed() < INTERVALO_LONGO);
        if desejada.is_some() && espacado && cedo && !agora {
            return None;
        }
        let pedido = self.rascunho_pendente(restaurar, cx)?;
        let numero = pedido.numero;
        self.guarda.em_andamento = true;
        let atendimento = cx.background_spawn(async move { pedido.atender() });
        Some(cx.spawn(async move |documento, cx| {
            let resultado = atendimento.await;
            // Falha só se a aba já foi fechada.
            let _ = documento.update(cx, |documento, _| {
                let guarda = &mut documento.guarda;
                guarda.em_andamento = false;
                guarda.ultima = Some(Instant::now());
                guarda.falhou = resultado.is_err();
                // Um pedido mais novo pode tê-lo apagado.
                if resultado.is_ok() && guarda.pedidos == numero {
                    guarda.gravada = desejada;
                }
            });
            resultado
        }))
    }

    /// Apaga o Rascunho e não grava outro até a próxima edição, ou até o aplicativo fechar.
    pub fn esquecer_rascunho(&mut self, cx: &App) -> Option<PedidoDeRascunho> {
        let pedido = self.descartar_rascunho(cx);
        self.guarda.gravada = None;
        self.guarda.esquecida = Some(self.versao);
        pedido
    }

    /// Apaga o Rascunho, se há ou pode haver um. O Documento vai ser fechado.
    pub fn descartar_rascunho(&mut self, cx: &App) -> Option<PedidoDeRascunho> {
        let existe = self.guarda.gravada.is_some() || self.guarda.em_andamento;
        existe.then(|| self.pedir(false, cx))
    }
}
