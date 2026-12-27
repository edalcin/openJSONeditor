//! Cores do conteúdo do JSON sobre os temas padrão do GPUI Kit.

use crate::preferencias::em_uso;
use gpui_kit::{
    App, Hsla, Rgba,
    component::{ActiveTheme as _, Theme, ThemeConfig, highlighter::ThemeStyle},
    rgb,
};
use openjsoneditor_core::exportacao;
use std::rc::Rc;

/// Cores de um tema, em `0xRRGGBB`.
struct Cores {
    chave: u32,
    texto: u32,
    numero: u32,
    booleano: u32,
    nulo: u32,
    fundo_do_no: u32,
    borda_do_no: u32,
    cabecalho_da_raiz: u32,
    texto_do_cabecalho: u32,
    resumo: u32,
    esmaecido: u32,
    conexao: u32,
    destaque: u32,
    achado: u32,
    fundo_do_achado: u32,
    cabecalhos: [u32; 8],
}

const CLARO: Cores = Cores {
    chave: 0x7e22ce,
    texto: 0x2e7d32,
    numero: 0x1d4ed8,
    booleano: 0xc2410c,
    nulo: 0x6b7280,
    fundo_do_no: 0xffffff,
    borda_do_no: 0xd4d7dd,
    cabecalho_da_raiz: 0xf1f2f4,
    texto_do_cabecalho: 0x1f2328,
    resumo: 0x6b7280,
    esmaecido: 0x8b919c,
    conexao: 0xa3a9b3,
    destaque: 0x1d4ed8,
    achado: 0xb45309,
    fundo_do_achado: 0xfef08a,
    cabecalhos: [0xdbeafe, 0xdcfce7, 0xfef3c7, 0xfce7f3, 0xe0e7ff, 0xccfbf1, 0xffedd5, 0xf3e8ff],
};

const ESCURO: Cores = Cores {
    chave: 0xc4a7f5,
    texto: 0x98c379,
    numero: 0x6cb6ff,
    booleano: 0xf08d73,
    nulo: 0x8b919c,
    fundo_do_no: 0x24262c,
    borda_do_no: 0x3b3e47,
    cabecalho_da_raiz: 0x2f323a,
    texto_do_cabecalho: 0xe5e7eb,
    resumo: 0x9aa1ad,
    esmaecido: 0x6b7280,
    conexao: 0x5f6672,
    destaque: 0x6cb6ff,
    achado: 0xfbbf24,
    fundo_do_achado: 0x5a4a1c,
    cabecalhos: [0x1e3a5f, 0x1f4d33, 0x574515, 0x5b2140, 0x312e81, 0x134e4a, 0x5c3310, 0x4a2a6b],
};

/// Cores do Diagrama no tema em uso.
#[derive(Clone, Copy)]
pub struct CoresDoDiagrama {
    pub fundo: Hsla,
    pub chave: Hsla,
    pub texto: Hsla,
    pub numero: Hsla,
    pub booleano: Hsla,
    pub nulo: Hsla,
    pub fundo_do_no: Hsla,
    pub borda_do_no: Hsla,
    pub texto_do_cabecalho: Hsla,
    pub resumo: Hsla,
    pub esmaecido: Hsla,
    pub conexao: Hsla,
    pub destaque: Hsla,
    /// Resultado da busca.
    pub achado: Hsla,
    pub fundo_do_achado: Hsla,
    /// O que não cumpre o schema.
    pub violacao: Hsla,
    cabecalho_da_raiz: Hsla,
    cabecalhos: [Hsla; 8],
}

impl CoresDoDiagrama {
    pub fn do_tema(cx: &App) -> Self {
        let tema = cx.theme();
        let cores = if tema.mode.is_dark() { &ESCURO } else { &CLARO };
        let cor = |cor: u32| Hsla::from(rgb(cor));
        let cabecalho_da_raiz = cor(cores.cabecalho_da_raiz);
        Self {
            fundo: tema.background,
            chave: cor(cores.chave),
            texto: cor(cores.texto),
            numero: cor(cores.numero),
            booleano: cor(cores.booleano),
            nulo: cor(cores.nulo),
            fundo_do_no: cor(cores.fundo_do_no),
            borda_do_no: cor(cores.borda_do_no),
            texto_do_cabecalho: cor(cores.texto_do_cabecalho),
            resumo: cor(cores.resumo),
            esmaecido: cor(cores.esmaecido),
            conexao: cor(cores.conexao),
            destaque: cor(cores.destaque),
            achado: cor(cores.achado),
            fundo_do_achado: cor(cores.fundo_do_achado),
            violacao: tema.danger,
            cabecalho_da_raiz,
            cabecalhos: match em_uso(cx).cores_por_chave {
                true => cores.cabecalhos.map(cor),
                false => [cabecalho_da_raiz; 8],
            },
        }
    }

    /// As mesmas cores, para a imagem do Diagrama.
    pub fn para_exportar(&self) -> exportacao::Cores {
        let cor = |cor: Hsla| {
            let Rgba { r, g, b, a } = cor.into();
            [r, g, b, a]
        };
        exportacao::Cores {
            fundo: cor(self.fundo),
            chave: cor(self.chave),
            texto: cor(self.texto),
            numero: cor(self.numero),
            booleano: cor(self.booleano),
            nulo: cor(self.nulo),
            resumo: cor(self.resumo),
            esmaecido: cor(self.esmaecido),
            destaque: cor(self.destaque),
            fundo_do_no: cor(self.fundo_do_no),
            borda_do_no: cor(self.borda_do_no),
            conexao: cor(self.conexao),
            texto_do_cabecalho: cor(self.texto_do_cabecalho),
            cabecalho_da_raiz: cor(self.cabecalho_da_raiz),
            cabecalhos: self.cabecalhos.map(cor),
        }
    }

    /// Fundo do cabeçalho de um Nó. Depois da última cor, a paleta se repete.
    pub fn cabecalho(&self, cor: Option<usize>) -> Hsla {
        cor.map_or(self.cabecalho_da_raiz, |cor| self.cabecalhos[cor % self.cabecalhos.len()])
    }
}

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
fn estilo(cor: u32) -> Option<ThemeStyle> {
    let estilo = serde_json::json!({ "color": format!("#{cor:06x}") });
    Some(serde_json::from_value(estilo).expect("cor constante válida"))
}
