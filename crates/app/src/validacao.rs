//! Validação de um Documento com o seu schema, em segundo plano.

use crate::documento::Documento;
use gpui_kit::{component::input::Rope, *};
use openjsoneditor_core::{
    analise::Trecho,
    arquivo::{self, Conferencia, FalhaAoAbrir, Motivo, Versao, mesmo_caminho},
    conteudo::Conteudo,
    esquema::{
        Esquema, EsquemaDeclarado, FalhaAoCriar, FalhaAoValidar, Origem, Problema, Resolvido,
        Violacoes, gerar, resolver,
    },
    perfil::Associacao,
    projecao::TAMANHO_FLUIDO,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Tempo sem digitar até validar.
const PAUSA: Duration = Duration::from_millis(150);
/// O mesmo, acima do tamanho fluido.
const PAUSA_DO_GRANDE: Duration = Duration::from_secs(1);

/// Documentos que podem ser o schema de outro, ou uma parte dele.
#[derive(Default)]
struct Abertos(Vec<WeakEntity<Documento>>);

impl Global for Abertos {}

pub fn registrar_aberto(documento: &Entity<Documento>, cx: &mut App) {
    let abertos = &mut cx.default_global::<Abertos>().0;
    abertos.retain(|documento| documento.upgrade().is_some());
    abertos.push(documento.downgrade());
}

pub fn abertos(cx: &App) -> Vec<Entity<Documento>> {
    let abertos = cx.try_global::<Abertos>();
    abertos.into_iter().flat_map(|abertos| &abertos.0).filter_map(WeakEntity::upgrade).collect()
}

/// O Texto de uma aba, como estava quando a leitura do schema começou.
struct Aberta {
    id: EntityId,
    versao: u64,
    identidade: Option<PathBuf>,
    texto: Rope,
}

fn textos_abertos(cx: &App) -> Vec<Aberta> {
    let abertos = abertos(cx).into_iter();
    abertos
        .map(|documento| {
            let atual = documento.read(cx);
            Aberta {
                id: documento.entity_id(),
                versao: atual.versao(),
                identidade: atual.identidade().map(ToOwned::to_owned),
                texto: atual.texto().read(cx).text().clone(),
            }
        })
        .collect()
}

fn com_arquivo<'a>(abertas: &'a [Aberta], identidade: &Path) -> Option<&'a Aberta> {
    abertas.iter().find(|aberta| {
        aberta.identidade.as_ref().is_some_and(|aberta| mesmo_caminho(aberta, identidade))
    })
}

/// Um arquivo do schema, e como ele estava ao ser lido.
struct Lido {
    /// Ausente em uma aba sem arquivo.
    identidade: Option<PathBuf>,
    visto: Visto,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visto {
    Aba(EntityId, u64),
    /// Sem versão se não pôde ser lido.
    Disco(Option<Versao>),
}

impl Lido {
    /// O Texto que vale agora é outro, ou o arquivo foi aberto ou fechado.
    fn mudou_nas_abas(&self, abertas: &[Aberta]) -> bool {
        let agora = match (&self.identidade, self.visto) {
            (Some(identidade), _) => com_arquivo(abertas, identidade),
            (None, Visto::Aba(id, _)) => abertas.iter().find(|aberta| aberta.id == id),
            (None, Visto::Disco(_)) => None,
        };
        match (agora, self.visto) {
            (Some(aberta), visto) => visto != Visto::Aba(aberta.id, aberta.versao),
            (None, Visto::Aba(..)) => true,
            (None, Visto::Disco(_)) => false,
        }
    }
}

/// Outro programa mudou um dos arquivos. Acessa o disco.
fn mudou_no_disco(lidos: &[(PathBuf, Option<Versao>)]) -> bool {
    lidos.iter().any(|(caminho, visto)| match arquivo::conferir(caminho, visto.as_ref(), 0) {
        Conferencia::Igual => false,
        Conferencia::Ausente | Conferencia::Inacessivel => visto.is_some(),
        Conferencia::Regravado(versao, _) => *visto != Some(versao),
    })
}

/// O schema que o usuário escolheu.
enum Escolhido {
    Arquivo(PathBuf),
    /// Uma aba, enquanto ela não tem arquivo.
    Aba {
        documento: WeakEntity<Documento>,
        numero: usize,
    },
}

/// O schema em uso, ou por que ele não serve.
struct EmUso {
    origem: Origem,
    esquema: Result<Arc<Esquema>, Problema>,
    lidos: Vec<Lido>,
}

/// O que a barra de estado mostra.
pub enum Situacao {
    SemEsquema,
    /// O Documento declara um schema remoto, que não é carregado.
    Remoto(String),
    Desligada,
    Problema(Problema),
    /// O Documento não pôde ser validado.
    Falha(FalhaAoValidar),
    /// O Documento tem Erro.
    Pausada,
    Validando,
    Pronta {
        violacoes: usize,
        mais: bool,
        avisos: usize,
    },
}

/// O que só a janela faz.
#[derive(Clone)]
pub enum Pedido {
    EscolherArquivo,
    AbrirEsquema(Origem, Option<Trecho>),
    AlternarLista,
    /// Mostrar o Documento criado, ou por que ele não foi.
    MostrarCriado(Criacao, Result<Resolvido, FalhaAoCriar>),
}

/// Um Documento novo que sai deste.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Criacao {
    /// Um schema que o descreve.
    Esquema,
    /// Ele, com os `$ref` resolvidos.
    SemReferencias,
}

pub struct Validacao {
    documento: Entity<Documento>,
    escolhido: Option<Escolhido>,
    desligada: bool,
    /// A associação que o perfil já tem, e de qual arquivo.
    lembrado: (Option<PathBuf>, Associacao),
    /// O que o Documento declara, em qual versão e com qual caminho, de que um `$schema` relativo
    /// depende.
    declarado: Option<(Arc<Conteudo>, Option<PathBuf>, Option<EsquemaDeclarado>)>,
    em_uso: Option<EmUso>,
    recarregar: bool,
    /// A versão validada por último.
    validado: Option<Arc<Conteudo>>,
    falha: Option<FalhaAoValidar>,
    /// A versão em validação e o sinal de cancelamento. Há no máximo uma.
    em_andamento: Option<(Arc<Conteudo>, Arc<AtomicBool>)>,
    /// O Documento em criação e o sinal de cancelamento. Há no máximo um.
    criando: Option<(Criacao, Arc<AtomicBool>)>,
    _mudancas: Subscription,
}

impl EventEmitter<Pedido> for Validacao {}

struct Resultado {
    /// Ausente se o schema em uso continua valendo.
    carregado: Option<EmUso>,
    violacoes: Option<Result<Violacoes, FalhaAoValidar>>,
}

impl Validacao {
    pub fn nova(
        documento: Entity<Documento>,
        associacao: Associacao,
        cx: &mut Context<Self>,
    ) -> Self {
        let mudancas = cx.observe(&documento, |validacao, _, cx| {
            validacao.trabalhar(cx);
            cx.notify();
        });
        let caminho = documento.read(cx).caminho().map(ToOwned::to_owned);
        Self {
            documento,
            lembrado: (caminho, associacao.clone()),
            escolhido: associacao.esquema.map(Escolhido::Arquivo),
            desligada: associacao.desligada,
            declarado: None,
            em_uso: None,
            recarregar: false,
            validado: None,
            falha: None,
            em_andamento: None,
            criando: None,
            _mudancas: mudancas,
        }
    }

    pub fn documento(&self) -> &Entity<Documento> {
        &self.documento
    }

    pub fn desligada(&self) -> bool {
        self.desligada
    }

    /// Há um schema escolhido pelo usuário, que prevalece sobre o declarado.
    pub fn associada(&self) -> bool {
        self.escolhido.is_some()
    }

    pub fn associacao(&self) -> Associacao {
        let esquema = match &self.escolhido {
            Some(Escolhido::Arquivo(caminho)) => Some(caminho.clone()),
            _ => None,
        };
        Associacao { esquema, desligada: self.desligada }
    }

    /// Número da aba sem arquivo que é o schema.
    pub fn esquema_em_aba(&self) -> Option<usize> {
        match self.escolhido {
            Some(Escolhido::Aba { numero, .. }) => Some(numero),
            _ => None,
        }
    }

    /// O arquivo e a associação dele, se o perfil ainda não a tem.
    pub fn associacao_a_lembrar(&mut self, cx: &App) -> Option<(PathBuf, Associacao)> {
        let caminho = self.documento.read(cx).caminho().map(ToOwned::to_owned);
        let atual = (caminho, self.associacao());
        if atual == self.lembrado {
            return None;
        }
        self.lembrado = atual.clone();
        Some((atual.0?, atual.1))
    }

    pub fn escolher_arquivo(&mut self, caminho: PathBuf, cx: &mut Context<Self>) {
        self.escolher(Some(Escolhido::Arquivo(caminho)), cx);
    }

    pub fn escolher_aba(&mut self, documento: &Entity<Documento>, cx: &mut Context<Self>) {
        let atual = documento.read(cx);
        let escolhido = match (atual.caminho(), atual.numero()) {
            (Some(caminho), _) => Escolhido::Arquivo(caminho.to_owned()),
            (None, numero) => Escolhido::Aba {
                documento: documento.downgrade(),
                numero: numero.unwrap_or_default(),
            },
        };
        self.escolher(Some(escolhido), cx);
    }

    /// Volta a valer o schema que o Documento declara, se há um.
    pub fn desassociar(&mut self, cx: &mut Context<Self>) {
        self.escolher(None, cx);
    }

    fn escolher(&mut self, escolhido: Option<Escolhido>, cx: &mut Context<Self>) {
        // Escolher um schema é pedir a validação.
        self.desligada &= escolhido.is_none();
        self.escolhido = escolhido;
        self.recarregar(cx);
    }

    pub fn ligar(&mut self, ligar: bool, cx: &mut Context<Self>) {
        self.desligada = !ligar;
        self.recarregar(cx);
    }

    fn recarregar(&mut self, cx: &mut Context<Self>) {
        self.recarregar = true;
        self.cancelar();
        self.trabalhar(cx);
        cx.notify();
    }

    /// Se é este o schema em uso.
    pub fn usa(&self, documento: &Entity<Documento>, cx: &App) -> bool {
        let atual = documento.read(cx);
        match (self.origem(cx), &self.escolhido) {
            (Some(Origem::Arquivo(caminho)), _) => {
                atual.caminho().is_some_and(|aberto| mesmo_caminho(aberto, &caminho))
            }
            (Some(Origem::Aba(_)), Some(Escolhido::Aba { documento: escolhido, .. })) => {
                escolhido.entity_id() == documento.entity_id()
            }
            _ => false,
        }
    }

    fn declarado(&self) -> Option<&EsquemaDeclarado> {
        self.declarado.as_ref()?.2.as_ref()
    }

    /// De onde vem o schema: o escolhido ou, sem ele, o declarado.
    pub fn origem(&self, cx: &App) -> Option<Origem> {
        match (&self.escolhido, self.declarado()) {
            (Some(Escolhido::Arquivo(caminho)), _) => Some(Origem::Arquivo(caminho.clone())),
            (Some(Escolhido::Aba { documento, numero }), _) => {
                // Depois de salva, vale o arquivo dela.
                let salva = documento
                    .upgrade()
                    .and_then(|documento| documento.read(cx).caminho().map(ToOwned::to_owned));
                Some(salva.map_or(Origem::Aba(*numero), Origem::Arquivo))
            }
            (None, Some(EsquemaDeclarado::Arquivo(caminho))) => {
                Some(Origem::Arquivo(caminho.clone()))
            }
            (None, _) => None,
        }
    }

    pub fn esquema(&self) -> Option<&Arc<Esquema>> {
        self.em_uso.as_ref().filter(|_| !self.desligada)?.esquema.as_ref().ok()
    }

    pub fn situacao(&self, cx: &App) -> Situacao {
        let documento = self.documento.read(cx);
        if self.origem(cx).is_none() {
            return match self.declarado() {
                Some(EsquemaDeclarado::Remoto(url)) => Situacao::Remoto(url.clone()),
                _ => Situacao::SemEsquema,
            };
        }
        if self.desligada {
            return Situacao::Desligada;
        }
        let problema = self.em_uso.as_ref().and_then(|em_uso| em_uso.esquema.as_ref().err());
        if let Some(problema) = problema {
            return Situacao::Problema(problema.clone());
        }
        if documento.erro().is_some() {
            return Situacao::Pausada;
        }
        let grande = documento.valido().is_some_and(|valido| e_grande(valido));
        if self.validado.is_none() || (grande && self.em_andamento.is_some()) {
            return Situacao::Validando;
        }
        if let Some(falha) = self.falha {
            return Situacao::Falha(falha);
        }
        let violacoes = documento.violacoes();
        Situacao::Pronta {
            violacoes: violacoes.map_or(0, |violacoes| violacoes.lista().len()),
            mais: violacoes.is_some_and(|violacoes| violacoes.mais()),
            avisos: self.esquema().map_or(0, |esquema| esquema.avisos().len()),
        }
    }

    /// Pastas em que o schema e o que ele referencia estão, para serem vigiadas.
    pub fn pastas(&self) -> impl Iterator<Item = &Path> {
        let lidos = self.em_uso.iter().filter(|_| !self.desligada).flat_map(|em_uso| &em_uso.lidos);
        lidos.filter_map(|lido| lido.identidade.as_ref()?.parent())
    }

    /// Recarrega o schema se o Texto dele mudou em uma aba.
    pub fn conferir_abas(&mut self, cx: &mut Context<Self>) {
        // Uma aba salva passa a ser um arquivo, que continua valendo depois de ela fechar.
        if let Some(Escolhido::Aba { documento, .. }) = &self.escolhido
            && let Some(caminho) =
                documento.upgrade().and_then(|aba| aba.read(cx).caminho().map(ToOwned::to_owned))
        {
            self.escolhido = Some(Escolhido::Arquivo(caminho));
        }
        let Some(em_uso) = self.em_uso.as_ref().filter(|_| !self.desligada) else { return };
        if em_uso.lidos.is_empty() {
            return;
        }
        let abertas = textos_abertos(cx);
        if em_uso.lidos.iter().any(|lido| lido.mudou_nas_abas(&abertas)) {
            self.recarregar(cx);
        }
    }

    /// Recarrega o schema se outro programa mudou um dos seus arquivos.
    pub fn conferir_disco(&mut self, cx: &mut Context<Self>) {
        let Some(em_uso) = self.em_uso.as_ref().filter(|_| !self.desligada) else { return };
        let no_disco = em_uso.lidos.iter().filter_map(|lido| match lido.visto {
            Visto::Disco(versao) => Some((lido.identidade.clone()?, versao)),
            Visto::Aba(..) => None,
        });
        let no_disco: Vec<_> = no_disco.collect();
        if no_disco.is_empty() {
            return;
        }
        let conferencia = cx.background_spawn(async move { mudou_no_disco(&no_disco) });
        cx.spawn(async move |validacao, cx| {
            if conferencia.await {
                // Falha só se a aba já foi fechada.
                let _ = validacao.update(cx, |validacao, cx| validacao.recarregar(cx));
            }
        })
        .detach();
    }

    pub fn criando(&self) -> Option<Criacao> {
        self.criando.as_ref().map(|(criacao, _)| *criacao)
    }

    /// O Documento pode dar origem a outro: não tem Erro, e nenhum está sendo criado.
    pub fn pode_criar(&self, cx: &App) -> bool {
        self.criando.is_none() && matches!(self.documento.read(cx).analise(), Some(Ok(_)))
    }

    /// Cria outro Documento em segundo plano. O pedido para o mostrar vem no fim.
    pub fn criar(&mut self, criacao: Criacao, cx: &mut Context<Self>) {
        let documento = self.documento.read(cx);
        let Some(Ok(conteudo)) = documento.analise().filter(|_| self.criando.is_none()) else {
            return;
        };
        let conteudo = conteudo.clone();
        let origem = match (documento.caminho(), documento.numero()) {
            (Some(caminho), _) => Origem::Arquivo(caminho.to_owned()),
            (None, numero) => Origem::Aba(numero.unwrap_or_default()),
        };
        let aba = self.documento.entity_id();
        let abertas = match criacao {
            Criacao::Esquema => Vec::new(),
            Criacao::SemReferencias => textos_abertos(cx),
        };
        let cancelar = Arc::new(AtomicBool::new(false));
        self.criando = Some((criacao, cancelar.clone()));
        let trabalho = cx.background_spawn(async move {
            match criacao {
                Criacao::Esquema => {
                    gerar(&conteudo, &cancelar).map(|texto| Resolvido { texto, remotas: 0 })
                }
                Criacao::SemReferencias => {
                    let fonte = |origem: &Origem| ler(origem, &abertas, Some(aba)).0;
                    resolver(&origem, &fonte, &cancelar)
                }
            }
        });
        cx.spawn(async move |validacao, cx| {
            let criado = trabalho.await;
            // Falha só se a aba já foi fechada.
            let _ = validacao.update(cx, |validacao, cx| {
                validacao.criando = None;
                cx.emit(Pedido::MostrarCriado(criacao, criado));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn cancelar(&self) {
        if let Some((_, cancelar)) = &self.em_andamento {
            cancelar.store(true, Ordering::Relaxed);
        }
    }

    /// Valida a última versão sem Erro, se ela ainda não foi validada com o schema atual.
    fn trabalhar(&mut self, cx: &mut Context<Self>) {
        let documento = self.documento.read(cx);
        let Some(Ok(conteudo)) = documento.analise() else {
            // Em pausa, as marcas das Visões ficam, a não ser que a validação seja desligada.
            if self.desligada || self.origem(cx).is_none() {
                self.esquecer(cx);
            }
            return;
        };
        let conteudo = conteudo.clone();
        let mesma = |outra: &Arc<Conteudo>| Arc::ptr_eq(outra, &conteudo);
        let caminho = documento.caminho();
        let em_dia = self
            .declarado
            .as_ref()
            .is_some_and(|(versao, visto, _)| mesma(versao) && visto.as_deref() == caminho);
        if !em_dia {
            let declarado = EsquemaDeclarado::de(&conteudo, caminho);
            self.declarado = Some((conteudo.clone(), caminho.map(ToOwned::to_owned), declarado));
        }
        let origem = self.origem(cx).filter(|_| !self.desligada);
        if let Some((versao, _)) = &self.em_andamento {
            if !mesma(versao) || origem.is_none() {
                self.cancelar();
            }
            return;
        }
        let Some(origem) = origem else {
            self.esquecer(cx);
            return;
        };
        let em_uso = self.em_uso.as_ref().filter(|em_uso| em_uso.origem == origem);
        let carregar = std::mem::take(&mut self.recarregar) || em_uso.is_none();
        if !carregar && self.validado.as_ref().is_some_and(mesma) {
            return;
        }
        let pronto = em_uso.filter(|_| !carregar).map(|em_uso| em_uso.esquema.clone().ok());

        let documento = self.documento.read(cx);
        let pausa = match documento.versao() {
            0 => Duration::ZERO,
            _ if e_grande(&conteudo) => PAUSA_DO_GRANDE,
            _ => PAUSA,
        };
        let espera = pausa.saturating_sub(documento.parado_ha());
        let espera = cx.background_executor().timer(espera);
        let cancelar = Arc::new(AtomicBool::new(false));
        self.em_andamento = Some((conteudo.clone(), cancelar.clone()));
        cx.spawn(async move |validacao, cx| {
            espera.await;
            // O Texto das abas é lido só agora, com o que foi digitado durante a pausa.
            let Ok((abertas, aba)) = validacao.update(cx, |validacao, cx| {
                let aba = match &validacao.escolhido {
                    Some(Escolhido::Aba { documento, .. }) => Some(documento.entity_id()),
                    _ => None,
                };
                (if carregar { textos_abertos(cx) } else { Vec::new() }, aba)
            }) else {
                return;
            };
            let resultado = cx
                .background_spawn({
                    let (conteudo, cancelar) = (conteudo.clone(), cancelar.clone());
                    async move {
                        let carregado = carregar.then(|| carregar_esquema(origem, abertas, aba));
                        let esquema = match &carregado {
                            Some(carregado) => carregado.esquema.clone().ok(),
                            None => pronto.flatten(),
                        };
                        let violacoes =
                            esquema.map(|esquema| esquema.validar(&conteudo, &cancelar));
                        Resultado { carregado, violacoes }
                    }
                })
                .await;
            let _ = validacao.update(cx, |validacao, cx| {
                validacao.em_andamento = None;
                validacao.terminar(conteudo, resultado, cancelar.load(Ordering::Relaxed), cx);
                validacao.trabalhar(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Tira o schema e as marcas dele.
    fn esquecer(&mut self, cx: &mut Context<Self>) {
        let havia = self.em_uso.take().is_some() | self.validado.take().is_some();
        self.falha = None;
        let valido = self.documento.read(cx).valido().cloned();
        if let Some(valido) = valido.filter(|_| havia) {
            self.mostrar(&valido, None, cx);
        }
    }

    fn terminar(
        &mut self,
        conteudo: Arc<Conteudo>,
        resultado: Resultado,
        cancelada: bool,
        cx: &mut Context<Self>,
    ) {
        let Resultado { carregado, violacoes } = resultado;
        if let Some(carregado) = carregado {
            self.em_uso = Some(carregado);
        }
        // As marcas de antes ficam até a próxima terminar.
        if cancelada {
            self.validado =
                self.validado.take().filter(|validado| !Arc::ptr_eq(validado, &conteudo));
            return;
        }
        self.falha = match &violacoes {
            Some(Err(falha)) => Some(*falha),
            _ => None,
        };
        self.validado = Some(conteudo.clone());
        self.mostrar(&conteudo, violacoes.and_then(Result::ok).map(Arc::new), cx);
    }

    fn mostrar(
        &self,
        conteudo: &Arc<Conteudo>,
        violacoes: Option<Arc<Violacoes>>,
        cx: &mut Context<Self>,
    ) {
        self.documento.update(cx, |documento, cx| {
            documento.mostrar_violacoes(conteudo, violacoes, cx);
        });
    }
}

impl Drop for Validacao {
    fn drop(&mut self) {
        self.cancelar();
        if let Some((_, cancelar)) = &self.criando {
            cancelar.store(true, Ordering::Relaxed);
        }
    }
}

fn e_grande(conteudo: &Conteudo) -> bool {
    conteudo.texto().len() > TAMANHO_FLUIDO
}

/// O texto de um schema, com o das abas no lugar do disco, e o que foi lido para isso. `aba` é a do
/// schema sem arquivo.
fn ler(
    origem: &Origem,
    abertas: &[Aberta],
    aba: Option<EntityId>,
) -> (Result<String, FalhaAoAbrir>, Option<Lido>) {
    let (identidade, aberta) = match origem {
        Origem::Arquivo(caminho) => {
            let identidade = arquivo::identidade(caminho);
            let aberta = com_arquivo(abertas, &identidade);
            (Some(identidade), aberta)
        }
        Origem::Aba(_) => (None, abertas.iter().find(|aberta| Some(aberta.id) == aba)),
    };
    if let Some(aberta) = aberta {
        let visto = Visto::Aba(aberta.id, aberta.versao);
        return (Ok(aberta.texto.to_string()), Some(Lido { identidade, visto }));
    }
    let Some(caminho) = identidade else {
        return (Err(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado)), None);
    };
    let leitura = arquivo::abrir(&caminho);
    let visto = Visto::Disco(leitura.as_ref().ok().map(|(_, versao)| *versao));
    (leitura.map(|(lido, _)| lido.texto), Some(Lido { identidade: Some(caminho), visto }))
}

fn carregar_esquema(origem: Origem, abertas: Vec<Aberta>, aba: Option<EntityId>) -> EmUso {
    let lidos = Mutex::new(Vec::new());
    let fonte = |origem: &Origem| {
        let (texto, lido) = ler(origem, &abertas, aba);
        lidos.lock().unwrap_or_else(PoisonError::into_inner).extend(lido);
        texto
    };
    let carregado = Esquema::carregar(&origem, &fonte);
    let lidos = lidos.into_inner().unwrap_or_else(PoisonError::into_inner);
    EmUso { origem, esquema: carregado.esquema.map(Arc::new), lidos }
}
