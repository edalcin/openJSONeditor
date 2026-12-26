//! Linhas e colunas da Visão em Tabela: uma linha por objeto de um array, uma coluna por chave.

use crate::{analise::Tipo, conteudo::Conteudo, projecao::so_de_objetos};
use std::{collections::HashMap, ops::Range};

/// Quanto um valor conta para a largura da sua coluna, em caracteres.
pub const LARGURA_MAXIMA: usize = 40;
/// Largura de um resumo, como `{12 chaves}`.
const LARGURA_DO_RESUMO: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coluna {
    /// Chave sem aspas nem escapes.
    pub nome: String,
    /// Zero, salvo nas colunas das chaves repetidas no mesmo objeto.
    pub repeticao: usize,
    /// Tipo que um valor novo recebe: o mais comum entre os que se digitam.
    pub tipo: Tipo,
    /// Do maior valor, em caracteres, até [`LARGURA_MAXIMA`].
    pub largura: usize,
    /// Dá para criar a chave em um objeto que não a tem.
    pub criavel: bool,
}

/// Um Campo que existe. Uma chave ausente não tem célula.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Celula {
    pub coluna: usize,
    pub item: usize,
}

#[derive(Clone, Debug)]
struct Linha {
    item: usize,
    celulas: Range<usize>,
}

/// Lugar na Tabela. Sem coluna, é a linha inteira.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lugar {
    pub linha: usize,
    pub coluna: Option<usize>,
}

/// O que a Tabela mostra de uma versão do Documento.
#[derive(Clone, Debug)]
pub struct Tabela {
    array: usize,
    colunas: Vec<Coluna>,
    linhas: Vec<Linha>,
    /// Na ordem do Texto. Só as que existem, porque os objetos podem não ter chaves em comum.
    celulas: Vec<Celula>,
}

/// O que se sabe de uma chave enquanto as linhas são lidas.
struct Nome<'a> {
    escrito: &'a str,
    /// Uma coluna para cada repetição no mesmo objeto.
    colunas: Vec<usize>,
    /// Última linha com a chave, e quantas vezes ela já apareceu nela.
    linha: usize,
    vezes: usize,
}

/// Quantos valores de cada tipo que se digita uma coluna tem.
#[derive(Clone, Copy, Default)]
struct Contagem {
    textos: usize,
    numeros: usize,
    booleanos: usize,
}

impl Contagem {
    fn contar(&mut self, tipo: Tipo) {
        match tipo {
            Tipo::Texto => self.textos += 1,
            Tipo::Numero => self.numeros += 1,
            Tipo::Booleano => self.booleanos += 1,
            Tipo::Nulo | Tipo::Objeto | Tipo::Array => {}
        }
    }

    /// Texto, se empatar.
    fn mais_comum(self) -> Tipo {
        let Self { textos, numeros, booleanos } = self;
        if numeros > textos && numeros > booleanos {
            Tipo::Numero
        } else if booleanos > textos && booleanos > numeros {
            Tipo::Booleano
        } else {
            Tipo::Texto
        }
    }
}

impl Tabela {
    /// Ausente se o item não é um array com só objetos.
    pub fn nova(conteudo: &Conteudo, array: usize) -> Option<Self> {
        let estrutura = conteudo.estrutura();
        if !e_de_objetos(conteudo, array) {
            return None;
        }
        let (mut colunas, mut contagens) = (Vec::<Coluna>::new(), Vec::<Contagem>::new());
        let (mut linhas, mut celulas) = (Vec::new(), Vec::new());
        let mut nomes: Vec<Nome> = Vec::new();
        let mut por_nome: HashMap<String, usize> = HashMap::new();
        // Os objetos costumam ter as mesmas chaves na mesma ordem.
        let (mut da_anterior, mut desta) = (Vec::<usize>::new(), Vec::<usize>::new());
        for (linha, objeto) in estrutura.filhos(array).enumerate() {
            let inicio = celulas.len();
            for (posicao, item) in estrutura.filhos(objeto).enumerate() {
                let escrito = conteudo.chave_escrita(item).unwrap_or_default();
                let previsto = da_anterior.get(posicao).copied();
                let nome = previsto.filter(|&nome| nomes[nome].escrito == escrito);
                let nome = nome.unwrap_or_else(|| {
                    let chave: String = conteudo.chave(item).collect();
                    *por_nome.entry(chave).or_insert_with(|| {
                        nomes.push(Nome { escrito, colunas: vec![], linha, vezes: 0 });
                        nomes.len() - 1
                    })
                });
                desta.push(nome);
                let nome = &mut nomes[nome];
                if nome.linha != linha {
                    (nome.linha, nome.vezes) = (linha, 0);
                }
                let repeticao = nome.vezes;
                nome.vezes += 1;
                if repeticao == nome.colunas.len() {
                    nome.colunas.push(colunas.len());
                    let nome: String = conteudo.chave(item).collect();
                    let largura = nome.chars().take(LARGURA_MAXIMA).count();
                    // Cabe o número da repetição, como em `nome (2)`.
                    let largura = largura + if repeticao > 0 { 5 } else { 0 };
                    let criavel = repeticao == 0 && conteudo.chave_editavel(item).is_some();
                    colunas.push(Coluna { nome, repeticao, tipo: Tipo::Texto, largura, criavel });
                    contagens.push(Contagem::default());
                }
                let coluna = nome.colunas[repeticao];
                contagens[coluna].contar(conteudo.item(item).tipo);
                let largura = &mut colunas[coluna].largura;
                *largura = (*largura).max(largura_do_valor(conteudo, item));
                celulas.push(Celula { coluna, item });
            }
            linhas.push(Linha { item: objeto, celulas: inicio..celulas.len() });
            std::mem::swap(&mut da_anterior, &mut desta);
            desta.clear();
        }
        for (coluna, contagem) in colunas.iter_mut().zip(contagens) {
            coluna.tipo = contagem.mais_comum();
        }
        Some(Self { array, colunas, linhas, celulas })
    }

    pub fn array(&self) -> usize {
        self.array
    }

    /// Na ordem em que as chaves aparecem pela primeira vez.
    pub fn colunas(&self) -> &[Coluna] {
        &self.colunas
    }

    pub fn quantas_linhas(&self) -> usize {
        self.linhas.len()
    }

    /// O objeto da linha.
    pub fn objeto(&self, linha: usize) -> Option<usize> {
        self.linhas.get(linha).map(|linha| linha.item)
    }

    /// As células que a linha tem, na ordem do Texto.
    pub fn celulas(&self, linha: usize) -> &[Celula] {
        self.linhas.get(linha).map_or(&[], |linha| &self.celulas[linha.celulas.clone()])
    }

    /// O Campo da célula. Ausente se o objeto não tem a chave.
    pub fn campo(&self, linha: usize, coluna: usize) -> Option<usize> {
        let celula = self.celulas(linha).iter().find(|celula| celula.coluna == coluna)?;
        Some(celula.item)
    }

    /// Onde está o objeto ou o Campo, ou a célula que contém o item.
    pub fn lugar(&self, conteudo: &Conteudo, item: usize) -> Option<Lugar> {
        let linha = self.linhas.partition_point(|linha| linha.item <= item).checked_sub(1)?;
        let objeto = self.linhas[linha].item;
        if item != objeto && !conteudo.estrutura().dentro(objeto).contains(&item) {
            return None;
        }
        let celulas = self.celulas(linha);
        let celula = celulas.partition_point(|celula| celula.item <= item).checked_sub(1);
        Some(Lugar { linha, coluna: celula.map(|celula| celulas[celula].coluna) })
    }

    /// Onde está a posição do Texto, inclusive nas bordas.
    pub fn lugar_da_posicao(&self, conteudo: &Conteudo, posicao: usize) -> Option<Lugar> {
        let trecho = |item| conteudo.item(item).trecho();
        let linha = self.linhas.partition_point(|linha| trecho(linha.item).start <= posicao);
        let linha = linha.checked_sub(1)?;
        if posicao > trecho(self.linhas[linha].item).end {
            return None;
        }
        let celulas = self.celulas(linha);
        let celula = celulas.partition_point(|celula| trecho(celula.item).start <= posicao);
        let celula = celula.checked_sub(1).map(|celula| celulas[celula]);
        let celula = celula.filter(|celula| posicao <= trecho(celula.item).end);
        Some(Lugar { linha, coluna: celula.map(|celula| celula.coluna) })
    }
}

/// De que array um item faz parte, para a Tabela o seguir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoItem {
    /// O array só de objetos mais próximo que contém o item, ou o próprio item.
    DeObjetos(usize),
    /// Só há arrays que a Tabela não mostra.
    DeOutros,
    ForaDeArrays,
}

pub fn array_do_item(conteudo: &Conteudo, item: usize) -> DoItem {
    let mut ha_outros = false;
    for acima in std::iter::successors(Some(item), |&item| conteudo.estrutura().pai(item)) {
        if e_de_objetos(conteudo, acima) {
            return DoItem::DeObjetos(acima);
        }
        ha_outros |= conteudo.item(acima).tipo == Tipo::Array;
    }
    if ha_outros { DoItem::DeOutros } else { DoItem::ForaDeArrays }
}

/// O primeiro array só de objetos, na ordem do Texto.
pub fn primeiro_array(conteudo: &Conteudo) -> Option<usize> {
    (0..conteudo.estrutura().quantos_itens()).find(|&item| e_de_objetos(conteudo, item))
}

/// Um array vazio não diz de que é.
fn e_de_objetos(conteudo: &Conteudo, item: usize) -> bool {
    let estrutura = conteudo.estrutura();
    conteudo.item(item).tipo == Tipo::Array
        && !estrutura.dentro(item).is_empty()
        && so_de_objetos(estrutura, item)
}

fn largura_do_valor(conteudo: &Conteudo, item: usize) -> usize {
    match conteudo.item(item).tipo {
        Tipo::Objeto | Tipo::Array => LARGURA_DO_RESUMO,
        Tipo::Texto => {
            // As aspas não aparecem, salvo em um texto vazio.
            let letras = conteudo.valor(item).chars().take(LARGURA_MAXIMA + 2).count();
            letras.saturating_sub(2).max(2)
        }
        _ => conteudo.valor(item).chars().take(LARGURA_MAXIMA).count(),
    }
}
