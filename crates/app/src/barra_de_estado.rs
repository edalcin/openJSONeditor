//! Barra de estado: o Erro ou os Avisos do Documento, com um botão que leva até eles, e a validação
//! com o schema.

use crate::{
    documento::Documento,
    validacao::{Criacao, Pedido, Situacao, Validacao, abertos},
    violacoes::{explicar_problema, nome_da_origem},
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        live_region::LiveRegion,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        status_bar::StatusBar,
        tooltip::Tooltip,
    },
    *,
};
use openjsoneditor_core::{
    analise::{Erro, TipoDeAviso, TipoDeErro},
    esquema::FalhaAoValidar,
};
use rust_i18n::t;

/// Quanto do nome do schema aparece, em caracteres.
const NOME_DO_ESQUEMA: usize = 24;

pub struct BarraDeEstado {
    documento: Entity<Documento>,
    validacao: Entity<Validacao>,
    _mudancas: [Subscription; 2],
}

impl BarraDeEstado {
    pub fn nova(
        documento: Entity<Documento>,
        validacao: Entity<Validacao>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mudancas = [
            cx.observe(&documento, |_, _, cx| cx.notify()),
            cx.observe(&validacao, |_, _, cx| cx.notify()),
        ];
        Self { documento, validacao, _mudancas: mudancas }
    }

    /// O Documento que está sendo criado a partir deste.
    fn criando(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let mensagem: SharedString = match self.validacao.read(cx).criando()? {
            Criacao::Esquema => t!("criacao.gerando"),
            Criacao::SemReferencias => t!("criacao.resolvendo"),
        }
        .into();
        let anuncio = LiveRegion::new("anuncio-da-criacao", mensagem.clone());
        Some(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .child(Icon::new(IconName::LoaderCircle).xsmall())
                .child(mensagem)
                .child(anuncio.absolute().size_0().overflow_hidden()),
        )
    }

    /// O resultado da validação. Ausente sem schema.
    fn indicador(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let tema = cx.theme();
        let icone = |icone, cor| Some(Icon::new(icone).text_color(cor));
        let discreto = |icone| Some(Icon::new(icone).text_color(tema.muted_foreground));
        let (icone, mensagem, dica, pedido): (_, SharedString, SharedString, _) =
            match self.validacao.read(cx).situacao(cx) {
                Situacao::SemEsquema => return None,
                Situacao::Remoto(url) => (
                    discreto(IconName::Info),
                    t!("esquema.remoto").into(),
                    t!("esquema.remoto_dica", url = url).into(),
                    None,
                ),
                Situacao::Desligada => (
                    discreto(IconName::Ban),
                    t!("esquema.desligada").into(),
                    t!("esquema.desligada_dica").into(),
                    None,
                ),
                Situacao::Problema(problema) => {
                    // A dica repete o problema, que pode não caber na barra.
                    let explicacao = explicar_problema(&problema);
                    let dica = t!("esquema.ir_ao_problema", problema = explicacao).into();
                    let pedido = Pedido::AbrirEsquema(problema.origem, problema.trecho);
                    let icone = icone(IconName::TriangleAlert, tema.warning);
                    (icone, explicacao.into(), dica, Some(pedido))
                }
                Situacao::Falha(FalhaAoValidar::Profundo) => (
                    icone(IconName::TriangleAlert, tema.warning),
                    t!("esquema.documento_profundo").into(),
                    t!("esquema.documento_profundo").into(),
                    None,
                ),
                Situacao::Falha(_) => (
                    icone(IconName::TriangleAlert, tema.warning),
                    t!("esquema.interno").into(),
                    t!("esquema.interno").into(),
                    None,
                ),
                Situacao::Pausada => (
                    discreto(IconName::Pause),
                    t!("esquema.pausada").into(),
                    t!("esquema.pausada_dica").into(),
                    Some(Pedido::AlternarLista),
                ),
                Situacao::Validando => (
                    discreto(IconName::LoaderCircle),
                    t!("esquema.validando").into(),
                    t!("esquema.validando").into(),
                    None,
                ),
                Situacao::Pronta { violacoes, mais, avisos } => {
                    let mut mensagem = match violacoes {
                        0 => t!("esquema.sem_violacoes"),
                        1 => t!("esquema.uma_violacao"),
                        _ if mais => t!("esquema.mais_violacoes", quantas = violacoes),
                        _ => t!("esquema.violacoes", quantas = violacoes),
                    }
                    .to_string();
                    match avisos {
                        0 => {}
                        1 => mensagem += &t!("esquema.e_um_aviso"),
                        _ => mensagem += &t!("esquema.e_avisos", quantos = avisos),
                    }
                    let icone = match (violacoes, avisos) {
                        (0, 0) => icone(IconName::CircleCheck, tema.success),
                        (0, _) => icone(IconName::TriangleAlert, tema.warning),
                        _ => icone(IconName::CircleX, tema.danger),
                    };
                    let dica = t!("esquema.mostrar_lista").into();
                    (icone, mensagem.into(), dica, Some(Pedido::AlternarLista))
                }
            };
        let anuncio = LiveRegion::new("anuncio-da-validacao", mensagem.clone());
        let anuncio = anuncio.absolute().size_0().overflow_hidden();
        let conteudo = match pedido {
            Some(pedido) => {
                let validacao = self.validacao.clone();
                let botao = Button::new("validacao")
                    .ghost()
                    .xsmall()
                    .icon(icone.unwrap_or_default())
                    .label(mensagem)
                    .tooltip(dica)
                    .on_click(move |_, _, cx| {
                        validacao.update(cx, |_, cx| cx.emit(pedido.clone()));
                    });
                botao.into_any_element()
            }
            None => div()
                .id("validacao")
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .children(icone.map(|icone| icone.xsmall()))
                .child(mensagem)
                .tooltip(move |window, cx| Tooltip::new(dica.clone()).build(window, cx))
                .into_any_element(),
        };
        Some(div().flex().min_w_0().child(conteudo).child(anuncio))
    }

    /// Escolhe o schema e liga ou desliga a validação.
    fn botao_do_esquema(&self, cx: &App) -> impl IntoElement + use<> {
        let validacao = self.validacao.clone();
        let nome: SharedString = match validacao.read(cx).origem(cx) {
            Some(origem) => {
                let nome = nome_da_origem(&origem);
                let mut curto: String = nome.chars().take(NOME_DO_ESQUEMA).collect();
                if curto.len() < nome.len() {
                    curto.push('…');
                }
                t!("esquema.em_uso", nome = curto).into()
            }
            None => t!("esquema.nome").into(),
        };
        Button::new("schema")
            .ghost()
            .xsmall()
            .label(nome)
            .tooltip(t!("esquema.escolher"))
            // Quem abre é o `dropdown_menu`. Isto só declara a ação ao leitor de tela.
            .on_click(|_, _, _| {})
            .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, cx| {
                menu_do_esquema(menu, &validacao, cx)
            })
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
        let barra = StatusBar::new()
            .h(px(28.))
            .children(self.criando(cx))
            .children(self.indicador(cx))
            .right(self.botao_do_esquema(cx));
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

/// Itens para escolher o schema do Documento e para criar outro a partir dele, na barra de estado e no menu principal.
pub fn menu_do_esquema(
    menu: PopupMenu,
    validacao: &Entity<Validacao>,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let atual = validacao.read(cx);
    let item = |nome: SharedString, acao: fn(&mut Validacao, &mut Context<Validacao>)| {
        let validacao = validacao.clone();
        PopupMenuItem::new(nome).on_click(move |_, _, cx| validacao.update(cx, acao))
    };
    let mut menu = menu
        .accessibility_label(t!("esquema.nome"))
        .item(item(t!("esquema.escolher_arquivo").into(), |_, cx| {
            cx.emit(Pedido::EscolherArquivo)
        }));
    let outros = abertos(cx).into_iter().filter(|aberto| aberto != atual.documento());
    let outros: Vec<_> = outros.collect();
    if !outros.is_empty() {
        menu = menu.separator().label(t!("esquema.usar_aba"));
    }
    for aberto in outros {
        let nome = aberto.read(cx).nome();
        let em_uso = atual.usa(&aberto, cx);
        let validacao = validacao.clone();
        menu = menu.item(PopupMenuItem::new(nome).checked(em_uso).on_click(move |_, _, cx| {
            validacao.update(cx, |validacao, cx| validacao.escolher_aba(&aberto, cx));
        }));
    }
    let origem = atual.origem(cx);
    let tem = origem.is_some();
    let abrir = {
        let validacao = validacao.clone();
        PopupMenuItem::new(t!("esquema.abrir")).disabled(!tem).on_click(move |_, _, cx| {
            if let Some(origem) = origem.clone() {
                validacao.update(cx, |_, cx| cx.emit(Pedido::AbrirEsquema(origem, None)));
            }
        })
    };
    let criar = |nome: SharedString, criacao| {
        let validacao = validacao.clone();
        PopupMenuItem::new(nome).disabled(!atual.pode_criar(cx)).on_click(move |_, _, cx| {
            validacao.update(cx, |validacao, cx| validacao.criar(criacao, cx));
        })
    };
    let gerar = criar(t!("criacao.gerar").into(), Criacao::Esquema);
    let resolver = criar(t!("criacao.resolver").into(), Criacao::SemReferencias);
    let alternar = item(t!("esquema.validar").into(), |validacao, cx| {
        validacao.ligar(validacao.desligada(), cx);
    });
    menu.separator()
        .item(alternar.checked(!atual.desligada()))
        .item(abrir)
        .item(
            item(t!("esquema.remover").into(), Validacao::desassociar).disabled(!atual.associada()),
        )
        .separator()
        .item(gerar)
        .item(resolver)
}

pub fn motivo_do_erro(tipo: TipoDeErro) -> SharedString {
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
