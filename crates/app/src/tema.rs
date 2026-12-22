//! Cores do conteúdo do JSON sobre os temas padrão do GPUI Kit.

use gpui_kit::{
    App,
    component::{Theme, ThemeConfig, highlighter::ThemeStyle},
};
use std::rc::Rc;

struct Cores {
    chave: &'static str,
    texto: &'static str,
    numero: &'static str,
    booleano: &'static str,
    nulo: &'static str,
}

const CLARO: Cores = Cores {
    chave: "#7e22ce",
    texto: "#2e7d32",
    numero: "#1d4ed8",
    booleano: "#c2410c",
    nulo: "#6b7280",
};

const ESCURO: Cores = Cores {
    chave: "#c4a7f5",
    texto: "#98c379",
    numero: "#6cb6ff",
    booleano: "#f08d73",
    nulo: "#8b919c",
};

/// Troca as cores do JSON nos dois temas. Vale a partir da próxima escolha de tema.
pub fn instalar(cx: &mut App) {
    let tema = Theme::global_mut(cx);
    tema.light_theme = com_cores(&tema.light_theme, &CLARO);
    tema.dark_theme = com_cores(&tema.dark_theme, &ESCURO);
}

fn com_cores(tema: &ThemeConfig, cores: &Cores) -> Rc<ThemeConfig> {
    let mut tema = tema.clone();
    let sintaxe = &mut tema.highlight.get_or_insert_default().syntax;
    sintaxe.property = estilo(cores.chave);
    sintaxe.string = estilo(cores.texto);
    sintaxe.string_escape = estilo(cores.texto);
    sintaxe.number = estilo(cores.numero);
    sintaxe.boolean = estilo(cores.booleano);
    // A gramática do JSON só usa constante para `null`.
    sintaxe.constant = estilo(cores.nulo);
    Rc::new(tema)
}

/// O GPUI Kit só cria estilos a partir do formato dos arquivos de tema.
fn estilo(cor: &str) -> Option<ThemeStyle> {
    Some(serde_json::from_value(serde_json::json!({ "color": cor })).expect("cor constante válida"))
}
