//! Áreas da janela, percorridas com `F6`. `Tab` fica dentro de cada uma.

use super::Janela;
use crate::{
    contorno::com_contorno,
    visoes::{Visao, Visoes},
};
use gpui_kit::{
    base::actions::{Cancel, Confirm},
    component::WindowExt as _,
    *,
};

/// Na ordem em que `F6` as percorre.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Area {
    Menu,
    Abas,
    /// A pergunta sobre o arquivo que mudou no disco.
    Faixa,
    Texto,
    Diagrama,
    Arvore,
    Tabela,
    /// Lista de Violações.
    Violacoes,
    /// Barra de estado e andamento da exportação.
    Estado,
}

const AREAS: [Area; 9] = [
    Area::Menu,
    Area::Abas,
    Area::Faixa,
    Area::Texto,
    Area::Diagrama,
    Area::Arvore,
    Area::Tabela,
    Area::Violacoes,
    Area::Estado,
];

impl Area {
    fn visao(self) -> Option<Visao> {
        match self {
            Self::Diagrama => Some(Visao::Diagrama),
            Self::Arvore => Some(Visao::Arvore),
            Self::Tabela => Some(Visao::Tabela),
            _ => None,
        }
    }
}

/// As Visões têm os seus, que mudam com a aba.
pub(super) struct Focos {
    do_menu: FocusHandle,
    das_abas: FocusHandle,
    da_faixa: FocusHandle,
    do_texto: FocusHandle,
    das_violacoes: FocusHandle,
    do_estado: FocusHandle,
    /// Botão que abre o menu principal.
    pub(super) botao_do_menu: FocusHandle,
}

impl Focos {
    pub(super) fn novos(cx: &App) -> Self {
        Self {
            do_menu: cx.focus_handle(),
            das_abas: cx.focus_handle(),
            da_faixa: cx.focus_handle(),
            do_texto: cx.focus_handle(),
            das_violacoes: cx.focus_handle(),
            do_estado: cx.focus_handle(),
            botao_do_menu: cx.focus_handle(),
        }
    }
}

impl Janela {
    pub(super) fn foco_da_area(&self, area: Area, cx: &App) -> FocusHandle {
        match area {
            Area::Menu => &self.focos.do_menu,
            Area::Abas => &self.focos.das_abas,
            Area::Faixa => &self.focos.da_faixa,
            Area::Texto => &self.focos.do_texto,
            Area::Diagrama => self.visoes().read(cx).foco_do_painel(Visao::Diagrama),
            Area::Arvore => self.visoes().read(cx).foco_do_painel(Visao::Arvore),
            Area::Tabela => self.visoes().read(cx).foco_do_painel(Visao::Tabela),
            Area::Violacoes => &self.focos.das_violacoes,
            Area::Estado => &self.focos.do_estado,
        }
        .clone()
    }

    /// Leva o foco à área. Falso se ela não tem o que receba o foco agora.
    fn focar_area(&self, area: Area, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let aba = &self.abas[self.ativa];
        if area == Area::Texto {
            aba.documento.read(cx).texto().clone().update(cx, |texto, cx| texto.focus(window, cx));
            return true;
        }
        if area == Area::Violacoes {
            let lista = aba.violacoes.read(cx);
            let aberta = lista.aberta();
            if aberta {
                aba.violacoes.update(cx, |lista, cx| lista.focar(window, cx));
            }
            return aberta;
        }
        let desligado = aba.documento.read(cx).diagrama_desligado().is_some();
        // O aviso de que elas estão desligadas ocupa o lugar do Diagrama.
        if let Some(visao) = area.visao()
            && !(desligado && visao == Visao::Diagrama)
        {
            let mostrada = !desligado && aba.visoes.read(cx).ligada(visao);
            if mostrada {
                aba.visoes.update(cx, |visoes, cx| visoes.focar_visao(visao, window, cx));
            }
            return mostrada;
        }
        let anterior = window.focused(cx);
        let foco = self.foco_da_area(area, cx);
        foco.focus(window, cx);
        window.focus_next(cx);
        let entrou = !foco.is_focused(window) && foco.contains_focused(window, cx);
        if !entrou {
            match anterior {
                Some(anterior) => anterior.focus(window, cx),
                None => window.blur(cx),
            }
        }
        entrou
    }

    /// Passa à área seguinte ou à anterior, em ciclo, pulando as que não têm controles.
    pub(super) fn percorrer_areas(
        &self,
        adiante: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let atual = AREAS
            .iter()
            .position(|&area| self.foco_da_area(area, cx).contains_focused(window, cx))
            .unwrap_or(0);
        for passo in 1..AREAS.len() {
            let passo = if adiante { passo } else { AREAS.len() - passo };
            if self.focar_area(AREAS[(atual + passo) % AREAS.len()], window, cx) {
                return;
            }
        }
    }

    pub(super) fn visoes(&self) -> &Entity<Visoes> {
        &self.abas[self.ativa].visoes
    }

    /// Volta ao último painel usado, o Texto ou uma Visão.
    pub(super) fn focar_painel(&self, window: &mut Window, cx: &mut Context<Self>) {
        let area = match self.visoes().read(cx).em_uso() {
            _ if !self.nas_visoes => Area::Texto,
            Visao::Diagrama => Area::Diagrama,
            Visao::Arvore => Area::Arvore,
            Visao::Tabela => Area::Tabela,
        };
        if !self.focar_area(area, window, cx) {
            self.focar_area(Area::Texto, window, cx);
        }
    }

    /// Onde valem as ações do menu, e para onde o foco volta quando ele fecha.
    pub(super) fn foco_do_ultimo_painel(&self, cx: &App) -> FocusHandle {
        let aba = &self.abas[self.ativa];
        let documento = aba.documento.read(cx);
        if self.nas_visoes && documento.diagrama_desligado().is_none() {
            aba.visoes.read(cx).foco().clone()
        } else {
            documento.texto().focus_handle(cx)
        }
    }

    pub(super) fn abrir_menu(&self, window: &mut Window, cx: &mut Context<Self>) {
        // É a ação que o botão recebe com `Enter`.
        self.focos.botao_do_menu.dispatch_action(&Confirm { secondary: false }, window, cx);
    }

    /// O controle em foco saiu da tela, como um botão que sumiu ao ser usado. Sem foco, os atalhos
    /// não funcionariam.
    pub(super) fn recuperar_foco(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !window.has_active_dialog(cx) {
            self.focar_painel(window, cx);
        }
    }

    /// Prende `Tab` na área e a contorna quando o foco está nela. As Visões fazem isso sozinhas.
    pub(super) fn com_foco(
        &self,
        area: Area,
        conteudo: Div,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        com_contorno(
            ("area", area as usize).into(),
            conteudo,
            &self.foco_da_area(area, cx),
            window,
            cx,
        )
    }
}

/// Em um menu aberto, estas teclas o fecham, em vez de o deixar para trás.
pub(super) fn teclas_do_menu() -> [KeyBinding; 3] {
    ["f10", "f6", "shift-f6"].map(|tecla| KeyBinding::new(tecla, Cancel, Some("PopupMenu")))
}
