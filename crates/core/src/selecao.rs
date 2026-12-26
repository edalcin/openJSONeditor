//! O que se pode selecionar no Diagrama, e a navegação entre uma coisa e outra.

use crate::{
    conteudo::{Conteudo, Mudanca, acompanhar},
    projecao::{Linha, No, Projecao, TipoDeNo},
};

/// Parte do Diagrama que pode ser selecionada, pelo item do Documento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alvo {
    /// Nó que representa o objeto ou array.
    No(usize),
    /// Linha do item no Nó que o contém.
    Campo(usize),
    /// Linha que mostra o próximo Lote do objeto ou array.
    Mais(usize),
    /// Linha "N Campos ocultos" do objeto.
    Ocultos(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direcao {
    Acima,
    Abaixo,
    Dentro,
    Fora,
}

impl Alvo {
    /// O alvo do Nó ou da sua linha. Ausente em um Documento vazio.
    pub fn em(projecao: &Projecao, no: usize, campo: Option<usize>) -> Option<Self> {
        let No { item, tipo, .. } = projecao.nos()[no];
        match campo.map(|campo| projecao.campos()[campo].linha) {
            Some(Linha::Valor { item, .. }) => Some(Self::Campo(item)),
            Some(Linha::Mais { .. }) => item.map(Self::Mais),
            Some(Linha::Ocultos { .. }) => item.map(Self::Ocultos),
            None if tipo == TipoDeNo::Mais => item.map(Self::Mais),
            None | Some(Linha::DocumentoVazio) => item.map(Self::No),
        }
    }

    pub fn item(self) -> usize {
        match self {
            Self::No(item) | Self::Campo(item) | Self::Mais(item) | Self::Ocultos(item) => item,
        }
    }

    /// O próprio alvo ou, se ele está oculto, a linha que o conta.
    pub fn visivel(self, projecao: &Projecao) -> Self {
        projecao.oculto_em(self.item()).map_or(self, Self::Ocultos)
    }

    /// Nó e linha em que o alvo aparece ou, se ele está oculto, a linha que o conta. Ausente se isso
    /// está recolhido ou além do Lote.
    pub fn posicao(self, projecao: &Projecao) -> Option<(usize, Option<usize>)> {
        match self.visivel(projecao) {
            Self::No(item) => Some((projecao.no_do_item(item)?, None)),
            Self::Campo(item) => projecao.campo_do_item(item).map(|(no, campo)| (no, Some(campo))),
            Self::Mais(item) => projecao.nos().iter().enumerate().find_map(|(indice, no)| {
                // Só a linha dos Campos ocultos pode vir depois dela.
                let mut do_fim = no.campos.clone().rev().take(2).filter(|_| no.item == Some(item));
                let campo = do_fim
                    .find(|&campo| matches!(projecao.campos()[campo].linha, Linha::Mais { .. }))?;
                Some((indice, Some(campo)))
            }),
            Self::Ocultos(item) => {
                let no = projecao.no_do_item(item)?;
                let ultimo = projecao.nos()[no].campos.clone().next_back()?;
                matches!(projecao.campos()[ultimo].linha, Linha::Ocultos { .. })
                    .then_some((no, Some(ultimo)))
            }
        }
    }

    /// O mesmo alvo em outra versão do Documento.
    pub fn acompanhar(
        self,
        antigo: &Conteudo,
        novo: &Conteudo,
        mudancas: &[Mudanca],
    ) -> Option<Self> {
        let item = acompanhar(self.item(), antigo, novo, mudancas)?;
        Some(match self {
            Self::No(_) => Self::No(item),
            Self::Campo(_) => Self::Campo(item),
            Self::Mais(_) => Self::Mais(item),
            Self::Ocultos(_) => Self::Ocultos(item),
        })
    }

    /// O alvo que mostra o mesmo item, se o seu Nó virou Campo, ou o contrário, ou se o Nó já não tem
    /// Campos ocultos.
    pub fn no_lugar(self, projecao: &Projecao) -> Self {
        let outro = match self {
            Self::No(item) => Self::Campo(item),
            Self::Campo(item) | Self::Ocultos(item) => Self::No(item),
            Self::Mais(_) => return self,
        };
        let trocou = self.posicao(projecao).is_none() && outro.posicao(projecao).is_some();
        if trocou { outro } else { self }
    }

    /// O alvo vizinho. Ausente se não há nada nessa direção.
    pub fn vizinho(self, projecao: &Projecao, direcao: Direcao) -> Option<Self> {
        let (no, campo) = self.posicao(projecao)?;
        let campos = projecao.nos()[no].campos.clone();
        // Os Nós do mesmo Campo vêm em sequência, e se passa de um ao outro.
        let irmao = |outro: usize| {
            let pai = projecao.campo_pai(no)?;
            projecao.campos()[pai].filhos.contains(&outro).then_some(outro)
        };
        let primeira = |no: usize| Self::em(projecao, no, projecao.nos()[no].campos.clone().next());
        let ultima =
            |no: usize| Self::em(projecao, no, projecao.nos()[no].campos.clone().next_back());
        match (direcao, campo) {
            (Direcao::Acima, Some(campo)) if campo > campos.start => {
                Self::em(projecao, no, Some(campo - 1))
            }
            (Direcao::Acima, _) => ultima(irmao(no.checked_sub(1)?)?),
            (Direcao::Abaixo, Some(campo)) if campo + 1 < campos.end => {
                Self::em(projecao, no, Some(campo + 1))
            }
            (Direcao::Abaixo | Direcao::Dentro, None) if !campos.is_empty() => primeira(no),
            (Direcao::Abaixo, _) => primeira(irmao(no + 1)?),
            (Direcao::Dentro, campo) => {
                let filhos = projecao.campos()[campo?].filhos.clone();
                (!filhos.is_empty()).then(|| primeira(filhos.start))?
            }
            (Direcao::Fora, _) => {
                let pai = projecao.campo_pai(no)?;
                Self::em(projecao, projecao.no_do_campo(pai), Some(pai))
            }
        }
    }
}
