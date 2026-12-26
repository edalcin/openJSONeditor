//! O Documento e o seu arquivo: salvar, perceber que outro programa o mudou e recarregar.

use super::{Documento, TAMANHO_GRANDE};
use crate::perfil::{e_das_preferencias, pasta_de_recuperacao};
use gpui_kit::{component::input::Rope, *};
use openjsoneditor_core::{
    arquivo::{
        self, Codificacao, Conferencia, FalhaAoAbrir, FalhaAoGravar, Lido, Versao, mesmo_caminho,
    },
    conteudo::avancar,
    edicao::{Troca, diferenca},
};
use std::{path::PathBuf, sync::PoisonError};

/// O que se sabe do arquivo.
pub(super) struct Disco {
    /// O arquivo de onde o Texto veio, ou em que foi salvo. Ausente em um Documento novo.
    base: Option<Versao>,
    /// Como ele estava na última conferência. Ausente se não existe mais.
    visto: Option<Versao>,
    /// O usuário preferiu a versão dele à que está no disco.
    dispensado: bool,
    /// Gravações em andamento. Durante uma, a mudança no arquivo pode ser dela.
    gravando: usize,
    conferindo: bool,
    /// Pediram outra conferência durante a atual.
    de_novo: bool,
    /// A próxima mudança do Texto vem do disco.
    recarregando: bool,
}

impl Disco {
    pub(super) fn novo(base: Option<Versao>) -> Self {
        Self {
            base,
            visto: base,
            dispensado: false,
            gravando: 0,
            conferindo: false,
            de_novo: false,
            recarregando: false,
        }
    }

    pub(super) fn base(&self) -> Option<Versao> {
        self.base
    }

    /// Informa, uma só vez, que a mudança do Texto foi uma recarga.
    pub(super) fn recarregou(&mut self) -> bool {
        std::mem::take(&mut self.recarregando)
    }

    fn acompanhar(&mut self, versao: Versao) {
        self.base = Some(versao);
        self.visto = Some(versao);
        self.dispensado = false;
    }
}

/// O arquivo do Documento, comparado com o que o Texto tinha ao abrir ou salvar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoDisco {
    Igual,
    Ausente,
    /// Outro programa o mudou. `dispensado` se o usuário já decidiu manter a versão dele.
    Mudou {
        dispensado: bool,
    },
}

pub enum FalhaAoSalvar {
    /// Outro programa mudou o arquivo, e gravar apagaria o que ele fez.
    MudouNoDisco,
    Gravacao(FalhaAoGravar),
}

/// O que uma conferência do arquivo causou.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Conferido {
    Nada,
    Recarregado,
    /// O Texto ou o arquivo mudou durante a conferência.
    DeNovo,
}

/// Resultado de uma conferência, já comparado com o Texto.
enum Achado {
    Igual,
    Ausente,
    MesmoTexto(Versao, Codificacao),
    /// Sem a troca, se o arquivo é grande ou não pode virar Texto.
    Outro(Versao, Option<(Troca, Codificacao)>),
}

impl Achado {
    fn comparar(texto: &Rope, versao: Versao, lido: Lido) -> Self {
        match diferenca(&String::from(texto), &lido.texto) {
            None => Self::MesmoTexto(versao, lido.codificacao),
            Some(troca) => Self::Outro(versao, Some((troca, lido.codificacao))),
        }
    }
}

impl Documento {
    pub fn no_disco(&self) -> NoDisco {
        let Some(base) = self.disco.base.filter(|_| self.origem.arquivo.is_some()) else {
            return NoDisco::Igual;
        };
        match self.disco.visto {
            None => NoDisco::Ausente,
            Some(visto) if visto.mesmo_conteudo(&base) => NoDisco::Igual,
            Some(_) => NoDisco::Mudou { dispensado: self.disco.dispensado },
        }
    }

    /// Há uma gravação do arquivo em andamento.
    pub fn salvando(&self) -> bool {
        self.disco.gravando > 0
    }

    /// Fica com o Texto da aba, que passa a constar como alterado. Salvar ainda vai perguntar.
    pub fn manter(&mut self, cx: &mut Context<Self>) {
        self.disco.dispensado = true;
        cx.notify();
    }

    /// Grava a versão atual do Texto e, com a gravação confirmada, passa a usar o caminho.
    ///
    /// Sem `por_cima`, não grava no arquivo do Documento se outro programa o mudou.
    pub fn gravar(
        &mut self,
        (caminho, identidade): (PathBuf, PathBuf),
        por_cima: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), FalhaAoSalvar>> {
        let versao = self.versao;
        let texto = self.texto.read(cx).text().clone();
        let codificacao = self.origem.codificacao;
        let ultima = self.ultima_gravacao.clone();
        let do_documento = self.identidade().is_some_and(|atual| mesmo_caminho(atual, &identidade));
        let base = self.disco.base.filter(|_| do_documento && !por_cima);
        // Uma gravação que ainda não terminou também vai mudar o arquivo.
        let apos_outra = self.salvando();
        self.disco.gravando += 1;
        let gravacao = cx.background_spawn({
            let caminho = caminho.clone();
            async move {
                let bytes = arquivo::codificar(String::from(&texto), codificacao);
                let mut ultima = ultima.lock().unwrap_or_else(PoisonError::into_inner);
                // Uma gravação pedida depois pode ter passado na frente.
                if let Some((gravado, mais_nova, no_disco)) = &*ultima
                    && *gravado == caminho
                    && *mais_nova > versao
                {
                    return Ok(*no_disco);
                }
                if let Some(base) = base {
                    let anterior = ultima.as_ref().filter(|_| apos_outra);
                    let conhecidas: Vec<Versao> =
                        anterior.map(|(_, _, versao)| *versao).into_iter().chain([base]).collect();
                    if arquivo::mudou(&caminho, &conhecidas) {
                        return Err(FalhaAoSalvar::MudouNoDisco);
                    }
                }
                arquivo::gravar(&caminho, &bytes, &pasta_de_recuperacao())
                    .map_err(FalhaAoSalvar::Gravacao)?;
                let no_disco = Versao::gravada(&caminho, &bytes);
                *ultima = Some((caminho, versao, no_disco));
                Ok(no_disco)
            }
        });
        cx.spawn(async move |documento, cx| {
            let gravacao = gravacao.await;
            // Falha só se a aba já foi fechada.
            let _ = documento.update(cx, |documento, cx| {
                documento.disco.gravando -= 1;
                cx.notify();
                let Ok(no_disco) = gravacao else { return };
                documento.disco.acompanhar(no_disco);
                if documento.caminho() == Some(&*caminho) {
                    documento.versao_salva = documento.versao_salva.max(versao);
                } else {
                    documento.versao_salva = versao;
                    documento.origem.arquivo = Some((caminho, identidade));
                    documento.lembrar_ocultas = true;
                    // O Nó raiz mostra o nome do arquivo.
                    documento.pendente.dobras = documento.diagrama.is_some();
                    // Só o arquivo de preferências tem os Avisos dele.
                    documento.pendente.texto |=
                        documento.identidade().is_some_and(e_das_preferencias);
                    documento.trabalhar(cx);
                }
            });
            gravacao.map(|_| ())
        })
    }

    /// Compara o arquivo com o Texto. Sem alterações na aba, um arquivo que mudou é recarregado.
    ///
    /// Ausente se não há arquivo, ou se outra conferência ou uma gravação está em andamento.
    pub fn conferir(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Task<Conferido>> {
        let caminho = self.caminho()?.to_owned();
        if self.disco.conferindo {
            self.disco.de_novo = true;
            return None;
        }
        // A janela confere de novo quando a gravação termina.
        if self.salvando() {
            return None;
        }
        self.disco.conferindo = true;
        let (versao, visto) = (self.versao, self.disco.visto);
        let texto = self.texto.read(cx).text().clone();
        let achado = cx.background_spawn(async move {
            // Um Texto grande não é recarregado sozinho: não adianta ler o arquivo.
            let limite = if texto.len() > TAMANHO_GRANDE { 0 } else { TAMANHO_GRANDE as u64 };
            match arquivo::conferir(&caminho, visto.as_ref(), limite) {
                Conferencia::Igual | Conferencia::Inacessivel => Achado::Igual,
                Conferencia::Ausente => Achado::Ausente,
                Conferencia::Regravado(versao, None) => Achado::Outro(versao, None),
                Conferencia::Regravado(versao, Some(lido)) => {
                    Achado::comparar(&texto, versao, lido)
                }
            }
        });
        Some(cx.spawn_in(window, async move |documento, cx| {
            let achado = achado.await;
            let conferido = documento.update_in(cx, |documento, window, cx| {
                documento.disco.conferindo = false;
                let de_novo = std::mem::take(&mut documento.disco.de_novo);
                if documento.salvando() {
                    return Conferido::Nada;
                }
                if documento.disco.visto != visto {
                    return Conferido::DeNovo;
                }
                match documento.acompanhar_disco(achado, versao, window, cx) {
                    Conferido::Nada if de_novo => Conferido::DeNovo,
                    conferido => conferido,
                }
            });
            conferido.unwrap_or(Conferido::Nada)
        }))
    }

    fn acompanhar_disco(
        &mut self,
        achado: Achado,
        versao: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Conferido {
        let mudou_durante = self.versao != versao;
        match achado {
            Achado::Igual => return Conferido::Nada,
            Achado::Ausente => {
                self.disco.visto = None;
                self.disco.dispensado = false;
            }
            Achado::MesmoTexto(..) if mudou_durante => return Conferido::DeNovo,
            Achado::MesmoTexto(no_disco, codificacao) => {
                self.origem.codificacao = codificacao;
                self.versao_salva = self.versao;
                self.disco.acompanhar(no_disco);
            }
            Achado::Outro(no_disco, troca) => {
                let sem_alteracoes = self.versao == self.versao_salva;
                let volta_a_base = self.disco.base.is_some_and(|b| b.mesmo_conteudo(&no_disco));
                if let Some((troca, codificacao)) = troca
                    && sem_alteracoes
                    && !self.disco.dispensado
                    && !volta_a_base
                {
                    if mudou_durante {
                        return Conferido::DeNovo;
                    }
                    self.trocar_pelo_disco(troca, codificacao, no_disco, window, cx);
                    return Conferido::Recarregado;
                }
                let outra = self.disco.visto.is_none_or(|v| !v.mesmo_conteudo(&no_disco));
                self.disco.visto = Some(no_disco);
                // A decisão do usuário só vale para a versão que ele viu.
                self.disco.dispensado &= !outra;
            }
        }
        cx.notify();
        Conferido::Nada
    }

    /// Troca o Texto pelo do arquivo, com ou sem alterações, em um passo do desfazer.
    pub fn recarregar(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), FalhaAoAbrir>> {
        let Some(caminho) = self.caminho().map(ToOwned::to_owned) else {
            return Task::ready(Ok(()));
        };
        cx.spawn_in(window, async move |documento, cx| {
            loop {
                let Ok((versao, texto)) = documento.update(cx, |documento, cx| {
                    (documento.versao, documento.texto.read(cx).text().clone())
                }) else {
                    return Ok(());
                };
                let caminho = caminho.clone();
                let achado = cx.background_spawn(async move {
                    let (lido, versao) = arquivo::abrir(&caminho)?;
                    Ok(Achado::comparar(&texto, versao, lido))
                });
                let achado = achado.await?;
                let feito = documento.update_in(cx, |documento, window, cx| {
                    // A troca é para o Texto de antes.
                    if documento.versao != versao {
                        return false;
                    }
                    match achado {
                        Achado::Outro(no_disco, Some((troca, codificacao))) => {
                            documento.trocar_pelo_disco(troca, codificacao, no_disco, window, cx);
                        }
                        outro => {
                            documento.acompanhar_disco(outro, versao, window, cx);
                        }
                    }
                    true
                });
                if feito.unwrap_or(true) {
                    return Ok(());
                }
            }
        })
    }

    fn trocar_pelo_disco(
        &mut self,
        troca: Troca,
        codificacao: Codificacao,
        no_disco: Versao,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.origem.codificacao = codificacao;
        self.disco.acompanhar(no_disco);
        self.disco.recarregando = true;
        let mudanca = troca.mudanca();
        self.texto.update(cx, |texto, cx| {
            // O usuário continua onde estava.
            let (selecao, rolagem) = (texto.selected_range(), texto.scroll_offset());
            texto.set_selected_range(troca.trecho.clone(), cx);
            texto.replace(troca.novo, window, cx);
            let mudancas = [mudanca];
            let mover = |posicao| avancar(posicao, &mudancas).unwrap_or(troca.trecho.start);
            let selecao = mover(selecao.start)..mover(selecao.end);
            let selecao =
                if selecao.start <= selecao.end { selecao } else { selecao.end..selecao.end };
            let fim = texto.text().len();
            texto.set_selected_range(selecao.start.min(fim)..selecao.end.min(fim), cx);
            texto.set_scroll_offset(rolagem, cx);
        });
        cx.notify();
    }
}
