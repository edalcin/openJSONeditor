//! Barra de estado: o Erro ou os Avisos do Documento, com um botão que leva até eles.

use crate::documento::Documento;
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        live_region::LiveRegion,
        status_bar::StatusBar,
    },
    *,
};
use openjsoneditor_core::analise::{Erro, TipoDeAviso, TipoDeErro};
use rust_i18n::t;

pub struct BarraDeEstado {
    documento: Entity<Documento>,
    _mudancas: Subscription,
}

impl BarraDeEstado {
    pub fn nova(documento: Entity<Documento>, cx: &mut Context<Self>) -> Self {
        let mudancas = cx.observe(&documento, |_, _, cx| cx.notify());
        Self { documento, _mudancas: mudancas }
    }

    fn botao_do_erro(&self, mensagem: SharedString, erro: Erro, cx: &App) -> AnyElement {
        let documento = self.documento.clone();
        Button::new("erro")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::CircleX).text_color(cx.theme().danger))
            .label(mensagem)
            .tooltip(t!("estado.ir_ate_erro"))
            .on_click(move |_, window, cx| {
                documento.update(cx, |documento, cx| documento.ir_ate(erro.trecho, window, cx));
            })
            .into_any_element()
    }

    fn botao_de_corrigir(&self) -> impl IntoElement + use<> {
        let documento = self.documento.clone();
        Button::new("corrigir")
            .outline()
            .xsmall()
            .label(t!("estado.corrigir"))
            .tooltip(t!("estado.corrigir_atalho"))
            .on_click(move |_, window, cx| {
                documento.update(cx, |documento, cx| documento.corrigir(window, cx));
            })
    }

    fn botao_do_aviso(&self, mensagem: SharedString, cx: &App) -> AnyElement {
        let documento = self.documento.clone();
        Button::new("aviso")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning))
            .label(mensagem)
            .tooltip(t!("estado.ir_ate_aviso"))
            .on_click(move |_, window, cx| {
                documento.update(cx, |documento, cx| documento.ir_ao_aviso(window, cx));
            })
            .into_any_element()
    }
}

impl Render for BarraDeEstado {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let documento = self.documento.read(cx);
        let (mensagem, conteudo): (SharedString, _) = match documento.analise() {
            None => (t!("estado.analisando").into(), None),
            Some(Err(erro)) => {
                let linha = documento.linha(erro.trecho, cx);
                let motivo = motivo_do_erro(erro.tipo);
                let mensagem: SharedString =
                    t!("estado.erro", linha = linha, motivo = motivo).into();
                (mensagem.clone(), Some(self.botao_do_erro(mensagem, *erro, cx)))
            }
            Some(Ok(conteudo)) => match conteudo.estrutura().avisos() {
                [] if conteudo.estrutura().raiz().is_none() => (t!("estado.vazio").into(), None),
                [] => (t!("estado.valido").into(), None),
                avisos => {
                    let atual = documento.aviso_atual();
                    let aviso = avisos[atual];
                    let linha = documento.linha(aviso.trecho, cx);
                    let motivo = motivo_do_aviso(aviso.tipo);
                    let mensagem: SharedString = if avisos.len() == 1 {
                        t!("estado.aviso", linha = linha, motivo = motivo).into()
                    } else {
                        t!(
                            "estado.aviso_de_varios",
                            atual = atual + 1,
                            total = avisos.len(),
                            linha = linha,
                            motivo = motivo
                        )
                        .into()
                    };
                    (mensagem.clone(), Some(self.botao_do_aviso(mensagem, cx)))
                }
            },
        };
        // O botão não anuncia as próprias mudanças. A região as anuncia, sem aparecer.
        let anuncio = LiveRegion::new("anuncio", mensagem.clone());
        let barra = StatusBar::new().h(px(28.));
        match conteudo {
            Some(botao) => {
                let com_correcao = documento.erro().is_some_and(|erro| erro.correcao.is_some());
                let barra = barra.left(botao);
                let barra = if com_correcao { barra.left(self.botao_de_corrigir()) } else { barra };
                barra.left(anuncio.absolute().size_0().overflow_hidden())
            }
            None => barra.left(anuncio.px_2()),
        }
    }
}

fn motivo_do_erro(tipo: TipoDeErro) -> SharedString {
    match tipo {
        TipoDeErro::FaltaValor => t!("erro.falta_valor"),
        TipoDeErro::FaltaChave => t!("erro.falta_chave"),
        TipoDeErro::FaltaDoisPontos => t!("erro.falta_dois_pontos"),
        TipoDeErro::FaltaVirgula => t!("erro.falta_virgula"),
        TipoDeErro::ObjetoAberto => t!("erro.objeto_aberto"),
        TipoDeErro::ArrayAberto => t!("erro.array_aberto"),
        TipoDeErro::TextoAberto => t!("erro.texto_aberto"),
        TipoDeErro::ComentarioAberto => t!("erro.comentario_aberto"),
        TipoDeErro::CaractereDeControle => t!("erro.caractere_de_controle"),
        TipoDeErro::EscapeInvalido => t!("erro.escape_invalido"),
        TipoDeErro::NumeroInvalido => t!("erro.numero_invalido"),
        TipoDeErro::PalavraInvalida => t!("erro.palavra_invalida"),
        TipoDeErro::ConteudoExtra => t!("erro.conteudo_extra"),
        TipoDeErro::GrandeDemais => t!("erro.grande_demais"),
    }
    .into()
}

fn motivo_do_aviso(tipo: TipoDeAviso) -> SharedString {
    match tipo {
        TipoDeAviso::NaoEstrito => t!("aviso.nao_estrito"),
        TipoDeAviso::ChaveDuplicada => t!("aviso.chave_duplicada"),
        TipoDeAviso::NumeroSemPrecisao => t!("aviso.numero_sem_precisao"),
        TipoDeAviso::MuitoProfundo => t!("aviso.muito_profundo"),
        TipoDeAviso::PreferenciaInvalida => t!("aviso.preferencia_invalida"),
        TipoDeAviso::PreferenciaDesconhecida => t!("aviso.preferencia_desconhecida"),
    }
    .into()
}
