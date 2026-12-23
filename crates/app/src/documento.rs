//! Documento aberto: o Texto e, em segundo plano, a análise e o Diagrama que o acompanham.

use gpui_kit::{
    component::input::{EditorState, InputEditsEvent, RopeExt as _},
    *,
};
use openjsoneditor_core::{
    analise::{Erro, Falha, Trecho},
    conteudo::{Conteudo, Mudanca},
    layout::{Contagem, Diagrama, Rotulos},
    projecao::{Cores, Lotes, Projecao},
};
use rust_i18n::t;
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
    ultima_mudanca: Instant,
    /// Trocas no Texto desde a versão mostrada no Diagrama.
    mudancas: Vec<Mudanca>,
    pendente: Pendente,
    /// Trabalho em segundo plano e o seu sinal de cancelamento. Há no máximo um.
    em_andamento: Option<(Trabalho, Arc<AtomicBool>)>,
    /// Última análise exibida. Ausente até a primeira terminar.
    analise: Option<Result<Arc<Conteudo>, Erro>>,
    /// Da última versão sem Erro.
    diagrama: Option<Arc<Diagrama>>,
    /// Lotes abertos, na versão mostrada no Diagrama.
    lotes: Lotes,
    cores: Cores,
    /// Aviso mostrado na barra de estado.
    aviso_atual: usize,
    espera_do_erro: Option<Task<()>>,
    _mudancas: Subscription,
}

/// O Diagrama foi trocado.
pub struct DiagramaTrocado {
    /// Quanto o Nó com o cursor do Texto saiu do lugar.
    pub deslocamento: (f64, f64),
}

impl EventEmitter<DiagramaTrocado> for Documento {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trabalho {
    /// Analisar o Texto e refazer o Diagrama.
    Texto,
    /// Refazer o Diagrama da mesma versão, com outros Lotes.
    Lotes,
}

#[derive(Default)]
struct Pendente {
    texto: bool,
    lotes: bool,
}

/// O que um trabalho precisa para refazer o Diagrama.
struct Pedido {
    anterior: Option<Arc<Diagrama>>,
    mudancas: Vec<Mudanca>,
    lotes: Lotes,
    cores: Cores,
    cursor: usize,
    rotulos: Rotulos,
}

struct Resultado {
    conteudo: Arc<Conteudo>,
    diagrama: Diagrama,
    lotes: Lotes,
    cores: Cores,
    deslocamento: (f64, f64),
}

impl Pedido {
    fn executar(self, conteudo: Arc<Conteudo>, cancelar: &AtomicBool) -> Result<Resultado, Falha> {
        let Self { anterior, mudancas, lotes, mut cores, cursor, rotulos } = self;
        let lotes = match &anterior {
            Some(anterior) if !Arc::ptr_eq(anterior.projecao().conteudo(), &conteudo) => {
                lotes.acompanhar(anterior.projecao().conteudo(), &conteudo, &mudancas)
            }
            _ => lotes,
        };
        let projecao = Projecao::nova(conteudo.clone(), &lotes, &mut cores, cancelar);
        let diagrama = projecao
            .and_then(|projecao| Diagrama::novo(projecao, rotulos, cancelar))
            .ok_or(Falha::Cancelada)?;
        let deslocamento = anterior
            .map_or((0., 0.), |anterior| diagrama.deslocamento(&anterior, &mudancas, cursor));
        Ok(Resultado { conteudo, diagrama, lotes, cores, deslocamento })
    }
}

impl Documento {
    pub fn novo(texto: Entity<EditorState>, cx: &mut Context<Self>) -> Self {
        let mudancas = cx.subscribe(&texto, |documento, _, evento: &InputEditsEvent, cx| {
            documento.mudancas.extend(evento.edits().iter().map(|(troca, _)| Mudanca {
                inicio: troca.start_byte,
                fim_antigo: troca.old_end_byte,
                fim_novo: troca.new_end_byte,
            }));
            documento.texto_mudou(cx);
        });
        let mut documento = Self {
            texto,
            ultima_mudanca: Instant::now(),
            mudancas: Vec::new(),
            pendente: Pendente { texto: true, lotes: false },
            em_andamento: None,
            analise: None,
            diagrama: None,
            lotes: Lotes::default(),
            cores: Cores::default(),
            aviso_atual: 0,
            espera_do_erro: None,
            _mudancas: mudancas,
        };
        documento.trabalhar(cx);
        documento
    }

    pub fn texto(&self) -> &Entity<EditorState> {
        &self.texto
    }

    pub fn analise(&self) -> Option<&Result<Arc<Conteudo>, Erro>> {
        self.analise.as_ref()
    }

    pub fn diagrama(&self) -> Option<&Arc<Diagrama>> {
        self.diagrama.as_ref()
    }

    /// Erro do Texto atual, que deixa o Diagrama desatualizado.
    pub fn erro(&self) -> Option<Erro> {
        self.analise.as_ref()?.as_ref().err().copied()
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
        let Some(Ok(conteudo)) = &self.analise else { return };
        let avisos = conteudo.estrutura().avisos();
        let Some(mut aviso) = avisos.get(self.aviso_atual) else { return };
        if self.texto.read(cx).selected_range() == aviso.trecho.intervalo() {
            self.aviso_atual = (self.aviso_atual + 1) % avisos.len();
            aviso = &avisos[self.aviso_atual];
        }
        self.ir_ate(aviso.trecho, window, cx);
        cx.notify();
    }

    /// Mostra mais um Lote do objeto ou array de `diagrama`.
    pub fn abrir_lote(&mut self, diagrama: &Arc<Diagrama>, item: usize, cx: &mut Context<Self>) {
        // O Diagrama pode ter sido trocado depois de desenhado.
        if !self.diagrama.as_ref().is_some_and(|atual| Arc::ptr_eq(atual, diagrama)) {
            return;
        }
        self.lotes.abrir(item);
        self.pendente.lotes = true;
        // Um trabalho em andamento usa os Lotes de antes.
        self.cancelar();
        self.trabalhar(cx);
    }

    fn texto_mudou(&mut self, cx: &mut Context<Self>) {
        self.ultima_mudanca = Instant::now();
        self.espera_do_erro = None;
        self.pendente.texto = true;
        if matches!(self.em_andamento, Some((Trabalho::Texto, _))) {
            self.cancelar();
        }
        self.trabalhar(cx);
    }

    fn cancelar(&self) {
        if let Some((_, cancelar)) = &self.em_andamento {
            cancelar.store(true, Ordering::Relaxed);
        }
    }

    /// Começa o próximo trabalho pendente, se não há outro em andamento.
    fn trabalhar(&mut self, cx: &mut Context<Self>) {
        if self.em_andamento.is_some() {
            return;
        }
        let trabalho = if std::mem::take(&mut self.pendente.lotes) {
            Trabalho::Lotes
        } else if std::mem::take(&mut self.pendente.texto) {
            Trabalho::Texto
        } else {
            return;
        };

        let cancelar = Arc::new(AtomicBool::new(false));
        self.em_andamento = Some((trabalho, cancelar.clone()));
        let texto = self.texto.read(cx);
        let mut pedido = Pedido {
            anterior: self.diagrama.clone(),
            mudancas: Vec::new(),
            lotes: self.lotes.clone(),
            cores: self.cores.clone(),
            cursor: texto.cursor(),
            rotulos: rotulos(),
        };
        let resultado = match (trabalho, &self.diagrama) {
            (Trabalho::Lotes, Some(diagrama)) => {
                // Abrir um Lote só acrescenta Nós abaixo e à direita: nada precisa ser compensado.
                pedido.anterior = None;
                let conteudo = diagrama.projecao().conteudo().clone();
                let cancelar = cancelar.clone();
                cx.background_spawn(async move { pedido.executar(conteudo, &cancelar) })
            }
            _ => {
                pedido.mudancas = self.mudancas.clone();
                let texto = texto.text().clone();
                let cancelar = cancelar.clone();
                cx.background_spawn(async move {
                    let conteudo = Conteudo::analisar(texto.to_string(), &cancelar)?;
                    pedido.executar(Arc::new(conteudo), &cancelar)
                })
            }
        };
        cx.spawn(async move |documento, cx| {
            let resultado = resultado.await;
            // Falha só se a aba já foi fechada.
            let _ = documento.update(cx, |documento, cx| {
                documento.em_andamento = None;
                match resultado {
                    // O pedido mudou enquanto ele era atendido.
                    _ if cancelar.load(Ordering::Relaxed) => match trabalho {
                        Trabalho::Texto => documento.pendente.texto = true,
                        Trabalho::Lotes => documento.pendente.lotes = true,
                    },
                    Ok(resultado) => documento.mostrar_resultado(trabalho, resultado, cx),
                    Err(Falha::Erro(erro)) => documento.mostrar_erro_apos_a_espera(erro, cx),
                    Err(Falha::Cancelada) => {}
                }
                documento.trabalhar(cx);
            });
        })
        .detach();
    }

    fn mostrar_resultado(
        &mut self,
        trabalho: Trabalho,
        resultado: Resultado,
        cx: &mut Context<Self>,
    ) {
        let Resultado { conteudo, diagrama, lotes, cores, deslocamento } = resultado;
        self.diagrama = Some(Arc::new(diagrama));
        self.lotes = lotes;
        self.cores = cores;
        if trabalho == Trabalho::Texto {
            self.mudancas.clear();
            self.mostrar_analise(Ok(conteudo));
        }
        cx.emit(DiagramaTrocado { deslocamento });
        cx.notify();
    }

    fn mostrar_erro_apos_a_espera(&mut self, erro: Erro, cx: &mut Context<Self>) {
        let espera = ESPERA_DO_ERRO.saturating_sub(self.ultima_mudanca.elapsed());
        self.espera_do_erro = Some(cx.spawn(async move |documento, cx| {
            cx.background_executor().timer(espera).await;
            let _ = documento.update(cx, |documento, cx| {
                documento.mostrar_analise(Err(erro));
                if documento.diagrama.is_none() {
                    let vazio = Diagrama::novo(
                        Projecao::sem_conteudo(),
                        rotulos(),
                        &AtomicBool::new(false),
                    );
                    documento.diagrama = vazio.map(Arc::new);
                }
                cx.notify();
            });
        }));
    }

    fn mostrar_analise(&mut self, analise: Result<Arc<Conteudo>, Erro>) {
        let avisos = analise.as_ref().map_or(0, |conteudo| conteudo.estrutura().avisos().len());
        if self.aviso_atual >= avisos {
            self.aviso_atual = 0;
        }
        self.analise = Some(analise);
    }
}

impl Drop for Documento {
    fn drop(&mut self) {
        self.cancelar();
    }
}

/// Textos do Diagrama no idioma da interface.
fn rotulos() -> Rotulos {
    macro_rules! contagem {
        ($chave:literal) => {
            Contagem {
                um: t!(concat!($chave, ".um")).into(),
                varios: t!(concat!($chave, ".varios")).into(),
            }
        };
    }
    Rotulos {
        documento: t!("documento.sem_titulo", numero = 1).into(),
        documento_vazio: t!("estado.vazio").into(),
        chaves: contagem!("diagrama.chaves"),
        itens: contagem!("diagrama.itens"),
        mais_campos: contagem!("diagrama.mais_campos"),
        mais_itens: contagem!("diagrama.mais_itens"),
    }
}
