//! O diálogo com a lista de atalhos, na ordem da especificação.

use super::Janela;
use gpui_kit::{
    component::{
        ActiveTheme as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        dialog::DialogFooter,
        kbd::Kbd,
        scroll::ScrollableElement as _,
    },
    *,
};
use rust_i18n::t;

const LARGURA: Pixels = px(820.);
/// Do título, do rodapé e das margens do diálogo.
const FORA_DA_LISTA: Pixels = px(220.);
const ALTURA_MAXIMA: Pixels = px(720.);
/// Quanto cada toque de seta rola a lista.
const PASSO: Pixels = px(40.);

/// Uma ação e as teclas que a fazem. Cada nome fica em `atalhos.` nos textos da interface.
type Atalho = (&'static str, &'static [&'static str]);

const NA_JANELA: &[Atalho] = &[
    ("nova", &["Ctrl+N"]),
    ("abrir", &["Ctrl+O"]),
    ("salvar", &["Ctrl+S"]),
    ("salvar_como", &["Ctrl+Shift+S"]),
    ("fechar_aba", &["Ctrl+W"]),
    ("proxima_aba", &["Ctrl+Tab"]),
    ("aba_anterior", &["Ctrl+Shift+Tab"]),
    ("exportar", &["Ctrl+Shift+E"]),
    ("configuracoes", &["Ctrl+,"]),
    ("proxima_area", &["F6"]),
    ("area_anterior", &["Shift+F6"]),
    ("menu", &["F10"]),
    ("menu_de_contexto", &["Shift+F10", "tecla_menu"]),
    ("lista", &["F1"]),
];
const NOS_PAINEIS: &[Atalho] = &[
    ("desfazer", &["Ctrl+Z"]),
    ("refazer", &["Ctrl+Y", "Ctrl+Shift+Z"]),
    ("buscar", &["Ctrl+F"]),
    ("corrigir", &["Ctrl+."]),
    ("proximo_resultado", &["Enter"]),
    ("resultado_anterior", &["Shift+Enter"]),
    ("fechar_busca", &["Esc"]),
    ("aumentar", &["Ctrl++"]),
    ("diminuir", &["Ctrl+-"]),
    ("tamanho_padrao", &["Ctrl+0"]),
];
const NO_TEXTO: &[Atalho] =
    &[("substituir", &["Ctrl+H"]), ("indentar", &["Tab"]), ("tirar_recuo", &["Shift+Tab"])];
const NO_DIAGRAMA: &[Atalho] = &[
    ("navegar", &["↑", "↓", "←", "→"]),
    ("selecionar", &["Enter"]),
    ("editar_chave", &["F2"]),
    ("editar_valor", &["Enter"]),
    ("inserir", &["Insert"]),
    ("mover", &["Alt+↑", "Alt+↓"]),
    ("recolher", &["espaco"]),
    ("lote", &["espaco", "Enter"]),
    ("ocultos", &["espaco", "Enter"]),
    ("copiar", &["Ctrl+C"]),
    ("apagar", &["Delete", "Backspace"]),
    ("subir", &["Esc"]),
    ("enquadrar", &["Ctrl+9"]),
];

/// O nome escrito na tecla. Só duas mudam com o idioma.
fn nome_da_tecla(tecla: &'static str) -> SharedString {
    match tecla {
        "espaco" => t!("atalhos.tecla_espaco").into(),
        "tecla_menu" => t!("atalhos.tecla_menu").into(),
        _ => tecla.into(),
    }
}

impl Janela {
    pub(super) fn mostrar_atalhos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let lista = cx.new(|cx| Atalhos {
            foco: cx.focus_handle().tab_stop(true),
            rolagem: ScrollHandle::new(),
        });
        window.open_dialog(cx, move |dialogo, _, _| {
            dialogo
                .title(t!("atalhos.titulo").to_string())
                .w(LARGURA)
                .close_button(false)
                .child(lista.clone())
                .footer(
                    DialogFooter::new().child(
                        Button::new("fechar-atalhos")
                            .label(t!("dialogo.fechar").to_string())
                            .primary()
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        });
    }
}

struct Atalhos {
    foco: FocusHandle,
    rolagem: ScrollHandle,
}

impl Atalhos {
    /// Rola a lista pelo teclado, já que nenhum item dela recebe o foco.
    fn rolar(&mut self, evento: &KeyDownEvent, cx: &mut Context<Self>) {
        let pagina = self.rolagem.bounds().size.height - PASSO;
        let total = self.rolagem.max_offset().y;
        let atual = self.rolagem.offset();
        let y = match evento.keystroke.key.as_str() {
            "up" => atual.y + PASSO,
            "down" => atual.y - PASSO,
            "pageup" => atual.y + pagina,
            "pagedown" => atual.y - pagina,
            "home" => px(0.),
            "end" => -total,
            _ => return,
        };
        self.rolagem.set_offset(point(atual.x, y.clamp(-total, px(0.))));
        cx.stop_propagation();
        cx.notify();
    }
}

fn grupo(id: &'static str, atalhos: &[Atalho], cx: &App) -> impl IntoElement + use<> {
    let titulo: SharedString = t!(format!("atalhos.{id}")).into();
    let tema = cx.theme();
    let linhas = atalhos.iter().map(|&(acao, teclas)| {
        let nome = t!(format!("atalhos.{acao}")).to_string();
        let teclas: Vec<_> = teclas.iter().map(|tecla| nome_da_tecla(tecla)).collect();
        let lido = format!("{nome}: {}", teclas.join(&t!("atalhos.ou")));
        div()
            .id(acao)
            .role(Role::Label)
            .aria_value(lido)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().min_w_0().child(nome))
            .child(div().flex().flex_none().gap_1().children(teclas.into_iter().map(Kbd::label)))
    });
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .id(id)
                .role(Role::Heading)
                .aria_label(titulo.clone())
                .pb_1()
                .mb_1()
                .border_b_1()
                .border_color(tema.border)
                .font_weight(FontWeight::SEMIBOLD)
                .child(titulo),
        )
        .children(linhas)
}

impl Render for Atalhos {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let altura = (window.viewport_size().height - FORA_DA_LISTA).clamp(px(120.), ALTURA_MAXIMA);
        let coluna = || div().flex().flex_col().flex_1().min_w_0().gap_5();
        let com_foco = self.foco.is_focused(window) && window.last_input_was_keyboard();
        let tema = cx.theme();
        let lista = div()
            .id("lista-de-atalhos")
            .role(Role::Group)
            .aria_label(t!("atalhos.titulo"))
            .track_focus(&self.foco)
            .on_key_down(cx.listener(|atalhos, evento, _, cx| atalhos.rolar(evento, cx)))
            .track_scroll(&self.rolagem)
            .overflow_y_scroll()
            .max_h(altura)
            .p_2()
            .pr_4()
            .rounded_md()
            .border_1()
            .border_color(if com_foco { tema.ring } else { transparent_black() })
            .flex()
            .gap_8()
            .items_start()
            .text_sm()
            .child(
                coluna()
                    .child(grupo("na_janela", NA_JANELA, cx))
                    .child(grupo("no_texto", NO_TEXTO, cx)),
            )
            .child(coluna().child(grupo("nos_paineis", NOS_PAINEIS, cx)).child(grupo(
                "no_diagrama",
                NO_DIAGRAMA,
                cx,
            )));
        div().relative().child(lista).vertical_scrollbar(&self.rolagem)
    }
}
