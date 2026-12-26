//! Projeção do Documento em Nós, Campos e Conexões.

use crate::{
    analise::{Estrutura, Tipo, TipoDeAviso},
    conteudo::{Conteudo, Mudanca, acompanhar},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// Campos de um Nó, ou Nós de um array de objetos, que cada Lote acrescenta.
pub const LOTE: usize = 100;

/// Nomes de chave que o Diagrama não mostra, sem escapes.
pub type ChavesOcultas = Arc<BTreeSet<String>>;

/// Quantos Nós são criados entre duas consultas ao sinal de cancelamento.
const NOS_POR_CONSULTA: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoDeNo {
    /// Objeto, com um Campo por chave.
    Objeto,
    /// Nó de lista, com um Campo por item.
    Lista,
    /// Nó raiz com uma linha sem chave, ou sem linha alguma.
    Raiz,
    /// Substitui os Nós além do Lote. Tem só a linha que mostra o próximo.
    Mais,
}

/// De onde vem o nome de um Nó.
#[derive(Clone, Copy, Debug)]
enum Base {
    /// Nome do Documento.
    Raiz,
    /// Chave deste item.
    Chave(u32),
    /// Índice em um Nó de lista.
    Indice(u32),
}

#[derive(Clone, Debug)]
pub struct No {
    pub tipo: TipoDeNo,
    /// Objeto ou array representado. No Nó "mais", o array que ele continua. Ausente no Nó raiz de
    /// um Documento vazio.
    pub item: Option<usize>,
    pub pai: Option<usize>,
    pub profundidade: usize,
    /// Índices em [`Projecao::campos`].
    pub campos: Range<usize>,
    /// Todos os Nós ligados aos seus Campos, em ordem.
    pub filhos: Range<usize>,
    /// Posição na paleta de cores, sem limite. Ausente no Nó raiz.
    pub cor: Option<usize>,
    /// Itens dos seus Campos ocultos, como índices em `Projecao::ocultos`.
    ocultos: Range<usize>,
    base: Base,
    /// Índice do objeto, que acompanha o nome: `orders[0]`.
    indice: Option<u32>,
    /// Item da chave mais próxima acima do Nó.
    origem: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Linha {
    /// Um valor do Documento. Em objeto ou array, `quantos` itens ele contém.
    Valor {
        item: usize,
        quantos: usize,
    },
    /// Mostra o próximo Lote. Faltam `quantos`.
    Mais {
        quantos: usize,
    },
    /// Fica no fim do Nó que tem `quantos` Campos ocultos.
    Ocultos {
        quantos: usize,
    },
    DocumentoVazio,
}

#[derive(Clone, Debug)]
pub struct Campo {
    pub linha: Linha,
    /// Nós ligados a este Campo.
    pub filhos: Range<usize>,
    /// Os Nós ligados estão escondidos.
    pub recolhido: bool,
}

/// Limites de um Documento com Diagrama fluido.
pub const TAMANHO_FLUIDO: usize = 5 * 1024 * 1024;
pub const NOS_FLUIDOS: usize = 50_000;

/// Motivo de o Diagrama não ser gerado ao abrir o Documento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limite {
    /// Passa de [`PROFUNDIDADE_MAXIMA`] níveis.
    ///
    /// [`PROFUNDIDADE_MAXIMA`]: crate::analise::PROFUNDIDADE_MAXIMA
    Profundidade,
    /// O Texto passa de [`TAMANHO_FLUIDO`].
    Tamanho,
    /// Há mais de [`NOS_FLUIDOS`] Nós.
    Nos,
}

impl Limite {
    /// O primeiro limite que o Documento ultrapassa.
    pub fn de(conteudo: &Conteudo) -> Option<Self> {
        let avisos = conteudo.estrutura().avisos();
        if avisos.iter().any(|aviso| aviso.tipo == TipoDeAviso::MuitoProfundo) {
            Some(Self::Profundidade)
        } else if conteudo.texto().len() > TAMANHO_FLUIDO {
            Some(Self::Tamanho)
        } else if contar_nos(conteudo) > NOS_FLUIDOS {
            Some(Self::Nos)
        } else {
            None
        }
    }
}

/// Quantos Nós o Diagrama teria com todos os Lotes abertos, sem contar os Nós "mais".
pub fn contar_nos(conteudo: &Conteudo) -> usize {
    let estrutura = conteudo.estrutura();
    let Some(raiz) = estrutura.raiz() else { return 1 };
    let mut nos = 1;
    for item in 0..estrutura.quantos_itens() {
        let mut filhos = estrutura.filhos(item).peekable();
        match estrutura.item(item).tipo {
            _ if filhos.peek().is_none() => {}
            Tipo::Array if so_de_objetos(estrutura, item) => {
                // Um objeto vazio só tem Nó próprio dentro de um array desses.
                nos += filhos.filter(|&objeto| estrutura.filhos(objeto).next().is_none()).count();
            }
            // Este é o próprio Nó raiz, já contado.
            _ if item == raiz => {}
            _ => nos += 1,
        }
    }
    nos
}

pub(crate) fn so_de_objetos(estrutura: &Estrutura, array: usize) -> bool {
    estrutura.filhos(array).all(|item| estrutura.item(item).tipo == Tipo::Objeto)
}

/// Nós em ordem de profundidade. O pai vem sempre antes dos filhos.
#[derive(Clone, Debug)]
pub struct Projecao {
    conteudo: Arc<Conteudo>,
    nos: Vec<No>,
    campos: Vec<Campo>,
    ocultas: ChavesOcultas,
    /// Itens dos Campos ocultos dos Nós, em sequência para cada um.
    ocultos: Vec<usize>,
}

/// Informa se a chave do item é uma das ocultas.
fn oculto(conteudo: &Conteudo, ocultas: &BTreeSet<String>, item: usize) -> bool {
    !ocultas.is_empty()
        && conteudo.item(item).chave.is_some()
        && ocultas.contains(&conteudo.chave(item).collect::<String>())
}

/// O que o usuário abriu e escondeu no Diagrama, por item do Documento ou por
/// nome de chave.
#[derive(Clone, Debug, Default)]
pub struct Dobras {
    /// Lotes abertos além do primeiro.
    lotes: HashMap<usize, usize>,
    /// Itens cujo Campo está recolhido.
    recolhidos: HashSet<usize>,
    ocultas: ChavesOcultas,
}

impl Dobras {
    /// Mostra mais um Lote do objeto ou array.
    pub fn abrir(&mut self, item: usize) {
        *self.lotes.entry(item).or_default() += 1;
    }

    /// Recolhe o Campo do item ou, se ele já está recolhido, o expande.
    pub fn alternar(&mut self, item: usize) {
        if !self.recolhidos.remove(&item) {
            self.recolhidos.insert(item);
        }
    }

    /// Troca as chaves ocultas.
    pub fn ocultar(&mut self, chaves: ChavesOcultas) {
        self.ocultas = chaves;
    }

    pub fn ocultas(&self) -> &ChavesOcultas {
        &self.ocultas
    }

    /// O último filho antes do limite, e a sua posição entre os que não estão ocultos. Ausente se
    /// ele está oculto.
    fn ultimo_filho(
        &self,
        conteudo: &Conteudo,
        aberto: usize,
        antes: impl Fn(usize) -> bool,
    ) -> Option<(usize, usize)> {
        let mut quantos = 0;
        let mut ultimo = None;
        for filho in conteudo.estrutura().filhos(aberto).take_while(|&filho| antes(filho)) {
            let visivel = !oculto(conteudo, &self.ocultas, filho);
            ultimo = visivel.then_some((quantos, filho));
            quantos += usize::from(visivel);
        }
        ultimo
    }

    /// Abre os Lotes que faltam para a posição do Texto aparecer, até `maximo` ao todo. Para em um
    /// Campo recolhido ou oculto. Informa se abriu algum.
    pub fn abrir_ate(&mut self, conteudo: &Conteudo, posicao: usize, maximo: usize) -> bool {
        let mut novos = Vec::new();
        let mut quantos = 0;
        let mut atual = conteudo.estrutura().raiz();
        while let Some(aberto) = atual.filter(|item| !self.recolhidos.contains(item)) {
            // Os itens estão em ordem: o que contém a posição é o último que começa antes dela.
            let antes = |filho| conteudo.item(filho).trecho().start <= posicao;
            let Some((indice, filho)) = self.ultimo_filho(conteudo, aberto, antes) else { break };
            if posicao > conteudo.item(filho).trecho().end {
                break;
            }
            let faltam =
                (indice / LOTE).saturating_sub(self.lotes.get(&aberto).copied().unwrap_or(0));
            if faltam > 0 {
                quantos += faltam;
                novos.push((aberto, indice / LOTE));
            }
            atual = Some(filho);
        }
        if quantos == 0 || quantos > maximo {
            return false;
        }
        self.lotes.extend(novos);
        true
    }

    /// Expande os Campos e abre os Lotes no caminho até o item, ou até o Campo oculto que o contém,
    /// e nada mais. Informa se mudou algo.
    pub fn abrir_caminho(&mut self, conteudo: &Conteudo, item: usize) -> bool {
        let mut mudou = false;
        let mut atual = conteudo.estrutura().raiz();
        while let Some(aberto) = atual.filter(|&aberto| aberto != item) {
            mudou |= self.recolhidos.remove(&aberto);
            let antes = |filho| filho <= item;
            let Some((indice, filho)) = self.ultimo_filho(conteudo, aberto, antes) else { break };
            let abertos = self.lotes.get(&aberto).copied().unwrap_or(0);
            if indice / LOTE > abertos {
                self.lotes.insert(aberto, indice / LOTE);
                mudou = true;
            }
            atual = Some(filho);
        }
        mudou
    }

    /// As mesmas dobras em outra versão do Documento.
    pub fn acompanhar(&self, antigo: &Conteudo, novo: &Conteudo, mudancas: &[Mudanca]) -> Self {
        let achar = |&item: &usize| acompanhar(item, antigo, novo, mudancas);
        Self {
            lotes: self
                .lotes
                .iter()
                .filter_map(|(item, &abertos)| Some((achar(item)?, abertos)))
                .collect(),
            recolhidos: self.recolhidos.iter().filter_map(achar).collect(),
            ocultas: self.ocultas.clone(),
        }
    }

    /// Quantos itens mostrar, de um total.
    fn limite(&self, item: usize, total: usize) -> usize {
        total.min(LOTE * (1 + self.lotes.get(&item).copied().unwrap_or(0)))
    }
}

/// Posição na paleta de cada chave que já deu origem a um Nó, pela ordem de aparição.
#[derive(Clone, Debug, Default)]
pub struct Cores(HashMap<String, usize>);

impl Projecao {
    /// Projeta o Documento. Devolve `None` se for cancelada.
    pub fn nova(
        conteudo: Arc<Conteudo>,
        dobras: &Dobras,
        cores: &mut Cores,
        cancelar: &AtomicBool,
    ) -> Option<Self> {
        let mut projecao = Self {
            conteudo,
            nos: Vec::new(),
            campos: Vec::new(),
            ocultas: dobras.ocultas.clone(),
            ocultos: Vec::new(),
        };
        projecao.criar_raiz();
        // Cada Nó acrescenta os seus filhos no fim, e por isso eles ficam em sequência.
        let mut atual = 0;
        while atual < projecao.nos.len() {
            if atual.is_multiple_of(NOS_POR_CONSULTA) && cancelar.load(Ordering::Relaxed) {
                return None;
            }
            projecao.preencher(atual, dobras);
            atual += 1;
        }
        projecao.colorir(cores);
        Some(projecao)
    }

    /// Só o Nó raiz, sem linhas: um Documento que ainda não teve uma versão sem Erro.
    pub fn sem_conteudo() -> Self {
        let mut projecao = Self {
            conteudo: Arc::default(),
            nos: Vec::new(),
            campos: Vec::new(),
            ocultas: Arc::default(),
            ocultos: Vec::new(),
        };
        projecao.criar_raiz();
        projecao
    }

    pub fn conteudo(&self) -> &Arc<Conteudo> {
        &self.conteudo
    }

    pub fn nos(&self) -> &[No] {
        &self.nos
    }

    pub fn campos(&self) -> &[Campo] {
        &self.campos
    }

    /// Nome do Nó, sem o índice, que vem à parte para nunca ser cortado. Ausente no Nó raiz, que
    /// leva o nome do Documento, e no Nó "mais".
    pub fn nome(&self, no: usize) -> Option<(String, String)> {
        let no = &self.nos[no];
        if no.pai.is_none() || no.tipo == TipoDeNo::Mais {
            return None;
        }
        let nome = match no.base {
            Base::Raiz => String::new(),
            // Nenhum nome é exibido com mais do que isto.
            Base::Chave(item) => self.conteudo.chave(item as usize).take(256).collect(),
            Base::Indice(indice) => indice.to_string(),
        };
        Some((nome, no.indice.map_or_else(String::new, |indice| format!("[{indice}]"))))
    }

    /// Nó mais interno que contém a posição do Texto, inclusive nas bordas. Vale o Nó raiz se nenhum a contém.
    pub fn no_da_posicao(&self, posicao: usize) -> usize {
        let contem = |no: &No| {
            let trecho = self.conteudo.item(no.item?).valor.intervalo();
            (no.tipo != TipoDeNo::Mais && trecho.start <= posicao && posicao <= trecho.end)
                .then_some(trecho.start)
        };
        let dentro = self.nos.iter().enumerate();
        let dentro = dentro.filter_map(|(indice, no)| Some((contem(no)?, indice)));
        dentro.max().map_or(0, |(_, indice)| indice)
    }

    /// Nó que representa o item.
    pub fn no_do_item(&self, item: usize) -> Option<usize> {
        self.nos.iter().position(|no| no.item == Some(item) && no.tipo != TipoDeNo::Mais)
    }

    /// Nó e Campo que mostram o item. Ausente se ele está além do Lote ou só tem um Nó.
    pub fn campo_do_item(&self, item: usize) -> Option<(usize, usize)> {
        let campo = self.campos.iter().position(
            |campo| matches!(campo.linha, Linha::Valor { item: do_campo, .. } if do_campo == item),
        )?;
        Some((self.no_do_campo(campo), campo))
    }

    /// Nó que contém o Campo.
    pub fn no_do_campo(&self, campo: usize) -> usize {
        // Os Campos de cada Nó vêm logo depois dos do anterior.
        self.nos.partition_point(|no| no.campos.end <= campo)
    }

    /// Campo do Nó que contém a posição do Texto. Em um Campo oculto, a linha que o conta.
    pub fn campo_da_posicao(&self, no: usize, posicao: usize) -> Option<usize> {
        let contem = |item: usize| {
            let trecho = self.conteudo.item(item).trecho();
            trecho.start <= posicao && posicao <= trecho.end
        };
        let No { campos, ocultos, .. } = &self.nos[no];
        let mostrado = campos.clone().find(|&campo| match self.campos[campo].linha {
            Linha::Valor { item, .. } => contem(item),
            _ => false,
        });
        mostrado.or_else(|| {
            let oculto = self.ocultos[ocultos.clone()].iter().any(|&item| contem(item));
            oculto.then(|| campos.end - 1)
        })
    }

    /// Objeto do Nó cuja linha "N Campos ocultos" conta o item, por ele ou por algo que o contém.
    /// Ausente se nada disso está oculto.
    pub fn oculto_em(&self, item: usize) -> Option<usize> {
        if self.ocultas.is_empty() {
            return None;
        }
        let estrutura = self.conteudo.estrutura();
        let mut aberto = estrutura.raiz()?;
        while aberto != item {
            let filho = estrutura.filhos(aberto).take_while(|&filho| filho <= item).last()?;
            if oculto(&self.conteudo, &self.ocultas, filho) {
                return Some(aberto);
            }
            aberto = filho;
        }
        None
    }

    /// O filho nesta posição entre os que não estão ocultos.
    pub fn filho_visivel(&self, item: usize, posicao: usize) -> Option<usize> {
        let filhos = self.conteudo.estrutura().filhos(item);
        filhos.filter(|&filho| !oculto(&self.conteudo, &self.ocultas, filho)).nth(posicao)
    }

    /// Itens que não aparecem por causa deste Campo: os que ele recolhe, os ocultos que ele conta ou
    /// os dos próximos Lotes.
    pub fn escondidos(&self, campo: usize) -> Vec<Range<usize>> {
        let estrutura = self.conteudo.estrutura();
        let inteiro = |item: usize| item..estrutura.dentro(item).end;
        let Campo { linha, recolhido, .. } = &self.campos[campo];
        match *linha {
            Linha::Valor { item, .. } if *recolhido => vec![estrutura.dentro(item)],
            Linha::Ocultos { .. } => {
                let no = &self.nos[self.no_do_campo(campo)];
                self.ocultos[no.ocultos.clone()].iter().map(|&item| inteiro(item)).collect()
            }
            Linha::Mais { .. } => {
                let no = self.no_do_campo(campo);
                let ultimo = match self.nos[no].tipo {
                    // O último Nó mostrado vem logo antes do Nó "mais".
                    TipoDeNo::Mais => self.nos[no - 1].item,
                    _ => match self.campos[campo - 1].linha {
                        Linha::Valor { item, .. } => Some(item),
                        _ => None,
                    },
                };
                let (Some(tudo), Some(ultimo)) = (self.nos[no].item, ultimo) else {
                    return Vec::new();
                };
                // Os ocultos já são contados na linha deles.
                let mut inicio = estrutura.dentro(ultimo).end;
                let mut trechos = Vec::new();
                for &item in &self.ocultos[self.nos[no].ocultos.clone()] {
                    if item >= inicio {
                        trechos.push(inicio..item);
                        inicio = inteiro(item).end;
                    }
                }
                trechos.push(inicio..estrutura.dentro(tudo).end);
                trechos
            }
            _ => Vec::new(),
        }
    }

    /// Campo ligado ao Nó. Ausente no Nó raiz.
    pub fn campo_pai(&self, no: usize) -> Option<usize> {
        let pai = self.nos[no].pai?;
        self.nos[pai].campos.clone().find(|&campo| self.campos[campo].filhos.contains(&no))
    }

    /// Para cada Nó, se ele é um ancestral do Nó dado, ele mesmo, ou parte do Campo dado. Sem Campo,
    /// tudo o que parte do Nó conta.
    pub fn relacionados(&self, no: usize, campo: Option<usize>) -> Vec<bool> {
        let mut relacionados = vec![false; self.nos.len()];
        match campo {
            Some(campo) => relacionados[self.campos[campo].filhos.clone()].fill(true),
            None => relacionados[no] = true,
        }
        // O pai vem sempre antes dos filhos.
        for filho in no + 1..self.nos.len() {
            let do_pai = self.nos[filho].pai.is_some_and(|pai| relacionados[pai]);
            relacionados[filho] |= do_pai;
        }
        let mut ancestral = Some(no);
        while let Some(atual) = ancestral {
            relacionados[atual] = true;
            ancestral = self.nos[atual].pai;
        }
        relacionados
    }

    fn criar_raiz(&mut self) {
        let item = self.conteudo.estrutura().raiz();
        let tipo = match item.map(|item| self.conteudo.item(item).tipo) {
            Some(Tipo::Objeto) if self.quantos(0) > 0 => TipoDeNo::Objeto,
            Some(Tipo::Array) if self.quantos(0) > 0 && !self.so_de_objetos(0) => TipoDeNo::Lista,
            _ => TipoDeNo::Raiz,
        };
        self.nos.push(No {
            tipo,
            item,
            pai: None,
            profundidade: 0,
            campos: 0..0,
            filhos: 0..0,
            cor: None,
            ocultos: 0..0,
            base: Base::Raiz,
            indice: None,
            origem: None,
        });
    }

    fn quantos(&self, item: usize) -> usize {
        self.conteudo.estrutura().filhos(item).count()
    }

    fn so_de_objetos(&self, array: usize) -> bool {
        so_de_objetos(self.conteudo.estrutura(), array)
    }

    /// Cria os Campos do Nó e os Nós ligados a eles.
    fn preencher(&mut self, no: usize, dobras: &Dobras) {
        let conteudo = self.conteudo.clone();
        let No { tipo, item, base, origem, .. } = self.nos[no];
        let primeiro_campo = self.campos.len();
        let primeiro_filho = self.nos.len();
        let primeiro_oculto = self.ocultos.len();
        match (tipo, item) {
            (TipoDeNo::Mais, Some(array)) => {
                let quantos = self.quantos(array);
                self.linha_mais(quantos - dobras.limite(array, quantos));
            }
            (_, None) => self.sem_filhos(Linha::DocumentoVazio),
            (TipoDeNo::Raiz, Some(item)) => self.campo(no, item, Base::Raiz, None, None, dobras),
            (TipoDeNo::Objeto, Some(objeto)) => {
                let (ocultos, visiveis): (Vec<usize>, Vec<usize>) = conteudo
                    .estrutura()
                    .filhos(objeto)
                    .partition(|&item| oculto(&conteudo, &dobras.ocultas, item));
                let quantos = visiveis.len();
                let limite = dobras.limite(objeto, quantos);
                for &item in &visiveis[..limite] {
                    let chave = item as u32;
                    self.campo(no, item, Base::Chave(chave), None, Some(chave), dobras);
                }
                self.linha_mais(quantos - limite);
                if !ocultos.is_empty() {
                    self.sem_filhos(Linha::Ocultos { quantos: ocultos.len() });
                    self.ocultos.extend(ocultos);
                }
            }
            (TipoDeNo::Lista, Some(lista)) => {
                let quantos = self.quantos(lista);
                let limite = dobras.limite(lista, quantos);
                let itens = conteudo.estrutura().filhos(lista).take(limite);
                for (indice, item) in (0..).zip(itens) {
                    // Um objeto leva o nome da lista e o índice; um array, só o índice.
                    let (base, indice) = match conteudo.item(item).tipo {
                        Tipo::Objeto => (base, Some(indice)),
                        _ => (Base::Indice(indice), None),
                    };
                    self.campo(no, item, base, indice, origem, dobras);
                }
                self.linha_mais(quantos - limite);
            }
        }
        self.nos[no].campos = primeiro_campo..self.campos.len();
        self.nos[no].filhos = primeiro_filho..self.nos.len();
        self.nos[no].ocultos = primeiro_oculto..self.ocultos.len();
    }

    fn sem_filhos(&mut self, linha: Linha) {
        self.campos.push(Campo { linha, filhos: 0..0, recolhido: false });
    }

    fn linha_mais(&mut self, quantos: usize) {
        if quantos > 0 {
            self.sem_filhos(Linha::Mais { quantos });
        }
    }

    /// Acrescenta o Campo do item e os Nós que ele contém.
    fn campo(
        &mut self,
        no: usize,
        item: usize,
        base: Base,
        indice: Option<u32>,
        origem: Option<u32>,
        dobras: &Dobras,
    ) {
        let conteudo = self.conteudo.clone();
        let quantos = self.quantos(item);
        let recolhido = quantos > 0 && dobras.recolhidos.contains(&item);
        let primeiro = self.nos.len();
        let filho = |tipo, item, indice| No {
            tipo,
            item: Some(item),
            pai: Some(no),
            profundidade: self.nos[no].profundidade + 1,
            campos: 0..0,
            filhos: 0..0,
            cor: None,
            ocultos: 0..0,
            base,
            indice,
            origem,
        };
        let mut novos = Vec::new();
        match conteudo.item(item).tipo {
            _ if quantos == 0 || recolhido => {}
            Tipo::Objeto => novos.push(filho(TipoDeNo::Objeto, item, indice)),
            _ if self.so_de_objetos(item) => {
                let limite = dobras.limite(item, quantos);
                let objetos = conteudo.estrutura().filhos(item).take(limite);
                novos.extend(
                    (0..).zip(objetos).map(|(i, item)| filho(TipoDeNo::Objeto, item, Some(i))),
                );
                if quantos > limite {
                    novos.push(filho(TipoDeNo::Mais, item, None));
                }
            }
            _ => novos.push(filho(TipoDeNo::Lista, item, indice)),
        }
        self.nos.append(&mut novos);
        let filhos = if self.nos.len() == primeiro { 0..0 } else { primeiro..self.nos.len() };
        self.campos.push(Campo { linha: Linha::Valor { item, quantos }, filhos, recolhido });
    }

    /// Dá a cada Nó a cor da sua chave de origem, na ordem em que as chaves aparecem no Texto.
    fn colorir(&mut self, cores: &mut Cores) {
        let mut por_origem: HashMap<Option<u32>, usize> = HashMap::new();
        let mut origens: Vec<Option<u32>> = self.nos[1..].iter().map(|no| no.origem).collect();
        origens.sort_unstable();
        origens.dedup();
        for origem in origens {
            let chave: String = origem
                .map_or_else(String::new, |item| self.conteudo.chave(item as usize).collect());
            let proxima = cores.0.len();
            por_origem.insert(origem, *cores.0.entry(chave).or_insert(proxima));
        }
        for no in &mut self.nos[1..] {
            no.cor = por_origem.get(&no.origem).copied();
        }
    }
}
