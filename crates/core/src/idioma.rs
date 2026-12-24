//! Idioma da interface, conforme o do Windows.

mod windows;

const MESES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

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

    /// Escreve por extenso um dia no formato `AAAA-MM-DD`.
    pub fn data_por_extenso(self, dia: &str) -> Option<String> {
        let mut partes = dia.split('-').map(|parte| parte.parse::<usize>().ok());
        let (ano, mes, dia) = (partes.next()??, partes.next()??, partes.next()??);
        let mes = mes.checked_sub(1)?;
        Some(match self {
            Self::Portugues => format!("{dia} de {} de {ano}", MESES.get(mes)?),
            Self::Ingles => format!("{} {dia}, {ano}", MONTHS.get(mes)?),
        })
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

    #[test]
    fn data_por_extenso_segue_o_idioma_e_recusa_o_que_nao_e_data() {
        let escrever = |idioma: Idioma, dia| idioma.data_por_extenso(dia);
        assert_eq!(
            escrever(Idioma::Portugues, "2026-12-01").as_deref(),
            Some("1 de dezembro de 2026")
        );
        assert_eq!(escrever(Idioma::Ingles, "2026-01-21").as_deref(), Some("January 21, 2026"));
        for invalida in ["", "2026-12", "2026-13-01", "2026-00-01", "ontem"] {
            assert_eq!(escrever(Idioma::Ingles, invalida), None, "{invalida}");
        }
    }
}
