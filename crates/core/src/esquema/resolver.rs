//! Troca cada `$ref` pelo que ele aponta, em um texto novo.

use super::{
    FalhaAoCriar, Fonte, MotivoDoProblema, Origem, TipoDeAvisoDoEsquema,
    carga::{Carga, DADOS, Referencia, antigo},
    com_pilha, endereco,
    escrita::Escrita,
    valor::Localizador,
};
use crate::{analise::Tipo, conteudo::Conteudo, edicao::entre_aspas};
use jsonschema::Draft;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::atomic::AtomicBool,
};

/// Quantas referências seguidas são aceitas, cada uma apontando só para outra.
const REFERENCIAS_SEGUIDAS: usize = 512;

/// Palavras que não mudam o que o schema aceita, e por isso podem ficar ao lado do que foi embutido.
const NEUTRAS: [&str; 16] = [
    "$anchor",
    "$comment",
    "$defs",
    "$dynamicAnchor",
    "$id",
    "$recursiveAnchor",
    "$schema",
    "default",
    "definitions",
    "deprecated",
    "description",
    "examples",
    "id",
    "readOnly",
    "title",
    "writeOnly",
];
/// Só servem a referências, que depois não existem mais.
const ANCORAS: [&str; 3] = ["$anchor", "$dynamicAnchor", "$recursiveAnchor"];

/// O Documento sem as referências que puderam ser resolvidas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolvido {
    pub texto: String,
    /// Quantas `$ref` remotas ficaram.
    pub remotas: usize,
}

/// Um lugar em um dos arquivos: o número dele e o ponteiro.
type Lugar = (usize, String);

#[derive(Clone)]
enum Destino {
    Embutir(Lugar),
    /// O que escrever no `$ref`.
    Manter(String),
}

/// Um item de um dos arquivos, pronto para ser escrito.
#[derive(Clone)]
struct Parte {
    arquivo: usize,
    item: usize,
    ponteiro: String,
    /// O valor é um mapa de nomes para schemas.
    mapa: bool,
    /// Não está no lugar original.
    embutida: bool,
}

enum Valor {
    Parte(Parte),
    /// Copiado sem procurar referências.
    Dado(Parte),
    Referencia(String),
    /// Itens de um `allOf`.
    Todos(Vec<Valor>),
}

struct Membro {
    nome: String,
    /// Com aspas e escapes.
    escrita: String,
    valor: Valor,
}

impl Membro {
    fn novo(nome: &str, valor: Valor) -> Self {
        Self { nome: nome.to_owned(), escrita: entre_aspas(nome), valor }
    }
}

enum Forma {
    Objeto(Vec<Membro>),
    Outra(Parte),
}

struct Resolucao<'a> {
    carga: &'a Carga<'a>,
    localizadores: Vec<Localizador<'a>>,
    /// Referências do objeto em cada lugar.
    por_objeto: HashMap<Lugar, Vec<usize>>,
    /// Para onde cada referência aponta. Ausente se ela é remota.
    alvos: Vec<Option<Lugar>>,
    /// Alvos que levam a si mesmos.
    recursivos: HashSet<Lugar>,
    /// Nomes dados aos recursivos que não têm lugar no Documento, na ordem em que apareceram.
    nomes: HashMap<Lugar, String>,
    novos: Vec<(String, Lugar)>,
    usados: HashSet<String>,
    /// Chave do topo em que eles entram. Ausente se o topo não é um objeto.
    definicoes: Option<&'static str>,
}

/// Troca as referências do schema. As recursivas e as remotas ficam.
pub fn resolver(
    origem: &Origem,
    fonte: &Fonte,
    cancelar: &AtomicBool,
) -> Result<Resolvido, FalhaAoCriar> {
    com_pilha(|| {
        let mut carga = Carga::nova(fonte);
        carga.ler_tudo(origem)?;
        if carga.referencias.is_empty() {
            return Err(FalhaAoCriar::SemReferencia);
        }
        let remota = |tipo| matches!(tipo, &TipoDeAvisoDoEsquema::ReferenciaRemota(_));
        let remotas = carga.avisos.iter().filter(|aviso| remota(&aviso.tipo)).count();
        let texto = Resolucao::nova(&carga)?.escrever(cancelar)?;
        Ok(Resolvido { texto, remotas })
    })
    .unwrap_or(Err(FalhaAoCriar::Interna))
}

/// Ponteiro em que tudo o que está dentro de um lugar fica junto na ordem.
fn ordenavel(ponteiro: &str) -> String {
    ponteiro.replace('/', "\0")
}

impl<'a> Resolucao<'a> {
    fn nova(carga: &'a Carga<'a>) -> Result<Self, FalhaAoCriar> {
        let conteudos = carga.arquivos.iter().map(|arquivo| &arquivo.conteudo);
        let mut por_objeto: HashMap<Lugar, Vec<usize>> = HashMap::new();
        for (indice, referencia) in carga.referencias.iter().enumerate() {
            let lugar = (referencia.arquivo, referencia.ponteiro.clone());
            por_objeto.entry(lugar).or_default().push(indice);
        }
        let mut resolucao = Self {
            carga,
            localizadores: conteudos.map(Localizador::novo).collect(),
            por_objeto,
            alvos: Vec::new(),
            recursivos: HashSet::new(),
            nomes: HashMap::new(),
            novos: Vec::new(),
            usados: HashSet::new(),
            definicoes: None,
        };
        for (indice, referencia) in carga.referencias.iter().enumerate() {
            let alvo = resolucao.alvo(referencia);
            let falta = match &alvo {
                Some((arquivo, ponteiro)) => {
                    resolucao.localizadores[*arquivo].exato(ponteiro).is_none()
                }
                None => carga.recursos.contains_key(&referencia.alvo),
            };
            if falta {
                let motivo = MotivoDoProblema::ReferenciaSemAlvo;
                return Err(FalhaAoCriar::Problema(carga.problema_em(indice, motivo)));
            }
            resolucao.alvos.push(alvo);
        }
        resolucao.recursivos = resolucao.achar_recursivos();
        Ok(resolucao)
    }

    /// Ausente se a referência é remota ou se a âncora dela não existe.
    fn alvo(&mut self, referencia: &Referencia) -> Option<Lugar> {
        let (arquivo, base) = self.carga.recursos.get(&referencia.alvo)?.clone();
        let fragmento = referencia.fragmento.as_deref().unwrap_or_default();
        if fragmento.starts_with('/') {
            return Some((arquivo, base + fragmento));
        }
        // Uma referência dinâmica vai ao schema mais externo com a mesma âncora. O do topo é sempre
        // o mais externo.
        if fragmento.is_empty() {
            let topo = (0, String::new());
            let dinamica = referencia.palavra == "$recursiveRef"
                && self.recursivo_no_topo(&(arquivo, base.clone()))
                && self.recursivo_no_topo(&topo);
            return Some(if dinamica { topo } else { (arquivo, base) });
        }
        let ancora = |uri: &str| self.carga.ancoras.get(&(uri.to_owned(), fragmento.to_owned()));
        let achada = ancora(&referencia.alvo)?;
        let do_topo = ancora(&self.carga.uri).filter(|do_topo| {
            referencia.palavra == "$dynamicRef" && achada.dinamica && do_topo.dinamica
        });
        Some(do_topo.unwrap_or(achada).lugar.clone())
    }

    fn recursivo_no_topo(&mut self, (arquivo, ponteiro): &Lugar) -> bool {
        let conteudo = &self.carga.arquivos[*arquivo].conteudo;
        let localizador = &mut self.localizadores[*arquivo];
        let item = localizador.exato(ponteiro);
        let ancora = item.filter(|&item| conteudo.item(item).tipo == Tipo::Objeto);
        let ancora = ancora.and_then(|item| localizador.filho(item, "$recursiveAnchor"));
        ancora.is_some_and(|ancora| conteudo.valor(ancora) == "true")
    }

    /// Os alvos em um ciclo: componentes fortemente conexos do grafo de alvos, pelo algoritmo de
    /// Kosaraju, sem recursão.
    fn achar_recursivos(&self) -> HashSet<Lugar> {
        let mut numeros: BTreeMap<&Lugar, usize> = BTreeMap::new();
        for alvo in self.alvos.iter().flatten() {
            let proximo = numeros.len();
            numeros.entry(alvo).or_insert(proximo);
        }
        let mut lugares: Vec<(usize, &Lugar)> =
            numeros.iter().map(|(lugar, numero)| (*numero, *lugar)).collect();
        lugares.sort_unstable_by_key(|(numero, _)| *numero);

        let mut em_ordem: BTreeMap<(usize, String), Vec<usize>> = BTreeMap::new();
        for (referencia, alvo) in self.carga.referencias.iter().zip(&self.alvos) {
            if let Some(alvo) = alvo {
                let lugar = (referencia.arquivo, ordenavel(&referencia.ponteiro));
                em_ordem.entry(lugar).or_default().push(numeros[alvo]);
            }
        }
        let quantos = lugares.len();
        let mut vai: Vec<Vec<usize>> = Vec::with_capacity(quantos);
        let mut vem: Vec<Vec<usize>> = vec![Vec::new(); quantos];
        for (numero, (arquivo, ponteiro)) in &lugares {
            let ponteiro = ordenavel(ponteiro);
            let dentro =
                (*arquivo, format!("{ponteiro}\0"))..(*arquivo, format!("{ponteiro}\u{1}"));
            let mut destinos: Vec<usize> =
                em_ordem.range(dentro).flat_map(|(_, d)| d).copied().collect();
            destinos.extend(em_ordem.get(&(*arquivo, ponteiro)).into_iter().flatten());
            destinos.sort_unstable();
            destinos.dedup();
            for &destino in &destinos {
                vem[destino].push(*numero);
            }
            vai.push(destinos);
        }

        let mut ordem = Vec::with_capacity(quantos);
        let mut visto = vec![false; quantos];
        for inicio in 0..quantos {
            if std::mem::replace(&mut visto[inicio], true) {
                continue;
            }
            let mut pilha = vec![(inicio, 0)];
            while let Some((atual, proximo)) = pilha.last_mut() {
                let Some(&destino) = vai[*atual].get(*proximo) else {
                    ordem.push(*atual);
                    pilha.pop();
                    continue;
                };
                *proximo += 1;
                if !std::mem::replace(&mut visto[destino], true) {
                    pilha.push((destino, 0));
                }
            }
        }
        let mut recursivos = HashSet::new();
        let mut livre = vec![true; quantos];
        for &inicio in ordem.iter().rev() {
            if !std::mem::replace(&mut livre[inicio], false) {
                continue;
            }
            let mut grupo = vec![inicio];
            let mut lido = 0;
            while let Some(&atual) = grupo.get(lido) {
                lido += 1;
                for &origem in &vem[atual] {
                    if std::mem::replace(&mut livre[origem], false) {
                        grupo.push(origem);
                    }
                }
            }
            if grupo.len() > 1 || vai[inicio].contains(&inicio) {
                recursivos.extend(grupo.into_iter().map(|numero| lugares[numero].1.clone()));
            }
        }
        recursivos
    }

    fn conteudo(&self, arquivo: usize) -> &'a Conteudo {
        &self.carga.arquivos[arquivo].conteudo
    }

    fn versao(&self, arquivo: usize) -> Draft {
        self.carga.arquivos[arquivo].versao
    }

    fn escrever(mut self, cancelar: &AtomicBool) -> Result<String, FalhaAoCriar> {
        let raiz = self.conteudo(0).estrutura().raiz().expect("um schema vazio não é lido");
        let raiz =
            Parte { arquivo: 0, item: raiz, ponteiro: String::new(), mapa: false, embutida: false };
        let definicoes = if antigo(self.versao(0)) { "definitions" } else { "$defs" };
        if self.conteudo(0).item(raiz.item).tipo == Tipo::Objeto {
            self.definicoes = Some(definicoes);
        }
        let mut escrita = Escrita::nova(cancelar);
        let mut membros = match self.forma(&raiz, 0)? {
            Forma::Objeto(membros) => membros,
            Forma::Outra(parte) => {
                self.escrever_outra(&parte, &mut escrita)?;
                return escrita.terminar();
            }
        };
        // As definições vão por último, porque só então se sabe quais entram nelas.
        let posicao = membros.iter().position(|membro| membro.nome == definicoes);
        let proprias = match posicao.map(|posicao| membros.remove(posicao).valor) {
            Some(Valor::Parte(parte)) => match self.forma(&parte, 0)? {
                Forma::Objeto(proprias) => proprias,
                Forma::Outra(_) => Vec::new(),
            },
            _ => Vec::new(),
        };
        self.usados.extend(proprias.iter().map(|membro| membro.nome.clone()));
        escrita.abrir('{')?;
        self.escrever_membros(&membros, &mut escrita)?;
        let mut abertas = posicao.is_some();
        if abertas {
            escrita.chave(&entre_aspas(definicoes))?;
            escrita.abrir('{')?;
            self.escrever_membros(&proprias, &mut escrita)?;
        }
        let mut proximo = 0;
        while let Some((nome, (arquivo, ponteiro))) = self.novos.get(proximo).cloned() {
            proximo += 1;
            if !std::mem::replace(&mut abertas, true) {
                escrita.chave(&entre_aspas(definicoes))?;
                escrita.abrir('{')?;
            }
            escrita.chave(&entre_aspas(&nome))?;
            let parte = self.parte_embutida((arquivo, ponteiro));
            self.escrever_parte(&parte, &mut escrita)?;
        }
        if abertas {
            escrita.fechar()?;
        }
        escrita.fechar()?;
        escrita.terminar()
    }

    fn parte_embutida(&mut self, (arquivo, ponteiro): Lugar) -> Parte {
        let item = self.localizadores[arquivo].exato(&ponteiro).expect("o alvo foi conferido");
        Parte { arquivo, item, ponteiro, mapa: false, embutida: true }
    }

    fn escrever_parte(&mut self, parte: &Parte, escrita: &mut Escrita) -> Result<(), FalhaAoCriar> {
        match self.forma(parte, 0)? {
            Forma::Objeto(membros) => {
                escrita.abrir('{')?;
                self.escrever_membros(&membros, escrita)?;
                escrita.fechar()
            }
            Forma::Outra(parte) => self.escrever_outra(&parte, escrita),
        }
    }

    /// Um array ou um valor simples.
    fn escrever_outra(&mut self, parte: &Parte, escrita: &mut Escrita) -> Result<(), FalhaAoCriar> {
        let conteudo = self.conteudo(parte.arquivo);
        if conteudo.item(parte.item).tipo != Tipo::Array || so_simples(conteudo, parte.item) {
            return copiar(conteudo, parte.item, escrita);
        }
        escrita.abrir('[')?;
        for (indice, item) in conteudo.estrutura().filhos(parte.item).enumerate() {
            let ponteiro = format!("{}/{indice}", parte.ponteiro);
            self.escrever_parte(&Parte { item, ponteiro, mapa: false, ..parte.clone() }, escrita)?;
        }
        escrita.fechar()
    }

    fn escrever_membros(
        &mut self,
        membros: &[Membro],
        escrita: &mut Escrita,
    ) -> Result<(), FalhaAoCriar> {
        for membro in membros {
            escrita.chave(&membro.escrita)?;
            self.escrever_valor(&membro.valor, escrita)?;
        }
        Ok(())
    }

    fn escrever_valor(&mut self, valor: &Valor, escrita: &mut Escrita) -> Result<(), FalhaAoCriar> {
        match valor {
            Valor::Parte(parte) => self.escrever_parte(parte, escrita),
            Valor::Dado(parte) => copiar(self.conteudo(parte.arquivo), parte.item, escrita),
            Valor::Referencia(referencia) => escrita.simples(&entre_aspas(referencia)),
            Valor::Todos(valores) => {
                escrita.abrir('[')?;
                for valor in valores {
                    if let Valor::Referencia(referencia) = valor {
                        escrita.abrir('{')?;
                        escrita.chave(r#""$ref""#)?;
                        escrita.simples(&entre_aspas(referencia))?;
                        escrita.fechar()?;
                    } else {
                        self.escrever_valor(valor, escrita)?;
                    }
                }
                escrita.fechar()
            }
        }
    }

    /// O que fica no lugar de um item, com as referências dele já trocadas.
    fn forma(&mut self, parte: &Parte, seguidas: usize) -> Result<Forma, FalhaAoCriar> {
        if seguidas > REFERENCIAS_SEGUIDAS {
            return Err(FalhaAoCriar::Profundo);
        }
        if self.conteudo(parte.arquivo).item(parte.item).tipo != Tipo::Objeto {
            return Ok(Forma::Outra(parte.clone()));
        }
        let lugar = (parte.arquivo, parte.ponteiro.clone());
        let referencias = self.por_objeto.get(&lugar).filter(|_| !parte.mapa).cloned();
        let referencias = referencias.unwrap_or_default();
        let mut membros = self.membros(parte);
        let palavras: Vec<&str> = referencias
            .iter()
            .map(|&referencia| self.carga.referencias[referencia].palavra)
            .collect();
        let destinos: Vec<Destino> =
            referencias.iter().map(|&referencia| self.destino(referencia)).collect();
        let e_referencia = |membro: &Membro| palavras.contains(&membro.nome.as_str());
        let Some(posicao) = membros.iter().position(e_referencia) else {
            return Ok(Forma::Objeto(membros));
        };
        if let [Destino::Manter(referencia)] = &destinos[..] {
            membros[posicao] = Membro::novo("$ref", Valor::Referencia(referencia.clone()));
            return Ok(Forma::Objeto(membros));
        }
        membros.retain(|membro| !e_referencia(membro));
        let anula = antigo(self.versao(parte.arquivo));
        if anula {
            // Nessas versões, o `$ref` anula as regras ao lado dele.
            membros.retain(|membro| NEUTRAS.contains(&membro.nome.as_str()));
        }
        if let [Destino::Embutir(alvo)] = &destinos[..]
            && membros.iter().all(|membro| NEUTRAS.contains(&membro.nome.as_str()))
        {
            let alvo = self.parte_embutida(alvo.clone());
            match self.forma(&alvo, seguidas + 1)? {
                Forma::Objeto(mut do_alvo) => {
                    // O que está escrito junto da referência vale mais que o do alvo.
                    for membro in membros {
                        match do_alvo.iter_mut().find(|outro| outro.nome == membro.nome) {
                            Some(outro) => *outro = membro,
                            None => do_alvo.push(membro),
                        }
                    }
                    return Ok(Forma::Objeto(do_alvo));
                }
                outra if membros.is_empty() => return Ok(outra),
                // `true` ou `false`, que não têm onde pôr o resto.
                Forma::Outra(_) => {}
            }
        }
        let mut todos: Vec<Valor> = Vec::new();
        let posicao = match membros.iter().position(|membro| membro.nome == "allOf") {
            Some(posicao) => {
                if let Valor::Parte(parte) = &membros[posicao].valor {
                    let itens = self.conteudo(parte.arquivo).estrutura().filhos(parte.item);
                    todos.extend(itens.enumerate().map(|(indice, item)| {
                        let ponteiro = format!("{}/{indice}", parte.ponteiro);
                        Valor::Parte(Parte { item, ponteiro, ..parte.clone() })
                    }));
                }
                membros.remove(posicao);
                posicao
            }
            None => posicao.min(membros.len()),
        };
        for destino in destinos {
            todos.push(match destino {
                Destino::Embutir(alvo) => Valor::Parte(self.parte_embutida(alvo)),
                Destino::Manter(referencia) => Valor::Referencia(referencia),
            });
        }
        membros.insert(posicao, Membro::novo("allOf", Valor::Todos(todos)));
        Ok(Forma::Objeto(membros))
    }

    /// Os membros de um objeto que vão para o texto novo. Em uma chave repetida, vale a última.
    fn membros(&mut self, parte: &Parte) -> Vec<Membro> {
        let conteudo = self.conteudo(parte.arquivo);
        let id = self.versao(parte.arquivo).id_keyword();
        let no_topo = parte.arquivo == 0 && parte.ponteiro.is_empty() && !parte.embutida;
        let mut membros = Vec::new();
        for item in conteudo.estrutura().filhos(parte.item) {
            let nome = super::valor::chave(conteudo, item);
            if self.localizadores[parte.arquivo].filho(parte.item, &nome) != Some(item) {
                continue;
            }
            let tipo = conteudo.item(item).tipo;
            let sai = match nome.as_str() {
                // Fora do topo, mudaria a base das referências que ficam.
                "$schema" => true,
                nome if nome == id => tipo == Tipo::Texto,
                nome if ANCORAS.contains(&nome) => true,
                // O que as usava já foi embutido.
                "$defs" | "definitions" => parte.embutida && tipo == Tipo::Objeto,
                _ => false,
            };
            if sai && !parte.mapa && !no_topo {
                continue;
            }
            let passo = nome.replace('~', "~0").replace('/', "~1");
            let filho = Parte {
                item,
                ponteiro: format!("{}/{passo}", parte.ponteiro),
                mapa: !parte.mapa && super::carga::MAPAS.contains(&nome.as_str()),
                ..parte.clone()
            };
            let valor = match !parte.mapa && DADOS.contains(&nome.as_str()) {
                true => Valor::Dado(filho),
                false => Valor::Parte(filho),
            };
            let escrita = conteudo.chave_escrita(item).expect("está em um objeto").to_owned();
            membros.push(Membro { nome, escrita, valor });
        }
        membros
    }

    fn destino(&mut self, referencia: usize) -> Destino {
        let Referencia { alvo, fragmento, .. } = &self.carga.referencias[referencia];
        let fragmento = fragmento.as_deref().unwrap_or_default();
        let absoluta = || match fragmento {
            "" => alvo.clone(),
            _ => format!("{alvo}#{}", endereco::no_fragmento(fragmento)),
        };
        let Some(lugar) = self.alvos[referencia].clone() else {
            return Destino::Manter(absoluta());
        };
        if !self.recursivos.contains(&lugar) {
            return Destino::Embutir(lugar);
        }
        if self.fica_no_lugar(&lugar) {
            return Destino::Manter(format!("#{}", endereco::no_fragmento(&lugar.1)));
        }
        let Some(definicoes) = self.definicoes else { return Destino::Manter(absoluta()) };
        let nome = match self.nomes.get(&lugar) {
            Some(nome) => nome.clone(),
            None => self.nomear(lugar),
        };
        let passo = nome.replace('~', "~0").replace('/', "~1");
        Destino::Manter(format!("#/{definicoes}/{}", endereco::no_fragmento(&passo)))
    }

    /// Se o lugar é do Documento e continua com o mesmo ponteiro no texto novo.
    fn fica_no_lugar(&self, (arquivo, ponteiro): &Lugar) -> bool {
        if *arquivo != 0 {
            return false;
        }
        if !antigo(self.versao(0)) {
            return true;
        }
        // Uma regra ao lado de um `$ref` sai do texto novo.
        let barras = ponteiro.match_indices('/').map(|(posicao, _)| posicao);
        barras.into_iter().all(|posicao| {
            let passo = ponteiro[posicao + 1..].split('/').next().unwrap_or_default();
            NEUTRAS.contains(&passo)
                || !self.por_objeto.contains_key(&(0, ponteiro[..posicao].to_owned()))
        })
    }

    /// Dá ao alvo um nome nas definições, tirado do último passo dele ou do arquivo.
    fn nomear(&mut self, lugar: Lugar) -> String {
        let do_arquivo = || match &self.carga.arquivos[lugar.0].origem {
            Origem::Arquivo(caminho) => {
                caminho.file_stem().map(|nome| nome.to_string_lossy().into_owned())
            }
            Origem::Aba(_) => None,
        };
        let passo = lugar.1.rsplit('/').next().filter(|passo| !passo.is_empty());
        let base = passo.map(|passo| passo.replace("~1", "/").replace("~0", "~"));
        let base = base.or_else(do_arquivo).unwrap_or_else(|| "schema".to_owned());
        let nome = std::iter::once(base.clone())
            .chain((2..).map(|numero| format!("{base}{numero}")))
            .find(|nome| !self.usados.contains(nome))
            .expect("a sequência não termina");
        self.usados.insert(nome.clone());
        self.nomes.insert(lugar.clone(), nome.clone());
        self.novos.push((nome.clone(), lugar));
        nome
    }
}

fn so_simples(conteudo: &Conteudo, item: usize) -> bool {
    let simples = |filho| !matches!(conteudo.item(filho).tipo, Tipo::Objeto | Tipo::Array);
    conteudo.estrutura().filhos(item).all(simples)
}

/// Escreve um item como ele é, sem os comentários.
fn copiar(conteudo: &Conteudo, item: usize, escrita: &mut Escrita) -> Result<(), FalhaAoCriar> {
    let filhos = conteudo.estrutura().filhos(item);
    match conteudo.item(item).tipo {
        Tipo::Objeto => {
            escrita.abrir('{')?;
            for filho in filhos {
                escrita.chave(conteudo.chave_escrita(filho).expect("está em um objeto"))?;
                copiar(conteudo, filho, escrita)?;
            }
            escrita.fechar()
        }
        Tipo::Array if so_simples(conteudo, item) => {
            let valores: Vec<&str> = filhos.map(|filho| conteudo.valor(filho)).collect();
            escrita.lista(valores.into_iter())
        }
        Tipo::Array => {
            escrita.abrir('[')?;
            for filho in filhos {
                copiar(conteudo, filho, escrita)?;
            }
            escrita.fechar()
        }
        _ => escrita.simples(conteudo.valor(item)),
    }
}
