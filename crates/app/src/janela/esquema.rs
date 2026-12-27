//! O que a validação pede à janela: escolher um arquivo, abrir o schema e mostrar a lista.

use super::{Aba, Janela, arquivos::pasta_de};
use crate::{
    preferencias::{em_uso, identificador},
    validacao::{Criacao, Pedido, Validacao, abertos},
    violacoes::explicar_criacao,
};
use gpui_kit::{
    component::{WindowExt as _, notification::Notification},
    *,
};
use openjsoneditor_core::{
    analise::Trecho,
    arquivo, dialogo,
    esquema::{FalhaAoCriar, Origem, Resolvido},
};
use rust_i18n::t;

impl Janela {
    pub(super) fn atender_ao_esquema(
        &mut self,
        validacao: &Entity<Validacao>,
        pedido: &Pedido,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match pedido {
            Pedido::EscolherArquivo => self.escolher_esquema(validacao.clone(), window, cx),
            Pedido::AbrirEsquema(origem, trecho) => {
                self.abrir_esquema(validacao, origem.clone(), *trecho, window, cx);
            }
            Pedido::MostrarCriado(criacao, criado) => {
                self.mostrar_criado(*criacao, criado, window, cx);
            }
            Pedido::AlternarLista => {
                let Some(aba) = self.abas.iter().find(|aba| aba.validacao == *validacao) else {
                    return;
                };
                let lista = aba.violacoes.clone();
                if lista.read(cx).aberta() {
                    lista.update(cx, |lista, cx| lista.fechar(cx));
                } else {
                    lista.update(cx, |lista, cx| lista.abrir(window, cx));
                }
            }
        }
    }

    /// Abre em uma aba o Documento que o aplicativo criou, ou diz por que ele não foi criado.
    fn mostrar_criado(
        &mut self,
        criacao: Criacao,
        criado: &Result<Resolvido, FalhaAoCriar>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Resolvido { texto, remotas } = match criado {
            Ok(criado) => criado,
            Err(falha) => {
                let titulo = match criacao {
                    Criacao::Esquema => t!("criacao.nao_gerou"),
                    Criacao::SemReferencias => t!("criacao.nao_resolveu"),
                };
                let motivo = explicar_criacao(falha);
                return self.informar(titulo.into(), motivo.into(), window, cx);
            }
        };
        let aba = Aba::criada(texto.clone(), self.numero_livre(cx), window, cx);
        self.abas.push(aba);
        self.ativar(self.abas.len() - 1, window, cx);
        if *remotas > 0 {
            let aviso = match remotas {
                1 => t!("criacao.uma_remota"),
                _ => t!("criacao.remotas", quantas = remotas),
            };
            window.push_notification(Notification::warning(aviso), cx);
        }
    }

    fn escolher_esquema(
        &mut self,
        validacao: Entity<Validacao>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Um segundo diálogo ficaria por cima do primeiro.
        if self.escolhendo {
            return;
        }
        let Some(dono) = identificador(window) else { return };
        self.escolhendo = true;
        let perfil = self.perfil.clone();
        let do_documento = pasta_de(validacao.read(cx).documento().read(cx));
        let padrao = em_uso(cx).pasta_padrao.clone();
        let escolha = cx.background_spawn(async move {
            let pasta = perfil.pasta_inicial(do_documento, padrao);
            dialogo::escolher_arquivos(dono, pasta.as_deref())
        });
        cx.spawn_in(window, async move |janela, cx| {
            let caminhos = escolha.await;
            let _ = janela.update(cx, |janela, cx| {
                janela.escolhendo = false;
                if let Some(caminho) = caminhos.into_iter().next() {
                    validacao.update(cx, |validacao, cx| validacao.escolher_arquivo(caminho, cx));
                }
            });
        })
        .detach();
    }

    /// Mostra o schema em uma aba, com o trecho selecionado.
    fn abrir_esquema(
        &mut self,
        validacao: &Entity<Validacao>,
        origem: Origem,
        trecho: Option<Trecho>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let caminho = match origem {
            Origem::Arquivo(caminho) => caminho,
            Origem::Aba(_) => {
                let esquema =
                    abertos(cx).into_iter().find(|aberto| validacao.read(cx).usa(aberto, cx));
                if let Some(esquema) = esquema {
                    self.ativar_documento(&esquema, window, cx);
                    if let Some(trecho) = trecho {
                        esquema.update(cx, |esquema, cx| esquema.ir_ate(trecho, window, cx));
                    }
                }
                return;
            }
        };
        let abertura = self.abrindo(vec![caminho.clone()], window, cx);
        let identidade = cx.background_spawn(async move { arquivo::identidade(&caminho) });
        cx.spawn_in(window, async move |janela, cx| {
            abertura.await;
            let identidade = identidade.await;
            let Some(trecho) = trecho else { return };
            let _ = janela.update_in(cx, |janela, window, cx| {
                let documento = janela.documento().clone();
                let aberto = documento.read(cx).identidade();
                // Ele pode não ter aberto.
                if aberto.is_some_and(|aberto| arquivo::mesmo_caminho(aberto, &identidade)) {
                    documento.update(cx, |documento, cx| documento.ir_ate(trecho, window, cx));
                }
            });
        })
        .detach();
    }
}
