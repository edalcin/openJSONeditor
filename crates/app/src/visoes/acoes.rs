//! Ações sobre a Seleção: a barra junto dela, o menu do botão direito, trocar tipo, mover, copiar e
//! apagar.

use super::{
    Alternar, Apagar, BOTOES, Copiar, DescerCampo, EditarChave, EnquadrarTudo, Entrar, Inserir,
    SubirCampo, Visao, Visoes, ZoomPadrao,
    arvore::vizinho_na_arvore,
    diagrama::Revelar,
    edicao::{Novidade, Onde, motivo},
};
use gpui_kit::{
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::Undo,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        notification::Notification,
    },
    prelude::FluentBuilder as _,
    *,
};
use openjsoneditor_core::{
    analise::Tipo,
    arvore::alvo_do_item,
    conteudo::Conteudo,
    edicao::{self, Insercao, Perda, Recusa},
    layout::{ALTURA_DO_CABECALHO, Diagrama, Retangulo},
    projecao::Linha,
    selecao::Alvo,
};
use rust_i18n::t;

const TIPOS: [Tipo; 6] =
    [Tipo::Texto, Tipo::Numero, Tipo::Booleano, Tipo::Nulo, Tipo::Objeto, Tipo::Array];

/// Maior largura da barra sem os botões de chave e de valor, e a de cada um deles, em pixels da
/// tela. Só decidem onde ela cabe.
const LARGURA_DA_BARRA: f64 = 205.;
const LARGURA_DE_BOTAO: f64 = 52.;
const ALTURA_DA_BARRA: f64 = 34.;
const FOLGA_DA_BARRA: f64 = 6.;
/// Quanto de um valor perdido aparece no aviso, em caracteres.
const PERDIDO_MOSTRADO: usize = 40;

/// Identifica o aviso do que uma edição tirou do Documento. Só o último fica na tela.
struct AvisoDePerda;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sentido {
    Cima,
    Baixo,
}

/// O que se copia da Seleção.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OQue {
    /// O valor como está escrito no Texto.
    Json,
    /// O valor sem aspas nem escapes.
    Valor,
    Chave,
    Caminho,
}

/// O menu aberto e o ponto da janela em que ele aparece.
pub(super) struct Menu {
    conteudo: Entity<PopupMenu>,
    /// A Visão em que ele foi aberto.
    visao: Visao,
    posicao: Point<Pixels>,
    _fechado: Subscription,
}

/// O que se pode fazer com a Seleção, sem contar o bloqueio por Erro.
#[derive(Default)]
struct Possiveis {
    chave: bool,
    valor: bool,
    /// Tipo atual do item, que pode ser trocado.
    tipo: Option<Tipo>,
    /// Se o Campo está recolhido. Ausente se nada parte dele.
    recolhido: Option<bool>,
    lote: bool,
    /// Inserir antes e depois do Campo.
    ao_lado: bool,
    dentro: bool,
    sobe: bool,
    desce: bool,
    apaga: bool,
}

impl Visoes {
    fn possiveis(&self, cx: &App) -> Possiveis {
        let apaga = self.a_apagar(cx).is_some();
        let Some((diagrama, alvo)) = self.alvo(cx) else {
            return Possiveis { apaga, ..Possiveis::default() };
        };
        let (item, projecao) = (alvo.item(), diagrama.projecao());
        let conteudo = projecao.conteudo();
        let tipo = Some(conteudo.item(item).tipo);
        let cabe = |onde| self.lugar_do_novo(&diagrama, alvo, onde).is_some();
        let dentro = cabe(Onde::Dentro);
        match alvo {
            Alvo::Mais(_) => Possiveis { lote: true, ..Possiveis::default() },
            Alvo::Ocultos(_) => Possiveis::default(),
            _ if self.em_uso() == Visao::Tabela => Possiveis {
                valor: match self.celula_ausente(cx) {
                    Some((_, coluna)) => coluna.criavel,
                    None => conteudo.valor_editavel(item).is_some(),
                },
                tipo,
                ao_lado: true,
                sobe: self.vizinho(&diagrama, item, Sentido::Cima).is_some(),
                desce: self.vizinho(&diagrama, item, Sentido::Baixo).is_some(),
                apaga,
                ..Possiveis::default()
            },
            Alvo::No(_) => Possiveis { tipo, dentro, apaga, ..Possiveis::default() },
            Alvo::Campo(_) => Possiveis {
                chave: conteudo.chave_editavel(item).is_some(),
                valor: conteudo.valor_editavel(item).is_some(),
                tipo,
                recolhido: match self.em_uso() {
                    Visao::Tabela => None,
                    Visao::Arvore => self.arvore.recolhido(item),
                    Visao::Diagrama => projecao.campo_do_item(item).and_then(|(no, campo)| {
                        diagrama.botao(no, campo)?;
                        Some(projecao.campos()[campo].recolhido)
                    }),
                },
                lote: false,
                ao_lado: cabe(Onde::Depois),
                dentro,
                sobe: self.vizinho(&diagrama, item, Sentido::Cima).is_some(),
                desce: self.vizinho(&diagrama, item, Sentido::Baixo).is_some(),
                apaga,
            },
        }
    }

    /// Os itens que apagar tiraria. Ausente se não há nenhum, ou se um deles é o valor do topo.
    fn a_apagar(&self, cx: &App) -> Option<Vec<usize>> {
        let documento = self.documento.read(cx);
        let projecao = documento.diagrama()?.projecao();
        let conteudo = projecao.conteudo();
        let visao = self.em_uso();
        if visao == Visao::Tabela {
            // Uma chave ausente não é o objeto dela, e o que não se vê não é apagado.
            let mostrada = |alvo: &Alvo| self.tabela.mostra(alvo.item());
            if self.celula_ausente(cx).is_some() || !documento.selecao().iter().all(mostrada) {
                return None;
            }
        }
        // No Diagrama, a linha "mais" não é o objeto ou array que ela continua, e o que está oculto
        // não se vê. As outras mostram tudo.
        let itens = documento.selecao().iter().filter_map(|alvo| match alvo.visivel(projecao) {
            _ if visao != Visao::Diagrama => Some(alvo.item()),
            Alvo::No(item) | Alvo::Campo(item) => Some(item),
            Alvo::Mais(_) | Alvo::Ocultos(_) => None,
        });
        let itens: Vec<usize> = itens.collect();
        let itens = edicao::mais_externos(conteudo, &itens);
        (!itens.is_empty() && conteudo.estrutura().raiz() != itens.first().copied())
            .then_some(itens)
    }

    /// Apaga a Seleção, diz o que saiu e oferece desfazer.
    pub(super) fn apagar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let documento = self.documento.read(cx);
        if documento.erro().is_some() {
            return;
        }
        let Some(diagrama) = documento.diagrama().cloned() else { return };
        let Some(itens) = self.a_apagar(cx) else { return };
        // Para continuar pelo teclado, a Seleção passa ao Campo vizinho ou, sem outro, ao pai.
        let seguinte = self.alvo(cx).and_then(|(diagrama, alvo)| {
            let ao_lado = |item| {
                self.vizinho(&diagrama, item, Sentido::Baixo)
                    .or_else(|| self.vizinho(&diagrama, item, Sentido::Cima))
            };
            let pai = || {
                let pai = diagrama.projecao().conteudo().estrutura().pai(alvo.item())?;
                Some(Alvo::No(pai))
            };
            match alvo {
                Alvo::Campo(item) => ao_lado(item)
                    .map(|vizinho| alvo_do_item(diagrama.projecao().conteudo(), vizinho))
                    .or_else(pai),
                _ => pai(),
            }
        });
        // Na Tabela, a célula de um Campo apagado continua no lugar, sem a chave.
        let da_celula = self.alvo(cx).map(|(_, alvo)| alvo.item()).filter(|&item| {
            self.em_uso() == Visao::Tabela && self.tabela.objeto_do_item(item) != Some(item)
        });
        let seguinte = match da_celula.and_then(|item| self.tabela.objeto_do_item(item)) {
            Some(objeto) => Some(alvo_do_item(diagrama.projecao().conteudo(), objeto)),
            None => seguinte,
        };
        let saiu = o_que_saiu(&diagrama, &itens);
        let resultado = self.documento.update(cx, |documento, cx| {
            let calcular = |conteudo: &Conteudo| {
                edicao::apagar_varios(conteudo, &itens).ok_or(Recusa::NaoSeAplica)
            };
            documento.editar(calcular, window, cx)?;
            documento.selecionar_depois(seguinte);
            Ok(())
        });
        match resultado {
            Ok(()) => {
                if let Some(item) = da_celula {
                    self.deixar_ausente(item);
                }
                self.a_revelar = Some(Revelar::Selecao);
                self.avisar_perda(saiu, window, cx);
            }
            Err(falha) => window.push_notification(Notification::warning(motivo(falha)), cx),
        }
    }

    /// O que mover leva: o próprio item ou, na Tabela, a linha dele.
    fn a_mover(&self, item: usize) -> usize {
        let da_tabela = self.em_uso() == Visao::Tabela;
        da_tabela.then(|| self.tabela.objeto_do_item(item)).flatten().unwrap_or(item)
    }

    /// O item com que o dado troca de lugar.
    fn vizinho(&self, diagrama: &Diagrama, item: usize, sentido: Sentido) -> Option<usize> {
        match self.em_uso() {
            Visao::Diagrama => vizinho_no_diagrama(diagrama, item, sentido),
            Visao::Arvore | Visao::Tabela => {
                let item = self.a_mover(item);
                vizinho_na_arvore(diagrama.projecao().conteudo(), item, sentido)
            }
        }
    }

    /// Troca o Campo selecionado de lugar com o vizinho do mesmo Nó. No Diagrama, os ocultos ficam
    /// onde estão.
    pub(super) fn mover_campo(
        &mut self,
        sentido: Sentido,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let documento = self.documento.read(cx);
        if documento.erro().is_some() {
            return;
        }
        if !documento.mudancas().is_empty() {
            self.a_mover = Some(sentido);
            return;
        }
        let Some((diagrama, Alvo::Campo(item))) = self.alvo(cx) else { return };
        let Some(outro) = self.vizinho(&diagrama, item, sentido) else { return };
        let item = self.a_mover(item);
        let resultado = self.documento.update(cx, |documento, cx| {
            let calcular = |conteudo: &Conteudo| {
                edicao::trocar_de_lugar(conteudo, item, outro).ok_or(Recusa::NaoSeAplica)
            };
            documento.editar(calcular, window, cx)
        });
        match resultado {
            Ok(()) => self.a_revelar = Some(Revelar::Selecao),
            Err(falha) => window.push_notification(Notification::warning(motivo(falha)), cx),
        }
    }

    /// Põe na área de transferência uma parte do que está selecionado.
    pub(super) fn copiar(&self, o_que: OQue, cx: &mut Context<Self>) {
        if self.celula_ausente(cx).is_some() && self.em_uso() == Visao::Tabela {
            return;
        }
        let Some((diagrama, Alvo::No(item) | Alvo::Campo(item))) = self.alvo(cx) else { return };
        if let Some(texto) = o_que_copiar(diagrama.projecao().conteudo(), item, o_que) {
            cx.write_to_clipboard(ClipboardItem::new_string(texto));
        }
    }

    /// Insere um valor depois do Campo ou, se não há como, no fim do que está selecionado.
    pub(super) fn inserir_pela_tecla(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ao_lado = self.possiveis(cx).ao_lado;
        let onde = if ao_lado { Onde::Depois } else { Onde::Dentro };
        self.inserir(onde, Novidade::Valor, window, cx);
    }

    /// O Texto não tem valor algum, e pode receber o primeiro.
    pub(super) fn vazio(&self, cx: &App) -> bool {
        let documento = self.documento.read(cx);
        matches!(documento.analise(), Some(Ok(conteudo)) if conteudo.estrutura().raiz().is_none())
    }

    fn comecar(&mut self, valor: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let resultado = self.documento.update(cx, |documento, cx| {
            let calcular = |conteudo: &Conteudo| {
                let troca = edicao::comecar(conteudo, valor).ok_or(Recusa::NaoSeAplica)?;
                let inicio = troca.trecho.start + troca.novo.len() - valor.len();
                Ok(Insercao { troca, valor: inicio })
            };
            documento.inserir(calcular, window, cx)
        });
        self.focar(window, cx);
        if let Err(falha) = resultado {
            window.push_notification(Notification::warning(motivo(falha)), cx);
        }
    }

    /// Ações de um Documento vazio, abaixo do Nó raiz.
    pub(super) fn para_comecar(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.vazio(cx) {
            return None;
        }
        let vista = self.vista?;
        let raiz = self.documento.read(cx).diagrama()?.caixa(0);
        Some(
            Self::botoes_de_comecar(cx)
                .absolute()
                .left(px(((raiz.x - vista.x) * vista.zoom) as f32))
                .top(px(((raiz.baixo() - vista.y) * vista.zoom + 2. * FOLGA_DA_BARRA) as f32))
                .occlude()
                .on_any_mouse_down(|_, _, cx| cx.stop_propagation()),
        )
    }

    pub(super) fn botoes_de_comecar(cx: &Context<Self>) -> Div {
        let botao = |id, nome: SharedString, valor| {
            Button::new(id)
                .small()
                .label(nome)
                .on_click(cx.listener(move |visao, _, window, cx| visao.comecar(valor, window, cx)))
        };
        div()
            .flex()
            .gap_2()
            .child(botao("com-objeto", t!("edicao.comecar_objeto").into(), "{}"))
            .child(botao("com-array", t!("edicao.comecar_array").into(), "[]"))
    }

    /// Por que nada pode ser editado agora.
    pub(super) fn bloqueio(&self, cx: &App) -> Option<SharedString> {
        let documento = self.documento.read(cx);
        let linha = documento.linha(documento.erro()?.trecho, cx);
        Some(t!("edicao.corrija", linha = linha).into())
    }

    fn trocar_tipo(&mut self, novo: Tipo, window: &mut Window, cx: &mut Context<Self>) {
        let Some((diagrama, Alvo::No(item) | Alvo::Campo(item))) = self.alvo(cx) else { return };
        if diagrama.projecao().conteudo().item(item).tipo == novo {
            return;
        }
        let mut perdido = None;
        let resultado = self.documento.update(cx, |documento, cx| {
            let calcular = |conteudo: &_| {
                let conversao = edicao::trocar_tipo(conteudo, item, novo)?;
                perdido = conversao.perda.map(|perda| descrever(perda, conteudo.valor(item)));
                Ok(conversao.troca)
            };
            documento.editar(calcular, window, cx)
        });
        match resultado {
            Ok(()) => {
                self.a_revelar = Some(Revelar::Selecao);
                if let Some(perdido) = perdido {
                    self.avisar_perda(perdido, window, cx);
                }
            }
            Err(falha) => window.push_notification(Notification::warning(motivo(falha)), cx),
        }
    }

    /// Diz o que se perdeu na edição que acabou de ser feita, e oferece desfazê-la.
    fn avisar_perda(&self, perdido: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        // A versão do Texto só muda quando o Documento recebe o aviso do editor.
        cx.defer_in(window, move |visao, window, cx| {
            let versao = visao.documento.read(cx).versao();
            let desta = cx.weak_entity();
            let aviso =
                Notification::warning(perdido).id::<AvisoDePerda>().action(move |_, _, cx| {
                    let visao = desta.clone();
                    Button::new("desfazer").small().label(t!("edicao.desfazer")).on_click(
                        cx.listener(move |aviso, _, window, cx| {
                            aviso.dismiss(window, cx);
                            let _ = visao.update(cx, |visao, cx| {
                                // Depois de outra mudança, o desfazer seria o dela.
                                if visao.documento.read(cx).versao() == versao {
                                    visao.no_texto(&Undo, window, cx);
                                }
                            });
                        }),
                    )
                });
            visao.aviso_de_perda = Some(versao);
            window.push_notification(aviso.autohide(true), cx);
        });
    }

    /// Tira o aviso de uma perda que já não é a última mudança.
    pub(super) fn conferir_aviso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let versao = self.documento.read(cx).versao();
        if self.aviso_de_perda.is_some_and(|do_aviso| do_aviso != versao) {
            self.tirar_aviso(window, cx);
        }
    }

    /// Tira o aviso que oferece "Desfazer", que só vale com o Documento na tela.
    pub fn tirar_aviso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.aviso_de_perda.take().is_some() {
            window.remove_notification::<AvisoDePerda>(cx);
        }
    }

    /// Leva a Seleção para a vista da Visão, se ela não está inteira nela.
    pub(super) fn revelar_se_preciso(&mut self, visao: Visao, cx: &mut Context<Self>) {
        match visao {
            Visao::Diagrama => {}
            Visao::Arvore => return self.mostrar_na_arvore(cx),
            Visao::Tabela => return self.mostrar_na_tabela(cx),
        }
        let coberto = self.coberto(visao, cx);
        let inteira = self.lugar_da_selecao(visao, cx).is_some_and(|lugar| {
            let (largura, altura) = (self.area.size.width.to_f64(), self.area.size.height.to_f64());
            lugar.x >= 0.
                && lugar.y >= coberto
                && lugar.direita() <= largura
                && lugar.baixo() <= altura
        });
        if !inteira {
            self.revelar(Revelar::Selecao, cx);
        }
    }

    /// Lugar da Seleção na Visão. Ausente se ela não é uma só, ou se está fora da vista.
    fn lugar_da_selecao(&self, visao: Visao, cx: &App) -> Option<Retangulo> {
        let (diagrama, alvo) = self.alvo_da_visao(visao, cx)?;
        match visao {
            Visao::Diagrama => {}
            Visao::Arvore => return self.lugar_na_arvore(alvo.item()),
            Visao::Tabela => return self.area_da_selecao_na_tabela(cx),
        }
        let (no, campo) = alvo.posicao(diagrama.projecao())?;
        let caixa = diagrama.caixa(no);
        let lugar = match campo {
            Some(campo) => diagrama.linha_do_campo(no, campo),
            None => Retangulo { altura: ALTURA_DO_CABECALHO.min(caixa.altura), ..caixa },
        };
        let vista = self.vista?;
        // Em pixels da tela, a partir do canto do Diagrama.
        let lugar = Retangulo {
            x: (lugar.x - vista.x) * vista.zoom,
            y: (lugar.y - vista.y) * vista.zoom,
            largura: lugar.largura * vista.zoom,
            altura: lugar.altura * vista.zoom,
        };
        let area = Retangulo {
            x: 0.,
            y: 0.,
            largura: self.area.size.width.to_f64(),
            altura: self.area.size.height.to_f64(),
        };
        lugar.encosta(area).then_some(lugar)
    }

    /// Abre o menu junto à Seleção ou, sem ela, no meio da Visão.
    pub(super) fn abrir_menu_da_selecao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visao = self.em_uso();
        let area = self.area_da_visao(visao);
        let posicao = match self.lugar_da_selecao(visao, cx) {
            Some(lugar) => {
                let x = px(lugar.x as f32).clamp(px(0.), area.size.width);
                let y = px(lugar.baixo() as f32).clamp(px(0.), area.size.height);
                area.origin + point(x, y)
            }
            None => area.center(),
        };
        self.abrir_menu(posicao, window, cx);
    }

    /// Abre o menu com tudo o que se pode fazer com a Seleção e com a vista.
    pub(super) fn abrir_menu(
        &mut self,
        posicao: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let possiveis = self.possiveis(cx);
        let bloqueio = self.bloqueio(cx);
        let livre = bloqueio.is_none();
        let vazio = livre && self.vazio(cx);
        let copiaveis = self.copiaveis(cx);
        let em_uso = self.em_uso();
        let no_diagrama = em_uso == Visao::Diagrama;
        if !no_diagrama && !vazio && possiveis.tipo.is_none() && !possiveis.apaga {
            // O resto do menu é só do Diagrama.
            return;
        }
        let nome = match em_uso {
            Visao::Diagrama => t!("diagrama.menu"),
            Visao::Arvore => t!("arvore.menu"),
            Visao::Tabela => t!("tabela.menu"),
        };
        let visao = cx.weak_entity();
        let foco = self.foco().clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            let mut menu = menu.action_context(foco).accessibility_label(nome);
            if let Some(bloqueio) = bloqueio {
                menu = menu.label(bloqueio).separator();
            }
            if vazio {
                for (nome, valor) in
                    [(t!("edicao.comecar_objeto"), "{}"), (t!("edicao.comecar_array"), "[]")]
                {
                    let ao_clicar = na_visao(&visao, move |visao, window, cx| {
                        visao.comecar(valor, window, cx);
                    });
                    menu = menu.item(PopupMenuItem::new(nome).on_click(ao_clicar));
                }
                menu = menu.separator();
            }
            if let Some(tipo) = possiveis.tipo {
                menu = match em_uso {
                    Visao::Tabela => com_linhas(menu, &possiveis, livre, &visao),
                    _ => com_edicao(menu, &possiveis, tipo, livre, &visao, window, cx),
                };
                if !copiaveis.is_empty() {
                    menu = com_copia(menu, copiaveis, &visao, window, cx);
                }
            }
            if possiveis.apaga {
                menu = menu
                    .menu_with_disabled(t!("edicao.apagar"), Box::new(Apagar), !livre)
                    .separator();
            }
            if let Some(recolhido) = possiveis.recolhido {
                let nome =
                    if recolhido { t!("diagrama.expandir") } else { t!("diagrama.recolher") };
                menu = menu.menu(nome, Box::new(Alternar));
            }
            if possiveis.lote {
                menu = menu.menu(t!("diagrama.mostrar_mais"), Box::new(Alternar));
            }
            if !no_diagrama {
                return menu;
            }
            let abrir_campos = na_visao(&visao, |visao, window, cx| visao.abrir_campos(window, cx));
            menu.item(PopupMenuItem::new(t!("campos.escolher")).on_click(abrir_campos))
                .menu(t!("diagrama.enquadrar"), Box::new(EnquadrarTudo))
                .menu(t!("diagrama.zoom_padrao"), Box::new(ZoomPadrao))
        });
        let fechado = cx.subscribe(&menu, |visao, _, _: &DismissEvent, cx| {
            visao.menu = None;
            cx.notify();
        });
        menu.focus_handle(cx).focus(window, cx);
        self.menu = Some(Menu { conteudo: menu, visao: self.em_uso(), posicao, _fechado: fechado });
        cx.notify();
    }

    /// O que se pode copiar do que está selecionado, na ordem do menu.
    fn copiaveis(&self, cx: &App) -> Vec<OQue> {
        if self.celula_ausente(cx).is_some() && self.em_uso() == Visao::Tabela {
            return Vec::new();
        }
        let Some((diagrama, Alvo::No(item) | Alvo::Campo(item))) = self.alvo(cx) else {
            return Vec::new();
        };
        let conteudo = diagrama.projecao().conteudo();
        // Em um objeto ou array, o valor é o próprio JSON.
        let mut copiaveis = vec![OQue::Json, OQue::Valor, OQue::Chave, OQue::Caminho];
        copiaveis.retain(|&o_que| o_que_copiar(conteudo, item, o_que).is_some());
        copiaveis
    }

    pub(super) fn menu_aberto(&self, visao: Visao) -> Option<impl IntoElement + use<>> {
        let menu = self.menu.as_ref().filter(|menu| menu.visao == visao)?;
        let na_janela = anchored()
            .position(menu.posicao)
            .snap_to_window_with_margin(px(8.))
            .child(div().occlude().child(menu.conteudo.clone()));
        Some(deferred(na_janela).with_priority(1))
    }

    /// As ações mais usadas, ao lado da Seleção. O tamanho não depende do zoom.
    pub(super) fn barra(
        &self,
        visao: Visao,
        no_rodape: bool,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if self.edicao.is_some() || self.em_uso() != visao {
            return None;
        }
        let Possiveis { chave, valor, tipo, ao_lado, dentro, apaga, .. } = self.possiveis(cx);
        let tipo = tipo?;
        let na_tabela = visao == Visao::Tabela;
        let lugar = match self.lugar_da_selecao(visao, cx) {
            Some(lugar) => lugar,
            // No rodapé, ela não depende de onde a Seleção está.
            None if na_tabela => Retangulo { x: 0., y: 0., largura: 0., altura: 0. },
            None => return None,
        };
        let bloqueio = self.bloqueio(cx);
        let livre = bloqueio.is_none();

        let botao = |id: &'static str, nome: SharedString| {
            Button::new(id).ghost().small().label(nome).disabled(!livre)
        };
        let de_acao = |id, nome: SharedString, dica: SharedString, acao: &dyn Action| {
            let botao = botao(id, nome);
            match &bloqueio {
                Some(bloqueio) => botao.tooltip(bloqueio.clone()),
                None => botao.tooltip_with_action(dica, acao, Some(visao.contexto())),
            }
        };
        let editar_chave = chave.then(|| {
            let (nome, dica) = (t!("edicao.chave").into(), t!("edicao.editar_chave").into());
            de_acao("editar-chave", nome, dica, &EditarChave)
                .on_click(cx.listener(|visao, _, window, cx| visao.editar_chave(window, cx)))
        });
        let editar_valor = valor.then(|| {
            let (nome, dica) = (t!("edicao.valor").into(), t!("edicao.editar_valor").into());
            de_acao("editar-valor", nome, dica, &Entrar)
                .on_click(cx.listener(|visao, _, window, cx| visao.entrar(window, cx)))
        });
        let dica_do_tipo = bloqueio.clone().unwrap_or_else(|| t!("edicao.trocar_tipo").into());
        let trocar_tipo =
            botao("trocar-tipo", nome_do_tipo(tipo)).dropdown_caret(true).tooltip(dica_do_tipo);
        let trocar_tipo = if livre {
            let visao = cx.weak_entity();
            trocar_tipo
                .dropdown_menu(move |menu, _, _| com_tipos(menu, &visao, tipo))
                .into_any_element()
        } else {
            trocar_tipo.into_any_element()
        };
        let de_icone = |id: &'static str, icone, nome: SharedString, acao: &dyn Action| {
            let botao = Button::new(id).ghost().small().icon(Icon::new(icone)).disabled(!livre);
            let botao = botao.accessibility_label(nome.clone());
            match &bloqueio {
                Some(bloqueio) => botao.tooltip(bloqueio.clone()),
                None => botao.tooltip_with_action(nome, acao, Some(visao.contexto())),
            }
        };
        let inserir = (ao_lado || dentro).then(|| {
            let nome = match (na_tabela, ao_lado) {
                (true, _) => t!("tabela.inserir_depois"),
                (_, true) => t!("edicao.inserir_valor"),
                (_, false) => t!("edicao.inserir_no_fim"),
            };
            de_icone("inserir", IconName::Plus, nome.into(), &Inserir)
                .on_click(cx.listener(|visao, _, window, cx| visao.inserir_pela_tecla(window, cx)))
        });
        let apagar = apaga.then(|| {
            de_icone("apagar", IconName::Delete, t!("edicao.apagar").into(), &Apagar)
                .on_click(cx.listener(|visao, _, window, cx| visao.apagar(window, cx)))
        });
        let mais = Button::new("mais-acoes")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Ellipsis))
            .accessibility_label(t!("edicao.mais"))
            .tooltip(t!("edicao.mais"))
            .on_click(cx.listener(|visao, evento: &ClickEvent, window, cx| {
                visao.abrir_menu(evento.position(), window, cx);
            }));

        let area = self.area_da_visao(visao).size;
        let ao_lado = lugar.direita() + FOLGA_DA_BARRA;
        let botoes = f64::from(u8::from(chave) + u8::from(valor));
        let na_borda = (area.width.to_f64() - LARGURA_DA_BARRA - botoes * LARGURA_DE_BOTAO).max(0.);
        let cabe_ao_lado = ao_lado <= na_borda;
        // Na Árvore, acima ou abaixo da linha ela cobriria outra, em que se pode querer clicar. Na
        // Tabela, também ao lado.
        if no_rodape != (na_tabela || (visao == Visao::Arvore && !cabe_ao_lado)) {
            return None;
        }
        let esquerda = ao_lado.min(na_borda);
        let topo = if cabe_ao_lado {
            lugar.y + (lugar.altura.min(ALTURA_DA_BARRA) - ALTURA_DA_BARRA) / 2.
        } else if lugar.y >= ALTURA_DA_BARRA + FOLGA_DA_BARRA {
            lugar.y - ALTURA_DA_BARRA - FOLGA_DA_BARRA
        } else {
            lugar.baixo() + FOLGA_DA_BARRA
        };
        let topo = topo.min(area.height.to_f64() - ALTURA_DA_BARRA).max(0.);
        let tema = cx.theme();
        Some(
            div()
                .id("barra-da-selecao")
                .role(Role::Toolbar)
                .aria_label(t!("diagrama.acoes"))
                .key_context(BOTOES)
                .map(|barra| match no_rodape {
                    true => barra.flex_none().mx_2().overflow_hidden(),
                    false => barra.absolute().top(px(topo as f32)).left(px(esquerda as f32)),
                })
                // Um clique na barra não é um clique no Diagrama.
                .occlude()
                .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                .flex()
                .items_center()
                .h(px(ALTURA_DA_BARRA as f32))
                .px_1()
                .rounded_md()
                .border_1()
                .border_color(tema.border)
                .bg(tema.popover)
                .text_color(tema.popover_foreground)
                .shadow_md()
                .children(editar_chave)
                .children(editar_valor)
                .children((!na_tabela).then_some(trocar_tipo))
                .children(inserir)
                .children(apagar)
                .child(mais),
        )
    }
}

/// Faz a ação depois que o menu devolver o foco, que ela pode levar para uma caixa de edição.
fn na_visao(
    visao: &WeakEntity<Visoes>,
    acao: impl Fn(&mut Visoes, &mut Window, &mut Context<Visoes>) + Clone + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let visao = visao.clone();
    move |_, window, cx| {
        let acao = acao.clone();
        let _ = visao.update(cx, |_, cx| cx.defer_in(window, acao));
    }
}

/// As ações que mudam o Texto, menos apagar. Bloqueadas, aparecem desabilitadas.
fn com_edicao(
    menu: PopupMenu,
    possiveis: &Possiveis,
    tipo: Tipo,
    livre: bool,
    visao: &WeakEntity<Visoes>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let &Possiveis { chave, valor, ao_lado, dentro, sobe, desce, .. } = possiveis;
    let mut menu = menu
        .menu_with_disabled(t!("edicao.editar_chave"), Box::new(EditarChave), !(livre && chave))
        .menu_with_disabled(t!("edicao.editar_valor"), Box::new(Entrar), !(livre && valor));
    if livre {
        let visao = visao.clone();
        menu = menu.submenu(t!("edicao.trocar_tipo"), window, cx, move |menu, _, _| {
            com_tipos(menu, &visao, tipo)
        });
    } else {
        menu = menu.item(PopupMenuItem::new(t!("edicao.trocar_tipo")).disabled(true));
    }
    menu = menu.separator();
    let lugares = [
        (ao_lado, Onde::Antes, t!("edicao.inserir_antes")),
        (ao_lado, Onde::Depois, t!("edicao.inserir_depois")),
        (dentro, Onde::Dentro, t!("edicao.inserir_dentro")),
    ];
    for (cabe, onde, nome) in lugares {
        if !cabe {
            continue;
        }
        if !livre {
            menu = menu.item(PopupMenuItem::new(nome).disabled(true));
            continue;
        }
        let visao = visao.clone();
        let da_tecla = if ao_lado { Onde::Depois } else { Onde::Dentro };
        menu = menu.submenu(nome, window, cx, move |menu, _, _| {
            let novidades = [
                (Novidade::Valor, t!("edicao.valor")),
                (Novidade::Objeto, nome_do_tipo(Tipo::Objeto).to_string().into()),
                (Novidade::Array, nome_do_tipo(Tipo::Array).to_string().into()),
            ];
            novidades.into_iter().fold(menu, |menu, (novidade, nome)| {
                if novidade == Novidade::Valor && onde == da_tecla {
                    return menu.menu(nome, Box::new(Inserir));
                }
                let ao_clicar = na_visao(&visao, move |visao, window, cx| {
                    visao.inserir(onde, novidade, window, cx);
                });
                menu.item(PopupMenuItem::new(nome).on_click(ao_clicar))
            })
        });
    }
    if sobe || desce {
        menu = menu
            .menu_with_disabled(t!("edicao.subir"), Box::new(SubirCampo), !(livre && sobe))
            .menu_with_disabled(t!("edicao.descer"), Box::new(DescerCampo), !(livre && desce));
    }
    menu.separator()
}

/// O que se edita na Tabela: o valor da célula e as linhas. A chave e o tipo, só nas outras Visões.
fn com_linhas(
    menu: PopupMenu,
    possiveis: &Possiveis,
    livre: bool,
    visao: &WeakEntity<Visoes>,
) -> PopupMenu {
    let &Possiveis { valor, sobe, desce, .. } = possiveis;
    let antes = na_visao(visao, |visao, window, cx| {
        visao.inserir(Onde::Antes, Novidade::Objeto, window, cx);
    });
    menu.menu_with_disabled(t!("edicao.editar_valor"), Box::new(Entrar), !(livre && valor))
        .separator()
        .item(PopupMenuItem::new(t!("tabela.inserir_antes")).disabled(!livre).on_click(antes))
        .menu_with_disabled(t!("tabela.inserir_depois"), Box::new(Inserir), !livre)
        .menu_with_disabled(t!("tabela.subir"), Box::new(SubirCampo), !(livre && sobe))
        .menu_with_disabled(t!("tabela.descer"), Box::new(DescerCampo), !(livre && desce))
        .separator()
}

/// Copiar não muda o Texto, e continua com Erro.
fn com_copia(
    menu: PopupMenu,
    copiaveis: Vec<OQue>,
    visao: &WeakEntity<Visoes>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let visao = visao.clone();
    menu.submenu(t!("edicao.copiar"), window, cx, move |menu, _, _| {
        copiaveis.iter().fold(menu, |menu, &o_que| {
            let nome = match o_que {
                OQue::Json => return menu.menu(t!("edicao.json"), Box::new(Copiar)),
                OQue::Valor => t!("edicao.valor"),
                OQue::Chave => t!("edicao.chave"),
                OQue::Caminho => t!("edicao.caminho"),
            };
            let ao_clicar = na_visao(&visao, move |visao, _, cx| visao.copiar(o_que, cx));
            menu.item(PopupMenuItem::new(nome).on_click(ao_clicar))
        })
    })
}

fn o_que_copiar(conteudo: &Conteudo, item: usize, o_que: OQue) -> Option<String> {
    match o_que {
        OQue::Json => Some(conteudo.valor(item).to_owned()),
        OQue::Valor => conteudo.valor_editavel(item),
        OQue::Chave => conteudo.chave_editavel(item),
        OQue::Caminho => conteudo.jsonpath(item),
    }
}

/// Item da linha ao lado, no mesmo Nó. Ausente no fim do que os Lotes abertos mostram.
fn vizinho_no_diagrama(diagrama: &Diagrama, item: usize, sentido: Sentido) -> Option<usize> {
    let projecao = diagrama.projecao();
    let (no, campo) = projecao.campo_do_item(item)?;
    let outro = match sentido {
        Sentido::Cima => campo.checked_sub(1)?,
        Sentido::Baixo => campo + 1,
    };
    if !projecao.nos()[no].campos.contains(&outro) {
        return None;
    }
    match projecao.campos()[outro].linha {
        Linha::Valor { item, .. } => Some(item),
        _ => None,
    }
}

/// O que apagar estes itens tira do Diagrama.
fn o_que_saiu(diagrama: &Diagrama, itens: &[usize]) -> SharedString {
    let projecao = diagrama.projecao();
    let estrutura = projecao.conteudo().estrutura();
    let dentro: usize = itens.iter().map(|&item| estrutura.dentro(item).len()).sum();
    let &[item] = itens else {
        return t!("edicao.saiu_varios", quantos = itens.len() + dentro).into();
    };
    let nome = match projecao.no_do_item(item).and_then(|no| projecao.nome(no)) {
        Some((nome, indice)) => nome + &indice,
        None if projecao.conteudo().item(item).chave.is_some() => {
            projecao.conteudo().chave(item).take(PERDIDO_MOSTRADO + 1).collect()
        }
        None => {
            let pai = estrutura.pai(item);
            let indice = pai.and_then(|pai| estrutura.filhos(pai).position(|filho| filho == item));
            format!("[{}]", indice.unwrap_or_default())
        }
    };
    let nome = encurtar(&nome);
    match dentro {
        0 => t!("edicao.saiu_campo", nome = nome),
        1 => t!("edicao.saiu_no_com_um", nome = nome),
        quantos => t!("edicao.saiu_no", nome = nome, quantos = quantos),
    }
    .into()
}

fn encurtar(texto: &str) -> String {
    let mut curto: String = texto.chars().take(PERDIDO_MOSTRADO).collect();
    if curto.len() < texto.len() {
        curto.push('…');
    }
    curto
}

/// Um item por tipo, com o atual marcado.
fn com_tipos(menu: PopupMenu, visao: &WeakEntity<Visoes>, atual: Tipo) -> PopupMenu {
    TIPOS.into_iter().fold(menu, |menu, tipo| {
        let visao = visao.clone();
        menu.item(PopupMenuItem::new(nome_do_tipo(tipo)).checked(tipo == atual).on_click(
            move |_, window, cx| {
                let _ = visao.update(cx, |visao, cx| visao.trocar_tipo(tipo, window, cx));
            },
        ))
    })
}

/// Nome do tipo como rótulo, com inicial maiúscula.
fn nome_do_tipo(tipo: Tipo) -> SharedString {
    let nome = super::selecao::nome_do_tipo(tipo);
    let mut letras = nome.chars();
    let inicial = letras.next().into_iter().flat_map(char::to_uppercase);
    inicial.chain(letras).collect::<String>().into()
}

fn descrever(perda: Perda, escrito: &str) -> SharedString {
    match perda {
        Perda::Valor => {
            t!("edicao.perdeu_valor", valor = encurtar(escrito))
        }
        Perda::Chaves(1) => t!("edicao.perdeu_chave"),
        Perda::Chaves(quantas) => t!("edicao.perdeu_chaves", quantas = quantas),
        Perda::Itens(1) => t!("edicao.perdeu_item"),
        Perda::Itens(quantos) => t!("edicao.perdeu_itens", quantos = quantos),
    }
    .into()
}
