//! Abrir e salvar arquivos, e o que fazer com alterações não salvas.

use super::{
    Acao, Janela,
    aba::{Aba, Vista},
    nome_de,
    pergunta::{Botao, motivo_de_nao_abrir, motivo_do_acesso},
};
use crate::{
    documento::{Documento, FalhaAoSalvar, Origem},
    perfil::{e_das_preferencias, registrar_falha},
    preferencias::{em_uso, identificador},
};
use async_channel::Receiver;
use gpui_kit::{
    component::{WindowExt as _, notification::Notification},
    *,
};
use openjsoneditor_core::{
    analise::e_json_lines,
    arquivo::{self, FalhaAoAbrir, FalhaAoGravar, mesmo_caminho},
    dialogo,
};
use rust_i18n::t;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

impl Janela {
    pub(super) fn escolher_arquivos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Um segundo diálogo ficaria por cima do primeiro.
        if self.escolhendo {
            return;
        }
        let Some(dono) = identificador(window) else { return };
        self.escolhendo = true;
        let perfil = self.perfil.clone();
        let do_documento = pasta_de(self.documento().read(cx));
        let padrao = em_uso(cx).pasta_padrao.clone();
        let escolha = cx.background_spawn(async move {
            let pasta = perfil.pasta_inicial(do_documento, padrao);
            dialogo::escolher_arquivos(dono, pasta.as_deref())
        });
        cx.spawn_in(window, async move |janela, cx| {
            let caminhos = escolha.await;
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.escolhendo = false;
                janela.abrir(caminhos, window, cx);
            });
        })
        .detach();
    }

    /// Abre os arquivos na ordem, um por aba. O que já está aberto só tem a aba ativada.
    pub fn abrir(&mut self, caminhos: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.abrindo(caminhos, window, cx).detach();
    }

    /// Como [`Self::abrir`]. Termina quando todos já foram atendidos.
    pub(super) fn abrindo(
        &mut self,
        caminhos: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn_in(window, async move |janela, cx| {
            for caminho in caminhos {
                let identidade = cx
                    .background_spawn({
                        let caminho = caminho.clone();
                        async move { arquivo::identidade(&caminho) }
                    })
                    .await;
                let ja_aberto = janela.update_in(cx, |janela, window, cx| {
                    let ja_aberto = janela.ativar_arquivo(&identidade, window, cx);
                    if ja_aberto {
                        janela.registrar_recente(&caminho, cx);
                    } else {
                        janela.abrindo.push(nome_de(&caminho));
                        cx.notify();
                    }
                    ja_aberto
                });
                match ja_aberto {
                    Ok(false) => {}
                    Ok(true) => continue,
                    Err(_) => return,
                }
                let (leitura, json_lines) = cx
                    .background_spawn({
                        let caminho = caminho.clone();
                        async move {
                            let leitura = arquivo::abrir(&caminho);
                            if let Err(FalhaAoAbrir::Acesso(motivo)) = leitura {
                                registrar_falha("abrir", motivo);
                            }
                            let json_lines =
                                leitura.as_ref().is_ok_and(|(lido, _)| e_json_lines(&lido.texto));
                            (leitura, json_lines)
                        }
                    })
                    .await;
                let nome = nome_de(&caminho);
                let resposta = janela.update_in(cx, |janela, window, cx| {
                    if let Some(indice) = janela.abrindo.iter().position(|outro| *outro == nome) {
                        janela.abrindo.remove(indice);
                    }
                    cx.notify();
                    json_lines.then(|| janela.perguntar_json_lines(&nome, window, cx))
                });
                match resposta {
                    // Sem resposta, o diálogo foi fechado: os outros arquivos ainda abrem.
                    Ok(Some(resposta)) if resposta.recv().await.is_err() => continue,
                    Ok(_) => {}
                    Err(_) => return,
                }
                let mostrado = janela.update_in(cx, |janela, window, cx| {
                    match leitura {
                        // Outro pedido pode tê-lo aberto durante a leitura ou a pergunta.
                        Ok(_) if janela.ativar_arquivo(&identidade, window, cx) => {}
                        Ok((lido, versao)) => {
                            janela.registrar_recente(&caminho, cx);
                            let vista = Vista {
                                lugar: None,
                                ocultas: janela.perfil.ocultos().do_arquivo(&caminho),
                                arranjo: janela.perfil.arranjos().do_arquivo(&caminho),
                                associacao: janela.perfil.esquemas().do_arquivo(&caminho),
                            };
                            let origem = Origem {
                                arquivo: Some((caminho, identidade)),
                                numero: 1,
                                codificacao: lido.codificacao,
                                base: Some(versao),
                                rascunho: None,
                                criado: false,
                            };
                            let aba = Aba::com(lido.texto, origem, vista, window, cx);
                            janela.mostrar(aba, window, cx);
                        }
                        Err(falha) => {
                            let titulo = t!("arquivo.nao_abriu", nome = nome);
                            janela.informar(titulo.into(), motivo_de_nao_abrir(falha), window, cx);
                        }
                    }
                });
                if mostrado.is_err() {
                    return;
                }
            }
        })
    }

    /// Pergunta se um arquivo JSON Lines deve ser aberto. Só "Abrir" envia uma resposta: sem ela,
    /// o canal é fechado junto com o diálogo.
    fn perguntar_json_lines(
        &self,
        nome: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Receiver<()> {
        let (responder, resposta) = async_channel::bounded(1);
        let abrir: Acao = Box::new(move |_, _, _| {
            let _ = responder.try_send(());
        });
        let botoes = vec![
            Botao::novo(t!("dialogo.cancelar"), None),
            Botao::novo(t!("arquivo.abrir"), Some(abrir)).principal(),
        ];
        let titulo = t!("arquivo.json_lines", nome = nome);
        let explicacao = t!("arquivo.json_lines_limites").into();
        self.perguntar(titulo.into(), explicacao, botoes, window, cx);
        resposta
    }

    /// Ativa a aba do arquivo. Informa se ele está aberto.
    fn ativar_arquivo(
        &mut self,
        identidade: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let indice = self.abas.iter().position(|aba| {
            let aberto = aba.documento.read(cx).identidade();
            aberto.is_some_and(|aberto| mesmo_caminho(aberto, identidade))
        });
        if let Some(indice) = indice {
            self.ativar(indice, window, cx);
        }
        indice.is_some()
    }

    fn registrar_recente(&mut self, caminho: &Path, cx: &App) {
        self.perfil.recentes().registrar(caminho);
        self.gravar_recentes(cx);
    }

    pub(super) fn limpar_recentes(&mut self, cx: &App) {
        self.perfil.recentes().limpar();
        self.gravar_recentes(cx);
    }

    fn gravar_recentes(&self, cx: &App) {
        let perfil = self.perfil.clone();
        cx.background_spawn(async move { perfil.gravar_recentes() }).detach();
    }

    /// Grava o Documento. `depois` só acontece com a gravação confirmada.
    pub(super) fn salvar(
        &mut self,
        documento: Entity<Documento>,
        depois: Option<Acao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match documento.read(cx).caminho().map(Path::to_owned) {
            Some(caminho) => self.gravar(documento, caminho, false, depois, window, cx),
            None => self.salvar_como(documento, depois, window, cx),
        }
    }

    pub(super) fn salvar_como(
        &mut self,
        documento: Entity<Documento>,
        depois: Option<Acao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // O usuário precisa ver qual Documento está salvando.
        self.ativar_documento(&documento, window, cx);
        let atual = documento.read(cx);
        let nome = match atual.caminho() {
            Some(_) => atual.nome(),
            None => format!("{}.json", atual.nome()),
        };
        let perfil = self.perfil.clone();
        let do_documento = pasta_de(atual);
        let padrao = em_uso(cx).pasta_padrao.clone();
        let pasta = cx.background_spawn(async move { perfil.pasta_inicial(do_documento, padrao) });
        cx.spawn_in(window, async move |janela, cx| {
            let pasta = pasta.await.unwrap_or_default();
            let Ok(escolha) = cx.update(|_, cx| cx.prompt_for_new_path(&pasta, Some(&nome))) else {
                return;
            };
            let Ok(Ok(Some(caminho))) = escolha.await else { return };
            let _ = janela.update_in(cx, |janela, window, cx| {
                janela.gravar(documento, caminho, false, depois, window, cx);
            });
        })
        .detach();
    }

    /// Sem `por_cima`, pergunta antes de apagar o que outro programa gravou.
    fn gravar(
        &mut self,
        documento: Entity<Documento>,
        caminho: PathBuf,
        por_cima: bool,
        depois: Option<Acao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let identidade = cx.background_spawn({
            let caminho = caminho.clone();
            async move { arquivo::identidade(&caminho) }
        });
        cx.spawn_in(window, async move |janela, cx| {
            let identidade = identidade.await;
            let gravacao = janela.update_in(cx, |janela, window, cx| {
                // Duas abas do mesmo arquivo apagariam o trabalho uma da outra.
                let em_outra_aba = janela.abas.iter().any(|aba| {
                    let aberto = aba.documento.read(cx).identidade();
                    aba.documento != documento
                        && aberto.is_some_and(|aberto| mesmo_caminho(aberto, &identidade))
                });
                if em_outra_aba {
                    let titulo = t!("arquivo.nao_salvou", nome = nome_de(&caminho));
                    let motivo = t!("arquivo.em_outra_aba");
                    janela.informar(titulo.into(), motivo.into(), window, cx);
                    return None;
                }
                let arquivo = (caminho.clone(), identidade);
                Some(documento.update(cx, |documento, cx| documento.gravar(arquivo, por_cima, cx)))
            });
            let Ok(Some(gravacao)) = gravacao else { return };
            let gravacao = gravacao.await;
            if let Err(FalhaAoSalvar::Gravacao(falha)) = &gravacao {
                let motivo = falha.motivo;
                cx.background_spawn(async move { registrar_falha("salvar", motivo) }).detach();
            }
            let _ = janela.update_in(cx, |janela, window, cx| match gravacao {
                Ok(()) => {
                    // Outro programa pode ter mudado o arquivo durante a gravação.
                    janela.conferir(documento.clone(), window, cx);
                    janela.registrar_recente(&caminho, cx);
                    if documento.read(cx).identidade().is_some_and(e_das_preferencias) {
                        janela.reler_preferencias(window, cx);
                    }
                    if documento.read(cx).vazio(cx) {
                        let aviso = Notification::warning(t!("arquivo.salvo_vazio"));
                        window.push_notification(aviso, cx);
                    }
                    if let Some(depois) = depois {
                        depois(janela, window, cx);
                    }
                }
                Err(FalhaAoSalvar::MudouNoDisco) => {
                    janela.conferir(documento.clone(), window, cx);
                    janela.perguntar_por_cima(documento, caminho, depois, window, cx);
                }
                Err(FalhaAoSalvar::Gravacao(falha)) => {
                    janela.explicar_falha(documento, &caminho, falha, depois, window, cx);
                }
            });
        })
        .detach();
    }

    fn perguntar_por_cima(
        &mut self,
        documento: Entity<Documento>,
        caminho: PathBuf,
        depois: Option<Acao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ativar_documento(&documento, window, cx);
        let titulo = t!("arquivo.mudou_antes_de_salvar", nome = nome_de(&caminho));
        // Só um dos dois botões chega a usá-la.
        let depois = Rc::new(RefCell::new(depois));
        let por_cima: Acao = Box::new({
            let (documento, depois) = (documento.clone(), depois.clone());
            move |janela, window, cx| {
                janela.gravar(documento, caminho, true, depois.take(), window, cx);
            }
        });
        let salvar_como: Acao = Box::new(move |janela, window, cx| {
            janela.salvar_como(documento, depois.take(), window, cx);
        });
        let botoes = vec![
            Botao::novo(t!("dialogo.cancelar"), None),
            Botao::novo(t!("arquivo.salvar_por_cima"), Some(por_cima)),
            Botao::novo(t!("menu.salvar_como"), Some(salvar_como)).principal(),
        ];
        let explicacao = t!("arquivo.por_cima_apaga").into();
        self.perguntar(titulo.into(), explicacao, botoes, window, cx);
    }

    fn explicar_falha(
        &mut self,
        documento: Entity<Documento>,
        caminho: &Path,
        falha: FalhaAoGravar,
        depois: Option<Acao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut motivo = motivo_do_acesso(falha.motivo).to_string();
        if let Some(copia) = falha.recuperado {
            motivo.push(' ');
            motivo.push_str(&t!("arquivo.copia_guardada", caminho = copia.display()));
        }
        let salvar_como: Acao =
            Box::new(|janela, window, cx| janela.salvar_como(documento, depois, window, cx));
        let botoes = vec![
            Botao::novo(t!("dialogo.cancelar"), None),
            Botao::novo(t!("menu.salvar_como"), Some(salvar_como)).principal(),
        ];
        let titulo = t!("arquivo.nao_salvou", nome = nome_de(caminho));
        self.perguntar(titulo.into(), motivo.into(), botoes, window, cx);
    }

    /// Salva todos os Documentos alterados. Os sem arquivo perguntam onde, um de cada vez.
    pub(super) fn salvar_tudo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let alterados = self.abas.iter().map(|aba| aba.documento.clone());
        let (com_arquivo, sem_arquivo): (Vec<_>, Vec<_>) = alterados
            .filter(|documento| documento.read(cx).alterado())
            .partition(|documento| documento.read(cx).caminho().is_some());
        for documento in com_arquivo {
            self.salvar(documento, None, window, cx);
        }
        self.salvar_em_sequencia(sem_arquivo.into_iter(), window, cx);
    }

    fn salvar_em_sequencia(
        &mut self,
        mut documentos: std::vec::IntoIter<Entity<Documento>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(documento) = documentos.next() {
            let proximo: Acao = Box::new(move |janela, window, cx| {
                janela.salvar_em_sequencia(documentos, window, cx);
            });
            self.salvar_como(documento, Some(proximo), window, cx);
        }
    }

    /// Segue para `depois`, perguntando antes o que fazer com alterações não salvas.
    fn resolver_alteracoes(
        &mut self,
        documento: Entity<Documento>,
        depois: Acao,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !documento.read(cx).alterado() {
            return depois(self, window, cx);
        }
        self.ativar_documento(&documento, window, cx);
        let titulo = t!("arquivo.salvar_antes", nome = documento.read(cx).nome());
        // Só um dos dois botões chega a usá-la.
        let depois = Rc::new(RefCell::new(Some(depois)));
        let descartar: Acao = Box::new({
            let depois = depois.clone();
            move |janela, window, cx| {
                if let Some(depois) = depois.take() {
                    depois(janela, window, cx);
                }
            }
        });
        let salvar: Acao =
            Box::new(move |janela, window, cx| janela.salvar(documento, depois.take(), window, cx));
        let botoes = vec![
            Botao::novo(t!("dialogo.cancelar"), None),
            Botao::novo(t!("dialogo.descartar"), Some(descartar)),
            Botao::novo(t!("menu.salvar"), Some(salvar)).principal(),
        ];
        let explicacao = t!("arquivo.alteracoes_se_perdem").into();
        self.perguntar(titulo.into(), explicacao, botoes, window, cx);
    }

    /// Fecha a aba do Documento, perguntando antes pelas alterações.
    pub(super) fn fechar_aba(
        &mut self,
        documento: Entity<Documento>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fechar: Acao = Box::new({
            let documento = documento.clone();
            move |janela, window, cx| janela.remover(&documento, window, cx)
        });
        self.resolver_alteracoes(documento, fechar, window, cx);
    }

    /// Fecha a janela depois de perguntar por cada Documento alterado.
    ///
    /// `resolvidos` são os que já tiveram resposta. Nenhuma aba é fechada antes da última, para
    /// que "Cancelar" não perca nada.
    pub(super) fn fechar_janela(
        &mut self,
        mut resolvidos: Vec<Entity<Documento>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let proximo = self
            .abas
            .iter()
            .map(|aba| &aba.documento)
            .find(|documento| documento.read(cx).alterado() && !resolvidos.contains(documento));
        let Some(proximo) = proximo.cloned() else {
            return self.descartar_e_fechar(window, cx);
        };
        resolvidos.push(proximo.clone());
        let seguir: Acao =
            Box::new(move |janela, window, cx| janela.fechar_janela(resolvidos, window, cx));
        self.resolver_alteracoes(proximo, seguir, window, cx);
    }

    /// Com a restauração ligada, guarda tudo e fecha sem perguntar nada.
    pub(super) fn pode_fechar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Quem desistiu de atualizar em uma pergunta e agora só fecha não quer mais instalar.
        if !self.guardada.encerrando() {
            self.a_instalar = None;
        }
        if self.guardada.restaura() {
            self.guardar_e_fechar(window, cx);
        } else {
            let alterado = self.abas.iter().any(|aba| aba.documento.read(cx).alterado());
            // O diálogo aberto precisa de uma resposta antes.
            if !alterado || !window.has_active_dialog(cx) {
                self.fechar_janela(Vec::new(), window, cx);
            }
        }
        false
    }
}

pub(super) fn pasta_de(documento: &Documento) -> Option<PathBuf> {
    documento.caminho()?.parent().map(Path::to_owned)
}
