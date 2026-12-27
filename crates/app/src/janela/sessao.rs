//! Guardar e restaurar as abas e as alterações não salvas.

use super::{
    Janela,
    aba::{Aba, DOCUMENTO_NOVO, Vista},
    nome_de,
};
use crate::{
    documento::{Documento, Origem},
    perfil::{Perfil, gravar_sessao, pasta_local, rascunhos, registrar_falha},
};
use gpui_kit::{
    component::{WindowExt as _, notification::Notification},
    *,
};
use openjsoneditor_core::{
    arquivo::{self, FalhaAoAbrir, Motivo},
    perfil::{AbaGuardada, Sessao},
};
use rust_i18n::t;
use std::{path::PathBuf, time::Duration};

/// De quanto em quanto tempo os Rascunhos e a sessão são postos em dia. Com o tempo da gravação,
/// uma falha perde no máximo 2 segundos de edição.
const INTERVALO: Duration = Duration::from_secs(1);

/// Espera entre duas tentativas de fechar durante uma gravação.
const ESPERA_AO_FECHAR: Duration = Duration::from_millis(30);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fase {
    /// Antes de as abas voltarem, a sessão em disco é a única cópia delas.
    Restaurando,
    Aberta,
    Fechando,
    /// Tudo já foi guardado ou descartado.
    Encerrada,
}

/// O que se sabe da sessão guardada em disco.
pub(super) struct Guardada {
    /// Esta instância é a dona da sessão.
    dona: bool,
    restaura: bool,
    fase: Fase,
    ultima: Option<Sessao>,
    gravando: bool,
    /// O que abas fechadas ainda têm a apagar ou a gravar.
    apagando: Vec<Task<()>>,
    /// O usuário já sabe que os Rascunhos não estão sendo gravados.
    avisou: bool,
}

impl Guardada {
    pub(super) fn nova(dona: bool, restaurar: bool) -> Self {
        Self {
            dona,
            restaura: dona && restaurar,
            fase: Fase::Restaurando,
            ultima: None,
            gravando: false,
            apagando: Vec::new(),
            avisou: false,
        }
    }

    pub(super) fn restaura(&self) -> bool {
        self.restaura
    }

    /// Outra instância pode ser a dona dos dados, e antes de as abas voltarem eles são a única
    /// cópia delas.
    pub(super) fn pode_esquecer(&self) -> bool {
        self.dona && self.fase == Fase::Aberta
    }

    pub(super) fn restaurando(&self) -> bool {
        self.fase == Fase::Restaurando
    }

    pub(super) fn fechando(&self) -> bool {
        self.fase == Fase::Fechando
    }

    pub(super) fn encerrando(&self) -> bool {
        matches!(self.fase, Fase::Fechando | Fase::Encerrada)
    }
}

/// O que há para gravar do que se lembra por arquivo.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Mudou {
    ocultas: bool,
    arranjos: bool,
    esquemas: bool,
}

fn gravar_por_arquivo(perfil: &Perfil, mudou: Mudou) {
    if mudou.ocultas {
        perfil.gravar_ocultos();
    }
    if mudou.arranjos {
        perfil.gravar_arranjos();
    }
    if mudou.esquemas {
        perfil.gravar_esquemas();
    }
}

/// Uma aba lida do disco, pronta para ser mostrada.
struct Lida {
    texto: Option<String>,
    origem: Origem,
    vista: Vista,
    esquema_em_aba: Option<usize>,
}

/// Lê o Rascunho ou, sem ele, o arquivo. Devolve o caminho se nada pôde ser lido.
fn ler(aba: AbaGuardada) -> Result<Lida, PathBuf> {
    let vista = Vista {
        lugar: aba.vista,
        ocultas: aba.ocultas,
        arranjo: aba.arranjo,
        associacao: aba.associacao,
    };
    let esquema_em_aba = aba.esquema_em_aba;
    let com_identidade = |caminho: PathBuf| {
        let identidade = arquivo::identidade(&caminho);
        (caminho, identidade)
    };
    if let Some(nome) = aba.rascunho {
        match rascunhos().ler(&nome) {
            Ok((rascunho, texto)) => {
                let origem = Origem {
                    arquivo: rascunho.arquivo.map(com_identidade),
                    numero: rascunho.numero,
                    codificacao: rascunho.codificacao,
                    base: rascunho.base,
                    rascunho: Some(nome),
                    criado: false,
                };
                return Ok(Lida { texto: Some(texto), origem, vista, esquema_em_aba });
            }
            // O arquivo do Rascunho fica onde está.
            Err(erro) => registrar_falha("ler um Rascunho", erro.into()),
        }
    }
    let Some(caminho) = aba.arquivo else {
        let origem = Origem {
            arquivo: None,
            numero: aba.numero,
            codificacao: Default::default(),
            base: None,
            rascunho: None,
            criado: false,
        };
        return Ok(Lida { texto: None, origem, vista, esquema_em_aba });
    };
    match arquivo::abrir(&caminho) {
        Ok((lido, versao)) => {
            let origem = Origem {
                arquivo: Some(com_identidade(caminho)),
                numero: aba.numero,
                codificacao: lido.codificacao,
                base: Some(versao),
                rascunho: None,
                criado: false,
            };
            Ok(Lida { texto: Some(lido.texto), origem, vista, esquema_em_aba })
        }
        Err(falha) => {
            if let FalhaAoAbrir::Acesso(motivo) = falha {
                registrar_falha("reabrir", motivo);
            }
            Err(caminho)
        }
    }
}

impl Janela {
    /// Traz de volta as abas da última sessão e só então abre os arquivos.
    pub(super) fn restaurar(
        &mut self,
        arquivos: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.guardada.dona {
            self.guardada.fase = Fase::Aberta;
            return self.abrir(arquivos, window, cx);
        }
        let restaura = self.guardada.restaura;
        let sessao = cx.background_spawn(async move {
            rascunhos().limpar_restos();
            let mut sessao = Sessao::ler(&pasta_local());
            if !restaura {
                // Um Rascunho pode ser a única cópia de um trabalho: volta mesmo assim.
                sessao.abas.retain(|aba| aba.rascunho.is_some());
                sessao.ativa = 0;
                let _ = Sessao::apagar(&pasta_local());
            }
            sessao
        });
        cx.spawn_in(window, async move |janela, cx| {
            let Sessao { abas, ativa } = sessao.await;
            // Ao mesmo tempo: uma pasta de rede lenta não soma com as outras.
            let leituras: Vec<_> =
                abas.into_iter().map(|aba| cx.background_spawn(async move { ler(aba) })).collect();
            let mut lidas = Vec::new();
            for leitura in leituras {
                lidas.push(leitura.await);
            }
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.mostrar_sessao(lidas, ativa, window, cx);
                janela.abrir(arquivos, window, cx);
            });
        })
        .detach();
    }

    fn mostrar_sessao(
        &mut self,
        lidas: Vec<Result<Lida, PathBuf>>,
        ativa: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.guardada.fase == Fase::Restaurando {
            self.guardada.fase = Fase::Aberta;
        }
        let mut perdidos = Vec::new();
        let mut abas: Vec<Aba> = Vec::new();
        let mut esquemas_em_abas = Vec::new();
        let mut a_ativar = 0;
        for (indice, lida) in lidas.into_iter().enumerate() {
            match lida {
                Ok(Lida { texto, origem, mut vista, esquema_em_aba }) => {
                    if let Some((caminho, _)) = &origem.arquivo {
                        vista.ocultas = self.perfil.ocultos().do_arquivo(caminho);
                        vista.arranjo = self.perfil.arranjos().do_arquivo(caminho);
                        vista.associacao = self.perfil.esquemas().do_arquivo(caminho);
                    }
                    let texto = texto.unwrap_or_else(|| DOCUMENTO_NOVO.into());
                    let aba = Aba::com(texto, origem, vista, window, cx);
                    esquemas_em_abas
                        .extend(esquema_em_aba.map(|numero| (aba.validacao.clone(), numero)));
                    abas.push(aba);
                }
                Err(caminho) => perdidos.push(nome_de(&caminho)),
            }
            if indice == ativa {
                a_ativar = abas.len().saturating_sub(1);
            }
        }
        for (validacao, numero) in esquemas_em_abas {
            let do_numero = |aba: &&Aba| aba.documento.read(cx).numero() == Some(numero);
            let Some(esquema) = abas.iter().find(do_numero).map(|aba| aba.documento.clone()) else {
                continue;
            };
            validacao.update(cx, |validacao, cx| {
                let ligada = !validacao.desligada();
                validacao.escolher_aba(&esquema, cx);
                validacao.ligar(ligada, cx);
            });
        }
        if !abas.is_empty() {
            // O que o usuário fez enquanto esperava continua, depois das abas que voltaram.
            let em_uso = std::mem::take(&mut self.abas).into_iter().filter(|aba| {
                let documento = aba.documento.read(cx);
                documento.caminho().is_some() || documento.alterado()
            });
            let restauradas = abas.len();
            abas.extend(em_uso);
            self.abas = abas;
            let indice = if self.abas.len() > restauradas { restauradas } else { a_ativar };
            self.ativar(indice, window, cx);
            self.conferir_arquivos(window, cx);
        }
        if !perdidos.is_empty() {
            let aviso = t!("sessao.nao_voltaram", nomes = perdidos.join(", "));
            window.push_notification(Notification::warning(aviso).autohide(false), cx);
        }
        cx.notify();
    }

    fn sessao(&self, cx: &App) -> Sessao {
        let abas = self.abas.iter().map(|aba| {
            let documento = aba.documento.read(cx);
            let visoes = aba.visoes.read(cx);
            let validacao = aba.validacao.read(cx);
            // O que o perfil guarda por arquivo vale também sem a sessão.
            let sem_arquivo = documento.caminho().is_none();
            AbaGuardada {
                arquivo: documento.caminho().map(ToOwned::to_owned),
                numero: documento.numero().unwrap_or(1),
                rascunho: Some(documento.nome_do_rascunho().to_owned()),
                vista: visoes.vista(),
                ocultas: match sem_arquivo {
                    true => documento.ocultas().clone(),
                    false => Default::default(),
                },
                arranjo: match sem_arquivo {
                    true => visoes.arranjo(),
                    false => Default::default(),
                },
                associacao: match sem_arquivo {
                    true => validacao.associacao(),
                    false => Default::default(),
                },
                esquema_em_aba: validacao.esquema_em_aba(),
            }
        });
        Sessao { abas: abas.collect(), ativa: self.ativa }
    }

    /// Sessão que ainda não está em disco, se houver o que gravar.
    fn sessao_pendente(&self, cx: &App) -> Option<Sessao> {
        if !self.guardada.restaura || self.guardada.fase == Fase::Restaurando {
            return None;
        }
        Some(self.sessao(cx)).filter(|sessao| self.guardada.ultima.as_ref() != Some(sessao))
    }

    fn guardar_sessao(&mut self, cx: &mut Context<Self>) -> Option<Task<()>> {
        if self.guardada.gravando {
            return None;
        }
        let sessao = self.sessao_pendente(cx)?;
        self.guardada.gravando = true;
        let gravacao = cx.background_spawn(async move {
            gravar_sessao(&sessao);
            sessao
        });
        Some(cx.spawn(async move |janela, cx| {
            let sessao = gravacao.await;
            let _ = janela.update(cx, |janela, _| {
                janela.guardada.gravando = false;
                // Depois de uma falha, só tenta de novo quando algo mudar.
                janela.guardada.ultima = Some(sessao);
            });
        }))
    }

    /// Põe no perfil as chaves ocultas, o arranjo das Visões e o schema dos arquivos em que eles
    /// mudaram.
    fn guardar_por_arquivo(&self, cx: &mut Context<Self>) -> Option<Task<()>> {
        let mudou = self.lembrar_por_arquivo(cx);
        let perfil = self.perfil.clone();
        (mudou != Mudou::default())
            .then(|| cx.background_spawn(async move { gravar_por_arquivo(&perfil, mudou) }))
    }

    fn lembrar_por_arquivo(&self, cx: &mut Context<Self>) -> Mudou {
        let mut mudou = Mudou::default();
        for aba in &self.abas {
            let ocultas = aba.documento.update(cx, |documento, _| documento.ocultas_a_lembrar());
            if let Some((caminho, chaves)) = ocultas {
                mudou.ocultas |= self.perfil.ocultos().lembrar(&caminho, chaves);
            }
            let arranjo = aba.visoes.update(cx, |visoes, cx| visoes.arranjo_a_lembrar(cx));
            if let Some((caminho, arranjo)) = arranjo {
                mudou.arranjos |= self.perfil.arranjos().lembrar(&caminho, arranjo);
            }
            let associacao =
                aba.validacao.update(cx, |validacao, cx| validacao.associacao_a_lembrar(cx));
            if let Some((caminho, associacao)) = associacao {
                mudou.esquemas |= self.perfil.esquemas().lembrar(&caminho, associacao);
            }
        }
        mudou
    }

    /// Guarda as abas mesmo que o usuário as tenha apagado do disco e nada tenha mudado desde então.
    fn guardar_sessao_ao_fechar(&mut self, cx: &mut Context<Self>) -> Option<Task<()>> {
        self.guardada.ultima = None;
        self.guardar_sessao(cx)
    }

    pub(super) fn ligar_restauracao(&mut self, ligar: bool, cx: &App) {
        self.guardada.restaura = self.guardada.dona && ligar;
        self.guardada.ultima = None;
        // Os Rascunhos que já existem ficam: podem ser a única cópia de um trabalho.
        if !ligar && self.guardada.pode_esquecer() {
            cx.background_spawn(async {
                if let Err(erro) = Sessao::apagar(&pasta_local()) {
                    registrar_falha("apagar a sessão", erro.into());
                }
            })
            .detach();
        }
    }

    /// Apaga os dados locais. As abas e os Rascunhos só voltam ao disco quando algo mudar, ou ao
    /// fechar o aplicativo.
    pub(super) fn esquecer_sessao(&mut self, cx: &mut Context<Self>) -> Task<Result<(), Motivo>> {
        cx.spawn(async move |janela, cx| {
            loop {
                let Ok(limpeza) = janela.update(cx, |janela, cx| {
                    // Uma gravação em andamento traria a sessão de volta.
                    (!janela.guardada.gravando).then(|| {
                        janela.guardada.ultima = Some(janela.sessao(cx));
                        let pedidos: Vec<_> = janela
                            .abas
                            .iter()
                            .filter_map(|aba| {
                                let _ = aba.visoes.update(cx, |visoes, cx| {
                                    // Como as chaves ocultas, abaixo.
                                    visoes.arranjo_a_lembrar(cx)
                                });
                                let _ = aba
                                    .validacao
                                    .update(cx, |validacao, cx| validacao.associacao_a_lembrar(cx));
                                aba.documento.update(cx, |documento, cx| {
                                    // As que ainda iriam para o disco são apagadas com as outras.
                                    let _ = documento.ocultas_a_lembrar();
                                    documento.esquecer_rascunho(cx)
                                })
                            })
                            .collect();
                        let perfil = janela.perfil.clone();
                        cx.background_spawn(async move {
                            // Todos, mesmo que um falhe.
                            let rascunhos: Vec<_> =
                                pedidos.into_iter().map(|pedido| pedido.atender()).collect();
                            perfil.apagar_dados_locais().and(rascunhos.into_iter().collect())
                        })
                    })
                }) else {
                    return Ok(());
                };
                match limpeza {
                    Some(limpeza) => return limpeza.await,
                    None => cx.background_executor().timer(ESPERA_AO_FECHAR).await,
                }
            }
        })
    }

    fn guardar_rascunhos(
        &mut self,
        agora: bool,
        cx: &mut Context<Self>,
    ) -> Vec<Task<Result<(), Motivo>>> {
        let restaura = self.guardada.restaura;
        let documentos = self.abas.iter().map(|aba| aba.documento.clone());
        documentos
            .filter_map(|documento| {
                documento.update(cx, |documento, cx| documento.guardar(restaura, agora, cx))
            })
            .collect()
    }

    /// Mantém os Rascunhos, a sessão e as vigias em dia enquanto a janela existir.
    pub(super) fn guardar_sempre(&mut self, window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |janela, cx| {
            loop {
                cx.background_executor().timer(INTERVALO).await;
                let guardados = janela.update_in(cx, |janela, window, cx| {
                    if matches!(janela.guardada.fase, Fase::Restaurando | Fase::Aberta) {
                        janela.guardar_em_dia(window, cx);
                    }
                });
                if guardados.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn guardar_em_dia(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for aba in &self.abas {
            aba.validacao.update(cx, |validacao, cx| validacao.conferir_abas(cx));
        }
        self.atualizar_vigias(cx);
        if let Some(gravacao) = self.guardar_por_arquivo(cx) {
            gravacao.detach();
        }
        if let Some(gravacao) = self.guardar_sessao(cx) {
            gravacao.detach();
        }
        for rascunho in self.guardar_rascunhos(false, cx) {
            cx.spawn_in(window, async move |janela, cx| {
                let Err(motivo) = rascunho.await else { return };
                cx.background_spawn(async move { registrar_falha("guardar um Rascunho", motivo) })
                    .detach();
                let _ = janela.update_in(cx, |janela, window, cx| {
                    if !std::mem::replace(&mut janela.guardada.avisou, true) {
                        let aviso = Notification::warning(t!("sessao.sem_rascunho"));
                        window.push_notification(aviso.autohide(false), cx);
                    }
                });
            })
            .detach();
        }
    }

    /// Antes de fechar uma aba, guarda o que só ela sabe.
    pub(super) fn guardar_antes_de_fechar_aba(&mut self, cx: &mut Context<Self>) {
        let gravacao = self.guardar_por_arquivo(cx);
        self.guardada.apagando.extend(gravacao);
    }

    pub(super) fn apagar_rascunho(
        &mut self,
        documento: &Entity<Documento>,
        cx: &mut Context<Self>,
    ) {
        self.guardada.apagando.retain(|tarefa| !tarefa.is_ready());
        let pedido = documento.update(cx, |documento, cx| documento.descartar_rascunho(cx));
        let Some(pedido) = pedido else { return };
        self.guardada.apagando.push(cx.background_spawn(async move {
            if let Err(motivo) = pedido.atender() {
                registrar_falha("apagar um Rascunho", motivo);
            }
        }));
    }

    /// Fecha quando tudo estiver em disco. Se não for possível guardar, volta a perguntar.
    pub(super) fn guardar_e_fechar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.guardada.encerrando() {
            return;
        }
        let restaurando = self.guardada.restaurando();
        self.guardada.fase = Fase::Fechando;
        cx.notify();
        let visoes = self.visoes().clone();
        visoes.update(cx, |visoes, cx| visoes.concluir_edicao(window, cx));
        cx.spawn_in(window, async move |janela, cx| {
            loop {
                let Ok(passo) = janela.update(cx, |janela, cx| {
                    let ocupado = janela.guardada.gravando
                        || janela.abas.iter().any(|aba| {
                            let documento = aba.documento.read(cx);
                            documento.salvando() || documento.guardando()
                        });
                    (!ocupado).then(|| {
                        let apagando = std::mem::take(&mut janela.guardada.apagando);
                        (janela.guardar_rascunhos(true, cx), apagando)
                    })
                }) else {
                    return;
                };
                let Some((rascunhos, apagando)) = passo else {
                    cx.background_executor().timer(ESPERA_AO_FECHAR).await;
                    continue;
                };
                for tarefa in apagando {
                    tarefa.await;
                }
                let nada_pendente = rascunhos.is_empty();
                for rascunho in rascunhos {
                    let Err(motivo) = rascunho.await else { continue };
                    registrar_falha("guardar um Rascunho ao fechar", motivo);
                    let _ = janela.update_in(cx, |janela, window, cx| {
                        janela.guardada.fase = Fase::Aberta;
                        let aviso = Notification::warning(t!("sessao.sem_rascunho"));
                        window.push_notification(aviso.autohide(false), cx);
                        janela.fechar_janela(Vec::new(), window, cx);
                    });
                    return;
                }
                if nada_pendente {
                    break;
                }
            }
            if let Ok(Some(gravacao)) =
                janela.update(cx, |janela, cx| janela.guardar_por_arquivo(cx))
            {
                gravacao.await;
            }
            // Sem as abas de antes, a sessão em disco continua valendo.
            if !restaurando
                && let Ok(Some(gravacao)) =
                    janela.update(cx, |janela, cx| janela.guardar_sessao_ao_fechar(cx))
            {
                gravacao.await;
            }
            let _ = janela.update_in(cx, |janela, window, cx| janela.encerrar(window, cx));
        })
        .detach();
    }

    /// Fecha depois de o usuário ter respondido por cada Documento alterado.
    pub(super) fn descartar_e_fechar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guardada.fase = Fase::Encerrada;
        let documentos: Vec<_> = self.abas.iter().map(|aba| aba.documento.clone()).collect();
        for documento in documentos {
            self.apagar_rascunho(&documento, cx);
        }
        let apagando = std::mem::take(&mut self.guardada.apagando);
        let por_arquivo = self.guardar_por_arquivo(cx);
        let sessao = self.guardar_sessao_ao_fechar(cx);
        cx.spawn_in(window, async move |janela, cx| {
            for tarefa in apagando.into_iter().chain(por_arquivo).chain(sessao) {
                tarefa.await;
            }
            let _ = janela.update_in(cx, |janela, window, cx| janela.encerrar(window, cx));
        })
        .detach();
    }

    /// Último passo, com tudo em disco. A janela só continua se o instalador pedido não abrir.
    fn encerrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.entregar_instalador(window, cx) {
            self.guardada.fase = Fase::Encerrada;
            window.remove_window();
        } else {
            self.guardada.fase = Fase::Aberta;
            cx.notify();
        }
    }

    /// Guarda tudo antes de voltar: o Windows encerra o processo em seguida.
    pub(super) fn guardar_ao_sair(&mut self, cx: &mut Context<Self>) {
        gravar_por_arquivo(&self.perfil, self.lembrar_por_arquivo(cx));
        if !self.guardada.restaura || self.guardada.fase == Fase::Encerrada {
            return;
        }
        for aba in &self.abas {
            let pedido =
                aba.documento.update(cx, |documento, cx| documento.rascunho_pendente(true, cx));
            if let Some(Err(motivo)) = pedido.map(|pedido| pedido.atender()) {
                registrar_falha("guardar um Rascunho ao sair", motivo);
            }
        }
        self.guardada.ultima = None;
        if let Some(sessao) = self.sessao_pendente(cx) {
            gravar_sessao(&sessao);
        }
    }
}
