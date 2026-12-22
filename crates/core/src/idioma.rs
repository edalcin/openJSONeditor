//! Idioma da interface, conforme o do Windows.

mod windows;

/// Idiomas em que a interface está traduzida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idioma {
    Portugues,
    Ingles,
}

impl Idioma {
    /// Idioma de exibição do Windows. Os que não têm tradução usam inglês.
    pub fn do_windows() -> Self {
        windows::idioma_de_exibicao().map_or(Self::Ingles, |tag| Self::da_tag(&tag))
    }

    /// Escolhe a tradução para uma tag BCP 47, como `pt-BR`.
    pub fn da_tag(tag: &str) -> Self {
        let lingua = tag.split('-').next().unwrap_or_default();
        if lingua.eq_ignore_ascii_case("pt") { Self::Portugues } else { Self::Ingles }
    }

    /// Tag BCP 47 da tradução.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Portugues => "pt-BR",
            Self::Ingles => "en",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Idioma;

    #[test]
    fn todo_portugues_usa_a_mesma_traducao_e_o_resto_usa_ingles() {
        for tag in ["pt-BR", "pt-PT", "PT", "pt"] {
            assert_eq!(Idioma::da_tag(tag), Idioma::Portugues, "{tag}");
        }
        for tag in ["en-US", "es-ES", "ptx-Latn", ""] {
            assert_eq!(Idioma::da_tag(tag), Idioma::Ingles, "{tag}");
        }
    }
}
