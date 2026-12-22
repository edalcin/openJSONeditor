//! Documento aberto: o Texto e a análise que o acompanha em segundo plano.

use gpui_kit::{
    component::input::{EditorState, InputEvent, RopeExt as _},
    *,
};
use openjsoneditor_core::analise::{self, Erro, Estrutura, Falha, Trecho};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Tempo sem digitar até um Erro aparecer, para não piscar a cada tecla.
const ESPERA_DO_ERRO: Duration = Duration::from_millis(500);

pub struct Documento {
    texto: Entity<EditorState>,
    /// Sobe a cada mudança do Texto.
    revisao: u64,
    ultima_mudanca: Instant,
    /// Sinal de cancelamento da análise em andamento. Há no máximo uma.
    em_andamento: Option<Arc<AtomicBool>>,
    /// Última análise exibida. Ausente até a primeira terminar.
    analise: Option<Result<Estrutura, Erro>>,
    /// Aviso mostrado na barra de estado.
    aviso_atual: usize,
    espera_do_erro: Option<Task<()>>,
    _mudancas: Subscription,
}

impl Documento {
    pub fn novo(texto: Entity<EditorState>, cx: &mut Context<Self>) -> Self {
        let mudancas = cx.subscribe(&texto, |documento, _, evento: &InputEvent, cx| {
            if matches!(evento, InputEvent::Change) {
                documento.texto_mudou(cx);
            }
        });
        let mut documento = Self {
            texto,
            revisao: 0,
            ultima_mudanca: Instant::now(),
            em_andamento: None,
            analise: None,
            aviso_atual: 0,
            espera_do_erro: None,
            _mudancas: mudancas,
        };
        documento.analisar(cx);
        documento
    }

    pub fn texto(&self) -> &Entity<EditorState> {
        &self.texto
    }

    pub fn analise(&self) -> Option<&Result<Estrutura, Erro>> {
        self.analise.as_ref()
    }

    pub fn aviso_atual(&self) -> usize {
        self.aviso_atual
    }

    /// Linha do Texto onde o trecho começa, a partir de 1.
    pub fn linha(&self, trecho: Trecho, cx: &App) -> usize {
        let texto = self.texto.read(cx).text();
        // O trecho pode ser de uma revisão anterior, mais longa.
        texto.offset_to_point(trecho.intervalo().start.min(texto.len())).row + 1
    }

    /// Seleciona o trecho no Texto e leva o foco até ele.
    pub fn ir_ate(&self, trecho: Trecho, window: &mut Window, cx: &mut App) {
        self.texto.update(cx, |texto, cx| {
            texto.set_selected_range(trecho.intervalo(), cx);
            texto.focus(window, cx);
        });
    }

    /// Vai até o Aviso mostrado ou, se ele já está selecionado, até o próximo.
    pub fn ir_ao_aviso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(estrutura)) = &self.analise else { return };
        let avisos = estrutura.avisos();
        let Some(mut aviso) = avisos.get(self.aviso_atual) else { return };
        if self.texto.read(cx).selected_range() == aviso.trecho.intervalo() {
            self.aviso_atual = (self.aviso_atual + 1) % avisos.len();
            aviso = &avisos[self.aviso_atual];
        }
        self.ir_ate(aviso.trecho, window, cx);
        cx.notify();
    }

    fn texto_mudou(&mut self, cx: &mut Context<Self>) {
        self.revisao += 1;
        self.ultima_mudanca = Instant::now();
        self.espera_do_erro = None;
        match &self.em_andamento {
            // O resultado seria descartado. Ao parar, ela dá lugar à análise do Texto novo.
            Some(cancelar) => cancelar.store(true, Ordering::Relaxed),
            None => self.analisar(cx),
        }
    }

    fn analisar(&mut self, cx: &mut Context<Self>) {
        let revisao = self.revisao;
        let cancelar = Arc::new(AtomicBool::new(false));
        self.em_andamento = Some(cancelar.clone());
        let texto = self.texto.read(cx).text().clone();
        let analise =
            cx.background_spawn(async move { analise::analisar(&texto.to_string(), &cancelar) });
        cx.spawn(async move |documento, cx| {
            let resultado = analise.await;
            // Falha só se a aba já foi fechada.
            let _ = documento.update(cx, |documento, cx| {
                documento.em_andamento = None;
                if documento.revisao != revisao {
                    documento.analisar(cx);
                    return;
                }
                match resultado {
                    Ok(estrutura) => documento.mostrar(Ok(estrutura), cx),
                    Err(Falha::Erro(erro)) => documento.mostrar_erro_apos_a_espera(erro, cx),
                    Err(Falha::Cancelada) => {}
                }
            });
        })
        .detach();
    }

    fn mostrar_erro_apos_a_espera(&mut self, erro: Erro, cx: &mut Context<Self>) {
        let espera = ESPERA_DO_ERRO.saturating_sub(self.ultima_mudanca.elapsed());
        self.espera_do_erro = Some(cx.spawn(async move |documento, cx| {
            cx.background_executor().timer(espera).await;
            let _ = documento.update(cx, |documento, cx| documento.mostrar(Err(erro), cx));
        }));
    }

    fn mostrar(&mut self, analise: Result<Estrutura, Erro>, cx: &mut Context<Self>) {
        let avisos = analise.as_ref().map_or(0, |estrutura| estrutura.avisos().len());
        if self.aviso_atual >= avisos {
            self.aviso_atual = 0;
        }
        self.analise = Some(analise);
        cx.notify();
    }
}

impl Drop for Documento {
    fn drop(&mut self) {
        if let Some(cancelar) = &self.em_andamento {
            cancelar.store(true, Ordering::Relaxed);
        }
    }
}
