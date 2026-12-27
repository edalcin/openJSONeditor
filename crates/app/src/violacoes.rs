//! As Violações explicadas no idioma da interface, e a lista delas.

use crate::{
    barra_de_estado::motivo_do_erro,
    documento::Documento,
    janela::{motivo_de_nao_abrir, nome_de},
    validacao::{Pedido, Validacao},
    visoes::Visoes,
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        scroll::Scrollbar,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    arquivo::{FalhaAoAbrir, Motivo},
    arvore::alvo_do_item,
    esquema::{
        FalhaAoCriar, MotivoDoProblema, Origem, Problema, Regra, TipoDeAvisoDoEsquema, TipoPedido,
        Violacao,
    },
};
use rust_i18n::t;
use std::ops::Range;

const ALTURA: Pixels = px(170.);
const ALTURA_DA_LINHA: Pixels = px(26.);

fn tipo_pedido(tipo: TipoPedido) -> String {
    match tipo {
        TipoPedido::Objeto => t!("tipo.objeto"),
        TipoPedido::Array => t!("tipo.array"),
        TipoPedido::Texto => t!("tipo.texto"),
        TipoPedido::Numero => t!("tipo.numero"),
        TipoPedido::Inteiro => t!("violacao.inteiro"),
        TipoPedido::Booleano => t!("tipo.booleano"),
        TipoPedido::Nulo => t!("tipo.nulo"),
    }
    .into()
}

/// O que o valor precisa cumprir.
pub fn explicar(regra: &Regra) -> String {
    match regra {
        Regra::Tipo(tipos) => {
            let tipos: Vec<_> = tipos.iter().map(|&tipo| tipo_pedido(tipo)).collect();
            t!("violacao.tipo", tipos = tipos.join(&t!("violacao.ou")))
        }
        Regra::Obrigatorio(chave) => t!("violacao.obrigatorio", chave = chave),
        Regra::ChaveNaoAceita => t!("violacao.chave_nao_aceita"),
        Regra::NomeDaChave { regra, .. } => {
            t!("violacao.nome_da_chave", regra = explicar(regra))
        }
        Regra::ItemNaoAceito => t!("violacao.item_nao_aceito"),
        Regra::ItensDemais(maximo) => t!("violacao.itens_demais", maximo = maximo),
        Regra::Opcoes { opcoes, mais } => {
            let mais = if *mais { ", …" } else { "" };
            t!("violacao.opcoes", opcoes = opcoes.join(", ") + mais)
        }
        Regra::Constante(valor) => t!("violacao.constante", valor = valor),
        Regra::Minimo(limite) => t!("violacao.minimo", limite = limite),
        Regra::Maximo(limite) => t!("violacao.maximo", limite = limite),
        Regra::MaiorQue(limite) => t!("violacao.maior_que", limite = limite),
        Regra::MenorQue(limite) => t!("violacao.menor_que", limite = limite),
        Regra::MultiploDe(valor) => t!("violacao.multiplo_de", valor = valor),
        Regra::MinimoDeCaracteres(limite) => t!("violacao.minimo_de_caracteres", limite = limite),
        Regra::MaximoDeCaracteres(limite) => t!("violacao.maximo_de_caracteres", limite = limite),
        Regra::MinimoDeItens(limite) => t!("violacao.minimo_de_itens", limite = limite),
        Regra::MaximoDeItens(limite) => t!("violacao.maximo_de_itens", limite = limite),
        Regra::MinimoDeChaves(limite) => t!("violacao.minimo_de_chaves", limite = limite),
        Regra::MaximoDeChaves(limite) => t!("violacao.maximo_de_chaves", limite = limite),
        Regra::MinimoDeCorrespondentes(limite) => {
            t!("violacao.minimo_de_correspondentes", limite = limite)
        }
        Regra::MaximoDeCorrespondentes(limite) => {
            t!("violacao.maximo_de_correspondentes", limite = limite)
        }
        Regra::ItensRepetidos => t!("violacao.itens_repetidos"),
        Regra::Formato(formato) => t!("violacao.formato", formato = formato),
        Regra::Padrao(padrao) => t!("violacao.padrao", padrao = padrao),
        Regra::PadraoComplexo => t!("violacao.padrao_complexo"),
        Regra::Conteudo(formato) => t!("violacao.conteudo", formato = formato),
        Regra::NenhumaAlternativa => t!("violacao.nenhuma_alternativa"),
        Regra::MaisDeUmaAlternativa => t!("violacao.mais_de_uma_alternativa"),
        Regra::Excluido => t!("violacao.excluido"),
        Regra::Proibido => t!("violacao.proibido"),
        Regra::Outra(mensagem) => t!("violacao.outra", mensagem = mensagem),
    }
    .into()
}

/// A explicação para a dica do editor, que a lê como Markdown.
pub fn em_markdown(regra: &Regra) -> String {
    let mut escrita = String::new();
    for letra in explicar(regra).chars() {
        if letra.is_ascii_punctuation() {
            escrita.push('\\');
        }
        escrita.push(letra);
    }
    escrita
}

/// Todas as explicações de um item, para o leitor de tela.
pub fn explicar_todas(violacoes: &[Violacao]) -> String {
    violacoes.iter().map(|violacao| explicar(&violacao.regra)).collect::<Vec<_>>().join(" ")
}

pub fn nome_da_origem(origem: &Origem) -> String {
    match origem {
        Origem::Arquivo(caminho) => nome_de(caminho),
        Origem::Aba(numero) => t!("documento.sem_titulo", numero = numero).into(),
    }
}

/// Por que o schema não pode ser usado.
pub fn explicar_problema(problema: &Problema) -> String {
    let motivo: String = match &problema.motivo {
        MotivoDoProblema::Acesso(FalhaAoAbrir::Acesso(Motivo::NaoEncontrado))
            if matches!(problema.origem, Origem::Aba(_)) =>
        {
            t!("esquema.aba_fechada").into()
        }
        MotivoDoProblema::Acesso(falha) => motivo_de_nao_abrir(*falha).to_string(),
        MotivoDoProblema::Erro(erro) => motivo_do_erro(erro.tipo).to_string(),
        MotivoDoProblema::Vazio => t!("esquema.vazio").into(),
        MotivoDoProblema::Profundo => t!("esquema.profundo").into(),
        MotivoDoProblema::Invalido(regra) => t!("esquema.invalido", regra = explicar(regra)).into(),
        MotivoDoProblema::ReferenciaInvalida(referencia) => {
            t!("esquema.referencia_invalida", referencia = referencia).into()
        }
        MotivoDoProblema::ReferenciaInacessivel(referencia, falha) => t!(
            "esquema.referencia_inacessivel",
            referencia = referencia,
            motivo = motivo_de_nao_abrir(*falha)
        )
        .into(),
        MotivoDoProblema::ReferenciaSemPasta(referencia) => {
            t!("esquema.referencia_sem_pasta", referencia = referencia).into()
        }
        MotivoDoProblema::ReferenciaSemAlvo(referencia) => {
            t!("esquema.referencia_sem_alvo", referencia = referencia).into()
        }
        MotivoDoProblema::Interno => t!("esquema.interno").into(),
    };
    t!("esquema.problema", nome = nome_da_origem(&problema.origem), motivo = motivo).into()
}

/// Por que um Documento novo não foi criado.
pub fn explicar_criacao(falha: &FalhaAoCriar) -> String {
    match falha {
        FalhaAoCriar::Grande => t!("criacao.grande"),
        FalhaAoCriar::Profundo => t!("criacao.profundo"),
        FalhaAoCriar::SemReferencia => t!("criacao.sem_referencia"),
        FalhaAoCriar::Problema(problema) => return explicar_problema(problema),
        FalhaAoCriar::Cancelada | FalhaAoCriar::Interna => t!("criacao.interna"),
    }
    .into()
}

fn explicar_aviso(tipo: &TipoDeAvisoDoEsquema) -> String {
    match tipo {
        TipoDeAvisoDoEsquema::ReferenciaRemota(url) => t!("esquema.referencia_remota", url = url),
        TipoDeAvisoDoEsquema::VersaoDesconhecida(url) => {
            t!("esquema.versao_desconhecida", url = url)
        }
    }
    .into()
}

/// Painel com os Avisos do schema e as Violações do Documento.
pub struct ListaDeViolacoes {
    documento: Entity<Documento>,
    validacao: Entity<Validacao>,
    visoes: Entity<Visoes>,
    aberta: bool,
    foco: FocusHandle,
    /// Linha escolhida com as setas ou o mouse.
    atual: Option<usize>,
    rolagem: UniformListScrollHandle,
    _mudancas: [Subscription; 2],
}

impl ListaDeViolacoes {
    pub fn nova(
        documento: Entity<Documento>,
        validacao: Entity<Validacao>,
        visoes: Entity<Visoes>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mudancas = [
            cx.observe(&documento, |lista, _, cx| lista.acompanhar(cx)),
            cx.observe(&validacao, |lista, _, cx| lista.acompanhar(cx)),
        ];
        Self {
            documento,
            validacao,
            visoes,
            aberta: false,
            foco: cx.focus_handle().tab_stop(true),
            atual: None,
            rolagem: UniformListScrollHandle::new(),
            _mudancas: mudancas,
        }
    }

    pub fn aberta(&self) -> bool {
        self.aberta
    }

    pub fn abrir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.aberta = true;
        self.focar(window, cx);
        cx.notify();
    }

    pub fn fechar(&mut self, cx: &mut Context<Self>) {
        self.aberta = false;
        self.atual = None;
        cx.notify();
    }

    pub fn focar(&self, window: &mut Window, cx: &mut App) {
        self.foco.focus(window, cx);
    }

    fn acompanhar(&mut self, cx: &mut Context<Self>) {
        if self.aberta {
            let linhas = self.linhas(cx);
            self.atual = self.atual.filter(|&atual| atual < linhas);
            cx.notify();
        }
    }

    fn avisos(&self, cx: &App) -> usize {
        self.validacao.read(cx).esquema().map_or(0, |esquema| esquema.avisos().len())
    }

    /// Os Avisos vêm primeiro.
    fn linhas(&self, cx: &App) -> usize {
        let violacoes = self.documento.read(cx).violacoes();
        self.avisos(cx) + violacoes.map_or(0, |violacoes| violacoes.lista().len())
    }

    /// Leva ao lugar da linha, sem tirar o foco da lista. O de um Aviso é no schema.
    fn ir(&mut self, linha: usize, cx: &mut Context<Self>) {
        self.atual = Some(linha);
        self.rolagem.scroll_to_item(linha, ScrollStrategy::Nearest);
        cx.notify();
        let avisos = self.avisos(cx);
        let Some(posicao) = linha.checked_sub(avisos) else { return };
        let documento = self.documento.read(cx);
        let (Some(conteudo), Some(violacoes)) = (documento.valido(), documento.violacoes()) else {
            return;
        };
        let Some(violacao) = violacoes.lista().get(posicao) else { return };
        if documento.diagrama().is_some() {
            let alvo = alvo_do_item(conteudo, violacao.item);
            self.visoes.update(cx, |visoes, cx| visoes.selecionar(alvo, cx));
        } else if let Some(trecho) = documento.no_texto(violacao.trecho(conteudo)) {
            let texto = documento.texto().clone();
            texto.update(cx, |texto, cx| texto.set_selected_range(trecho, cx));
        }
    }

    /// Abre o schema no lugar do Aviso.
    fn abrir_aviso(&self, linha: usize, cx: &mut Context<Self>) {
        let aviso = self.validacao.read(cx).esquema();
        let aviso = aviso.and_then(|esquema| esquema.avisos().get(linha)).cloned();
        if let Some(aviso) = aviso {
            self.validacao.update(cx, |_, cx| {
                cx.emit(Pedido::AbrirEsquema(aviso.origem, aviso.trecho));
            });
        }
    }

    fn teclar(&mut self, tecla: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.foco.is_focused(window) || tecla.keystroke.modifiers.modified() {
            return;
        }
        let ultima = self.linhas(cx).checked_sub(1);
        match (tecla.keystroke.key.as_str(), ultima) {
            ("down", Some(ultima)) => {
                self.ir(self.atual.map_or(0, |atual| (atual + 1).min(ultima)), cx);
            }
            ("up", Some(ultima)) => {
                self.ir(self.atual.map_or(ultima, |atual| atual.saturating_sub(1)), cx);
            }
            ("home", Some(_)) => self.ir(0, cx),
            ("end", Some(ultima)) => self.ir(ultima, cx),
            ("enter", Some(_)) => match self.atual {
                Some(atual) if atual < self.avisos(cx) => self.abrir_aviso(atual, cx),
                Some(_) => self.ir_ao_painel(window, cx),
                None => self.ir(0, cx),
            },
            ("escape", _) => self.fechar_e_voltar(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Leva o foco a onde a Violação está selecionada.
    fn ir_ao_painel(&self, window: &mut Window, cx: &mut Context<Self>) {
        let documento = self.documento.read(cx);
        if documento.diagrama().is_some() {
            self.visoes.read(cx).foco().clone().focus(window, cx);
        } else {
            documento.texto().focus_handle(cx).focus(window, cx);
        }
    }

    fn fechar_e_voltar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fechar(cx);
        self.ir_ao_painel(window, cx);
        self.validacao.update(cx, |_, cx| cx.notify());
    }

    fn linha(&self, linha: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let tema = cx.theme();
        let avisos = self.avisos(cx);
        let atual = self.atual == Some(linha);
        let (icone, onde, explicacao) = if linha < avisos {
            let aviso = &self.validacao.read(cx).esquema()?.avisos()[linha];
            let icone = Icon::new(IconName::TriangleAlert).text_color(tema.warning);
            (icone, nome_da_origem(&aviso.origem), explicar_aviso(&aviso.tipo))
        } else {
            let documento = self.documento.read(cx);
            let conteudo = documento.valido()?;
            let violacao = documento.violacoes()?.lista().get(linha - avisos)?;
            let caminho = conteudo.caminho_legivel(violacao.item);
            let onde = match documento.no_texto(violacao.trecho(conteudo)) {
                Some(trecho) => {
                    let linha = documento.linha_em(trecho.start, cx);
                    t!("violacao.lugar", linha = linha, caminho = caminho).into()
                }
                None => caminho,
            };
            let icone = Icon::new(IconName::CircleX).text_color(tema.danger);
            (icone, onde, explicar(&violacao.regra))
        };
        let e_aviso = linha < avisos;
        Some(
            div()
                .id(("violacao", linha))
                .role(Role::ListBoxOption)
                .aria_label(format!("{onde}. {explicacao}"))
                .aria_selected(atual)
                .when(atual, |linha| linha.aria_active_descendant().bg(tema.selection))
                .h(ALTURA_DA_LINHA)
                .w_full()
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .cursor_pointer()
                .hover(|linha| linha.bg(tema.accent))
                .child(icone.small())
                .child(div().flex_none().max_w(relative(0.5)).truncate().child(onde))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(tema.muted_foreground)
                        .child(explicacao),
                )
                .on_click(cx.listener(move |lista, _, window, cx| {
                    lista.focar(window, cx);
                    lista.ir(linha, cx);
                    if e_aviso {
                        lista.abrir_aviso(linha, cx);
                    }
                }))
                .into_any_element(),
        )
    }
}

impl Render for ListaDeViolacoes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.theme();
        let linhas = self.linhas(cx);
        let nome_de_fechar: SharedString = t!("violacao.fechar_lista").into();
        let fechar = Button::new("fechar-violacoes")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::Close))
            .accessibility_label(nome_de_fechar.clone())
            .tooltip(nome_de_fechar)
            .on_click(cx.listener(|lista, _, window, cx| lista.fechar_e_voltar(window, cx)));
        let corpo = if linhas > 0 {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list(
                        "linhas-das-violacoes",
                        linhas,
                        cx.processor(|lista, visiveis: Range<usize>, _, cx| {
                            let linhas = visiveis.filter_map(|linha| lista.linha(linha, cx));
                            linhas.collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&self.rolagem)
                    .size_full(),
                )
                .child(Scrollbar::vertical(&self.rolagem))
        } else {
            div()
                .flex_1()
                .px_3()
                .text_sm()
                .text_color(tema.muted_foreground)
                .child(t!("violacao.lista_vazia").to_string())
        };
        div()
            .id("lista-de-violacoes")
            .role(Role::ListBox)
            .aria_label(t!("violacao.lista"))
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::teclar))
            .h(ALTURA)
            .w_full()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(tema.border)
            .bg(tema.background)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .px_3()
                    .py_1()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("violacao.lista").to_string()),
                    )
                    .child(fechar),
            )
            .child(corpo)
    }
}
