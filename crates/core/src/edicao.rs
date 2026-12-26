//! Edição do Documento: cada ação vira a troca de um só trecho do Texto, no estilo dos vizinhos.

use crate::{
    analise::{Tipo, Trecho, numero_valido},
    conteudo::{Bloco, Conteudo, Mudanca},
};
use std::{
    ops::Range,
    sync::{Arc, atomic::AtomicBool},
};

/// Quantos objetos e arrays são consultados para achar o recuo predominante.
const AMOSTRA_DO_RECUO: usize = 200;

/// Troca de um trecho do Texto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Troca {
    /// Em bytes UTF-8, no Texto de antes.
    pub trecho: Range<usize>,
    pub novo: String,
    /// Partes do trecho que continuam no novo, talvez em outro lugar.
    blocos: Arc<[Bloco]>,
}

impl Troca {
    pub(crate) fn nova(trecho: Range<usize>, novo: String) -> Self {
        Self { trecho, novo, blocos: Default::default() }
    }

    /// Diz para onde foi cada item, sem depender do caminho no Documento.
    pub fn mudanca(&self) -> Mudanca {
        let Range { start, end } = self.trecho;
        Mudanca::exata(start, end, start + self.novo.len(), self.blocos.clone())
    }
}

/// Menor troca contínua que leva de um Texto ao outro. Ausente se eles são iguais.
pub fn diferenca(antigo: &str, novo: &str) -> Option<Troca> {
    if antigo == novo {
        return None;
    }
    let iguais = |(a, b): &(u8, u8)| a == b;
    let mut inicio = antigo.bytes().zip(novo.bytes()).take_while(iguais).count();
    while !antigo.is_char_boundary(inicio) || !novo.is_char_boundary(inicio) {
        inicio -= 1;
    }
    // Um CRLF não é dividido.
    if antigo[..inicio].ends_with('\r') {
        inicio -= 1;
    }
    let (resto_antigo, resto_novo) = (&antigo[inicio..], &novo[inicio..]);
    let mut fim =
        resto_antigo.bytes().rev().zip(resto_novo.bytes().rev()).take_while(iguais).count();
    while !resto_antigo.is_char_boundary(resto_antigo.len() - fim)
        || !resto_novo.is_char_boundary(resto_novo.len() - fim)
    {
        fim -= 1;
    }
    if resto_antigo[resto_antigo.len() - fim..].starts_with('\n') {
        fim -= 1;
    }
    let trecho = inicio..antigo.len() - fim;
    Some(Troca::nova(trecho, resto_novo[..resto_novo.len() - fim].to_owned()))
}

/// Onde entra um item novo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lugar {
    Antes(usize),
    Depois(usize),
    /// No fim deste objeto ou array.
    NoFim(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recusa {
    /// O objeto já tem essa chave.
    ChaveRepetida,
    /// Não é um número do JSON.
    NumeroInvalido,
    /// Não é `true` nem `false`.
    BooleanoInvalido,
    /// O item não aceita essa edição: o valor do topo, uma chave em array ou um valor composto.
    NaoSeAplica,
}

/// Escreve um texto entre aspas, com escapes só onde o JSON exige.
pub fn entre_aspas(texto: &str) -> String {
    let mut escrito = String::with_capacity(texto.len() + 2);
    escrito.push('"');
    for caractere in texto.chars() {
        match caractere {
            '"' => escrito.push_str("\\\""),
            '\\' => escrito.push_str("\\\\"),
            '\n' => escrito.push_str("\\n"),
            '\r' => escrito.push_str("\\r"),
            '\t' => escrito.push_str("\\t"),
            '\u{8}' => escrito.push_str("\\b"),
            '\u{c}' => escrito.push_str("\\f"),
            '\0'..' ' => escrito.push_str(&format!("\\u{:04x}", caractere as u32)),
            _ => escrito.push(caractere),
        }
    }
    escrito.push('"');
    escrito
}

/// Escreve em JSON o que foi digitado para um valor simples deste tipo.
pub fn valor_do_tipo(tipo: Tipo, digitado: &str) -> Result<String, Recusa> {
    Ok(match tipo {
        Tipo::Texto => entre_aspas(digitado),
        Tipo::Numero => {
            let numero = digitado.trim();
            if !numero_valido(numero) {
                return Err(Recusa::NumeroInvalido);
            }
            numero.to_owned()
        }
        Tipo::Booleano => match digitado.trim() {
            valor @ ("true" | "false") => valor.to_owned(),
            _ => return Err(Recusa::BooleanoInvalido),
        },
        Tipo::Nulo | Tipo::Objeto | Tipo::Array => return Err(Recusa::NaoSeAplica),
    })
}

/// Troca um valor simples pelo que foi digitado, sem mudar o seu tipo.
pub fn trocar_valor(conteudo: &Conteudo, item: usize, digitado: &str) -> Result<Troca, Recusa> {
    let novo = valor_do_tipo(conteudo.item(item).tipo, digitado)?;
    let trecho = conteudo.item(item).valor.intervalo();
    Ok(Troca { blocos: [mesmo_item(&trecho)].into(), trecho, novo })
}

/// O começo do valor identifica o item, que continua o mesmo depois de reescrito.
fn mesmo_item(valor: &Range<usize>) -> Bloco {
    Bloco { antes: valor.start, depois: valor.start, tamanho: 1 }
}

/// O que uma troca de tipo não conseguiu manter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perda {
    /// O valor inteiro.
    Valor,
    /// As chaves de um objeto que virou array.
    Chaves(usize),
    /// Os itens de um objeto ou array.
    Itens(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversao {
    pub troca: Troca,
    pub perda: Option<Perda>,
}

/// Muda o tipo do valor. O que não tem equivalente no novo tipo vira o padrão dele.
pub fn trocar_tipo(conteudo: &Conteudo, item: usize, novo: Tipo) -> Result<Conversao, Recusa> {
    let atual = conteudo.item(item).tipo;
    if atual == novo {
        return Err(Recusa::NaoSeAplica);
    }
    if let (Tipo::Objeto | Tipo::Array, Tipo::Objeto | Tipo::Array) = (atual, novo) {
        let membros = Membros::de(conteudo, item).ok_or(Recusa::NaoSeAplica)?;
        let quantas = membros.itens.len();
        let perda = (atual == Tipo::Objeto && quantas > 0).then_some(Perda::Chaves(quantas));
        return Ok(Conversao { troca: membros.trocar_objeto_e_array(), perda });
    }
    let escrito = conteudo.valor(item);
    let equivalente = match (atual, novo) {
        (Tipo::Numero | Tipo::Booleano, Tipo::Texto) => Some(entre_aspas(escrito)),
        (Tipo::Texto, Tipo::Numero | Tipo::Booleano | Tipo::Nulo) => {
            conteudo.valor_editavel(item).filter(|texto| match novo {
                Tipo::Numero => numero_valido(texto),
                Tipo::Booleano => matches!(&**texto, "true" | "false"),
                _ => texto == "null",
            })
        }
        _ => None,
    };
    let perda = match atual {
        _ if equivalente.is_some() => None,
        // Nada havia para perder.
        _ if matches!(escrito, "null" | "\"\"") => None,
        Tipo::Objeto | Tipo::Array => match conteudo.estrutura().filhos(item).count() {
            0 if escrito[1..escrito.len() - 1].trim().is_empty() => None,
            // Só há comentários.
            0 => Some(Perda::Valor),
            quantos => Some(Perda::Itens(quantos)),
        },
        _ => Some(Perda::Valor),
    };
    let padrao = match novo {
        Tipo::Objeto => "{}",
        Tipo::Array => "[]",
        Tipo::Texto => "\"\"",
        Tipo::Numero => "0",
        Tipo::Booleano => "false",
        Tipo::Nulo => "null",
    };
    let trecho = conteudo.item(item).valor.intervalo();
    let blocos = [mesmo_item(&trecho)].into();
    let novo = equivalente.unwrap_or_else(|| padrao.to_owned());
    Ok(Conversao { troca: Troca { trecho, novo, blocos }, perda })
}

/// Troca a chave do item, sem deixar que ela repita outra do mesmo objeto.
pub fn renomear(conteudo: &Conteudo, item: usize, chave: &str) -> Result<Troca, Recusa> {
    let (Some(antiga), Some(objeto)) = (conteudo.item(item).chave, conteudo.estrutura().pai(item))
    else {
        return Err(Recusa::NaoSeAplica);
    };
    if tem_chave(conteudo, objeto, chave, Some(item)) {
        return Err(Recusa::ChaveRepetida);
    }
    Ok(Troca::nova(antiga.intervalo(), entre_aspas(chave)))
}

/// Um item novo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Insercao {
    pub troca: Troca,
    /// Onde o valor começa no Texto novo.
    pub valor: usize,
}

/// Escreve em JSON o valor digitado para um item novo, que ainda não tem tipo.
///
/// Um número, `true`, `false`, `null` ou um texto entre aspas valem como foram digitados. O resto é
/// texto.
pub fn valor_digitado(digitado: &str) -> String {
    let limpo = digitado.trim();
    let entre_aspas_validas = limpo.starts_with('"') && {
        let conteudo = Conteudo::analisar(limpo.to_owned(), &AtomicBool::new(false));
        conteudo.is_ok_and(|conteudo| conteudo.valor(0) == limpo)
    };
    if entre_aspas_validas || numero_valido(limpo) || matches!(limpo, "true" | "false" | "null") {
        return limpo.to_owned();
    }
    entre_aspas(digitado)
}

/// Escreve o primeiro valor de um Documento vazio, depois dos comentários que ele tiver.
///
/// Ausente se o Documento já tem um valor.
pub fn comecar(conteudo: &Conteudo, valor: &str) -> Option<Troca> {
    let estrutura = conteudo.estrutura();
    if estrutura.raiz().is_some() {
        return None;
    }
    let texto = conteudo.texto();
    let Some(ultimo) = estrutura.comentarios().last() else {
        return Some(Troca::nova(0..0, valor.to_owned()));
    };
    let fim = ultimo.intervalo().end;
    let resto = &texto[fim..];
    let espacos = resto.len() - resto.trim_start_matches([' ', '\t']).len();
    let quebra = ["\r\n", "\n", "\r"].into_iter().find(|q| resto[espacos..].starts_with(q));
    Some(match quebra {
        Some(quebra) => {
            let posicao = fim + espacos + quebra.len();
            Troca::nova(posicao..posicao, valor.to_owned())
        }
        None => {
            let quebra = if texto.contains("\r\n") { "\r\n" } else { "\n" };
            Troca::nova(texto.len()..texto.len(), format!("{quebra}{valor}"))
        }
    })
}

/// Insere um valor já escrito em JSON. A chave é exigida em objetos e proibida em arrays.
pub fn inserir(
    conteudo: &Conteudo,
    lugar: Lugar,
    chave: Option<&str>,
    valor: &str,
) -> Result<Insercao, Recusa> {
    let (membros, lugar) = match lugar {
        Lugar::Antes(item) | Lugar::Depois(item) => {
            let (membros, indice) = Membros::do_item(conteudo, item).ok_or(Recusa::NaoSeAplica)?;
            (membros, Some((indice, matches!(lugar, Lugar::Antes(_)))))
        }
        Lugar::NoFim(aberto) => {
            let membros = Membros::de(conteudo, aberto).ok_or(Recusa::NaoSeAplica)?;
            let ultimo = membros.itens.len().checked_sub(1);
            (membros, ultimo.map(|indice| (indice, false)))
        }
    };
    let novo = match (conteudo.item(membros.aberto).tipo, chave) {
        (Tipo::Objeto, Some(chave)) => {
            if tem_chave(conteudo, membros.aberto, chave, None) {
                return Err(Recusa::ChaveRepetida);
            }
            format!("{}{}{valor}", entre_aspas(chave), membros.dois_pontos())
        }
        (Tipo::Array, None) => valor.to_owned(),
        _ => return Err(Recusa::NaoSeAplica),
    };
    let (troca, fim) = match lugar {
        None => membros.inserir_no_vazio(&novo),
        Some((indice, true)) => membros.inserir_antes(indice, &novo),
        Some((indice, false)) => membros.inserir_depois(indice, &novo),
    };
    Ok(Insercao { valor: troca.trecho.start + fim - valor.len(), troca })
}

/// Troca dois itens de lugar. Os que estão entre eles ficam onde estão.
///
/// Ausente se não são dois itens do mesmo objeto ou array.
pub fn trocar_de_lugar(conteudo: &Conteudo, um: usize, outro: usize) -> Option<Troca> {
    let (membros, indice) = Membros::do_item(conteudo, um.min(outro))?;
    let seguinte = membros.itens.binary_search(&um.max(outro)).ok()?;
    (indice < seguinte).then(|| membros.trocar(indice, seguinte))
}

/// Apaga o item com os seus comentários. Ausente se ele é o valor do topo.
pub fn apagar(conteudo: &Conteudo, item: usize) -> Option<Troca> {
    let (membros, indice) = Membros::do_item(conteudo, item)?;
    Some(membros.apagar(indice))
}

/// Os itens que não estão dentro de outro da lista, em ordem.
pub fn mais_externos(conteudo: &Conteudo, itens: &[usize]) -> Vec<usize> {
    let mut itens = itens.to_vec();
    itens.sort_unstable();
    // Cada item vem logo antes dos que contém.
    let mut fim = 0;
    itens.retain(|&item| {
        let fora = item >= fim;
        if fora {
            fim = conteudo.estrutura().dentro(item).end;
        }
        fora
    });
    itens
}

/// Apaga vários itens com os seus comentários, em uma só troca. O que está dentro de outro sai com ele.
///
/// Ausente se um deles é o valor do topo, ou se não há item algum.
pub fn apagar_varios(conteudo: &Conteudo, itens: &[usize]) -> Option<Troca> {
    let estrutura = conteudo.estrutura();
    let itens = mais_externos(conteudo, itens);
    let (&primeiro, &ultimo) = (itens.first()?, itens.last()?);
    if primeiro == ultimo {
        return apagar(conteudo, primeiro);
    }
    let mut comum = estrutura.pai(primeiro)?;
    while !estrutura.dentro(comum).contains(&ultimo) {
        comum = estrutura.pai(comum)?;
    }

    // Só o objeto ou array que contém todos, com o recuo da linha em que ele começa.
    let texto = conteudo.texto();
    let Range { start: abertura, end: fechamento } = conteudo.item(comum).valor.intervalo();
    let linha = texto[..abertura].rfind(QUEBRA).map_or(0, |quebra| quebra + 1);
    let quebra = texto[..linha].len() - texto[..linha].trim_end_matches(QUEBRA).len();
    let recuo = texto[linha..].len() - texto[linha..].trim_start_matches([' ', '\t']).len();
    // Com os fins de linha mais próximos de fora, que uma linha nova pode ter de copiar.
    let antes = texto[..linha - quebra].rfind('\n').map_or("", |fim| quebra_em(texto, fim));
    let depois =
        texto[fechamento..].find('\n').map_or("", |fim| quebra_em(texto, fechamento + fim));
    let comeco = antes.to_owned() + &texto[linha - quebra..linha + recuo];
    let mut novo = comeco.clone() + &texto[abertura..fechamento] + depois;
    let tamanho = novo.len();

    // Do último ao primeiro, para que os índices dos que faltam continuem valendo.
    let mut mantidos = vec![Bloco { antes: 0, depois: 0, tamanho }];
    for &item in itens.iter().rev() {
        let atual = Conteudo::analisar(novo.clone(), &AtomicBool::new(false)).ok()?;
        let troca = apagar(&atual, item - comum)?;
        novo.replace_range(troca.trecho.clone(), &troca.novo);
        mantidos = mantidos.iter().flat_map(|bloco| bloco.sem(&troca)).flatten().collect();
    }

    // As duas pontas ficaram como estavam.
    let (inicio, fim) = (mantidos.first()?.tamanho, mantidos.last()?.tamanho);
    let no_texto = |posicao: usize| posicao - comeco.len() + abertura;
    let blocos = mantidos[1..mantidos.len() - 1].iter().map(|bloco| Bloco {
        antes: no_texto(bloco.antes),
        depois: no_texto(bloco.depois),
        ..*bloco
    });
    Some(Troca {
        trecho: no_texto(inicio)..no_texto(tamanho - fim),
        blocos: blocos.collect(),
        novo: novo[inicio..novo.len() - fim].to_owned(),
    })
}

impl Bloco {
    /// O que sobra do bloco, antes e depois do trecho, quando a troca é feita no Texto novo.
    fn sem(&self, troca: &Troca) -> [Option<Self>; 2] {
        let Range { start, end } = troca.trecho;
        let fim = self.depois + self.tamanho;
        let antes = start.min(fim).saturating_sub(self.depois);
        let depois = fim.saturating_sub(end.max(self.depois));
        let pulo = self.tamanho - depois;
        [
            (antes > 0).then_some(Self { tamanho: antes, ..*self }),
            (depois > 0).then(|| Self {
                antes: self.antes + pulo,
                depois: self.depois + pulo - (end - start) + troca.novo.len(),
                tamanho: depois,
            }),
        ]
    }
}

fn tem_chave(conteudo: &Conteudo, objeto: usize, chave: &str, exceto: Option<usize>) -> bool {
    conteudo
        .estrutura()
        .filhos(objeto)
        .filter(|&filho| Some(filho) != exceto)
        .any(|filho| conteudo.chave_igual(filho, chave))
}

/// Um item com o que pertence a ele: os comentários logo acima e os do fim da linha.
#[derive(Clone, Copy)]
struct Parte {
    /// Começo do primeiro comentário acima do item ou, sem eles, do próprio item.
    inicio: usize,
    fim_do_valor: usize,
    /// Fim dos seus comentários escritos antes da vírgula.
    fim_antes_da_virgula: usize,
    virgula: Option<usize>,
    /// Fim da vírgula e dos comentários escritos depois dela.
    fim: usize,
}

/// Itens de um objeto ou array, com o que há entre eles.
struct Membros<'a> {
    conteudo: &'a Conteudo,
    texto: &'a str,
    aberto: usize,
    /// Entre a abertura e o fechamento.
    interior: Range<usize>,
    itens: Vec<usize>,
}

impl<'a> Membros<'a> {
    fn de(conteudo: &'a Conteudo, aberto: usize) -> Option<Self> {
        let item = conteudo.item(aberto);
        if !matches!(item.tipo, Tipo::Objeto | Tipo::Array) {
            return None;
        }
        let Range { start, end } = item.valor.intervalo();
        Some(Self {
            conteudo,
            texto: conteudo.texto(),
            aberto,
            interior: start + 1..end - 1,
            itens: conteudo.estrutura().filhos(aberto).collect(),
        })
    }

    /// O objeto ou array que contém o item, e a posição do item nele.
    fn do_item(conteudo: &'a Conteudo, item: usize) -> Option<(Self, usize)> {
        let membros = Self::de(conteudo, conteudo.estrutura().pai(item)?)?;
        let indice = membros.itens.binary_search(&item).ok()?;
        Some((membros, indice))
    }

    fn inicio_do_item(&self, indice: usize) -> usize {
        self.conteudo.item(self.itens[indice]).trecho().start
    }

    fn comentarios(&self, trecho: Range<usize>) -> &'a [Trecho] {
        let todos = self.conteudo.estrutura().comentarios();
        let primeiro = todos.partition_point(|c| c.intervalo().start < trecho.start);
        let quantos = todos[primeiro..].partition_point(|c| c.intervalo().end <= trecho.end);
        &todos[primeiro..primeiro + quantos]
    }

    fn virgula(&self, trecho: Range<usize>) -> Option<usize> {
        self.fora_dos_comentarios(trecho, ',')
    }

    fn fora_dos_comentarios(&self, trecho: Range<usize>, sinal: char) -> Option<usize> {
        let mut inicio = trecho.start;
        for comentario in self.comentarios(trecho.clone()) {
            let comentario = comentario.intervalo();
            if let Some(posicao) = self.texto[inicio..comentario.start].find(sinal) {
                return Some(inicio + posicao);
            }
            inicio = comentario.end;
        }
        self.texto[inicio..trecho.end].find(sinal).map(|posicao| inicio + posicao)
    }

    /// Fim do último comentário que começa na mesma linha em que o anterior termina.
    fn fim_da_linha(&self, trecho: Range<usize>) -> usize {
        let mut fim = trecho.start;
        for comentario in self.comentarios(trecho) {
            let comentario = comentario.intervalo();
            if quebras(&self.texto[fim..comentario.start]) > 0 {
                break;
            }
            fim = comentario.end;
        }
        fim
    }

    fn parte(&self, indice: usize) -> Parte {
        let fim_do_valor = self.conteudo.item(self.itens[indice]).valor.intervalo().end;
        let seguinte = (indice + 1 < self.itens.len()).then(|| self.inicio_do_item(indice + 1));
        let limite = seguinte.unwrap_or(self.interior.end);
        let virgula = self.virgula(fim_do_valor..limite);
        let fim_antes_da_virgula = self.fim_da_linha(fim_do_valor..virgula.unwrap_or(limite));
        let fim = virgula.map_or(fim_antes_da_virgula, |virgula| {
            let fim = self.fim_da_linha(virgula + 1..limite);
            // Com outro item na mesma linha, o comentário é dele: `1, /* dois */ 2`.
            let do_seguinte = seguinte.is_some() && quebras(&self.texto[fim..limite]) == 0;
            if do_seguinte { virgula + 1 } else { fim }
        });
        Parte { inicio: self.inicio(indice), fim_do_valor, fim_antes_da_virgula, virgula, fim }
    }

    fn inicio(&self, indice: usize) -> usize {
        let do_item = self.inicio_do_item(indice);
        let limite = match indice.checked_sub(1) {
            Some(anterior) => self.fim_sem_inicio(anterior, do_item),
            // Um comentário na linha da abertura é do objeto ou array.
            None => {
                let fim = self.fim_da_linha(self.interior.start..do_item);
                if quebras(&self.texto[fim..do_item]) > 0 { fim } else { self.interior.start }
            }
        };
        let mut inicio = do_item;
        for comentario in self.comentarios(limite..do_item).iter().rev() {
            let comentario = comentario.intervalo();
            if quebras(&self.texto[comentario.end..inicio]) > 1 {
                break;
            }
            inicio = comentario.start;
        }
        inicio
    }

    /// Fim da parte do item, dado o começo do seguinte.
    fn fim_sem_inicio(&self, indice: usize, seguinte: usize) -> usize {
        let fim_do_valor = self.conteudo.item(self.itens[indice]).valor.intervalo().end;
        let Some(virgula) = self.virgula(fim_do_valor..seguinte) else { return fim_do_valor };
        let fim = self.fim_da_linha(virgula + 1..seguinte);
        if quebras(&self.texto[fim..seguinte]) == 0 { virgula + 1 } else { fim }
    }

    /// Espaços escritos logo antes da posição.
    fn espacos_antes(&self, posicao: usize) -> &'a str {
        let antes = &self.texto[self.interior.start..posicao];
        &antes[antes.trim_end_matches(ESPACOS).len()..]
    }

    /// A posição está no fim de um comentário `//`, ou nos espaços com que ele termina.
    fn fim_de_comentario_de_linha(&self, posicao: usize) -> bool {
        let todos = self.conteudo.estrutura().comentarios();
        let seguinte = todos.partition_point(|comentario| comentario.intervalo().end < posicao);
        todos.get(seguinte).is_some_and(|comentario| {
            let comentario = comentario.intervalo();
            comentario.start < posicao && self.texto[comentario].starts_with("//")
        })
    }

    /// Quebra a linha se `novo`, cujo fim veio de `fim`, termina em um comentário `//` que
    /// engoliria o que vem depois.
    fn fechar_linha(&self, novo: &mut String, fim: usize, seguinte: &str) {
        if self.fim_de_comentario_de_linha(fim) && !comeca_com_quebra(seguinte) {
            novo.push_str(&self.nova_linha(fim));
        }
    }

    /// Fim de linha e recuo da linha desta posição.
    fn nova_linha(&self, posicao: usize) -> String {
        format!("{}{}", self.fim_de_linha(posicao), self.recuo(posicao))
    }

    fn recuo(&self, posicao: usize) -> &'a str {
        let linha = &self.texto[self.texto[..posicao].rfind(QUEBRA).map_or(0, |fim| fim + 1)..];
        &linha[..linha.len() - linha.trim_start_matches([' ', '\t']).len()]
    }

    /// Como termina a linha mais próxima.
    fn fim_de_linha(&self, posicao: usize) -> &'static str {
        let quebra = self.texto[..posicao].rfind('\n').or_else(|| self.texto.find('\n'));
        quebra.map_or("\n", |quebra| quebra_em(self.texto, quebra))
    }

    /// O que vai entre a chave e o valor.
    fn dois_pontos(&self) -> &'a str {
        let estrutura = self.conteudo.estrutura();
        let vizinho = self.itens.last().copied().into_iter();
        // Só os primeiros itens: um array enorme pode não ter chave alguma.
        let outros = 0..estrutura.quantos_itens().min(AMOSTRA_DO_RECUO);
        let mut escritos = vizinho.chain(outros).filter_map(|item| {
            let item = self.conteudo.item(item);
            let escrito = &self.texto[item.chave?.intervalo().end..item.valor.intervalo().start];
            escrito.chars().all(|c| matches!(c, ' ' | '\t' | ':')).then_some(escrito)
        });
        escritos.next().unwrap_or(": ")
    }

    /// Espaços entre um item novo e o vizinho `indice`, iguais aos que há em volta.
    fn separador(&self, indice: usize) -> String {
        let antes_de = |indice: usize| self.espacos_antes(self.inicio(indice));
        let com_quebra = |espacos: &str| {
            let recuo = &espacos[espacos.rfind(QUEBRA)? + 1..];
            Some(format!("{}{recuo}", self.fim_de_linha(self.inicio(indice))))
        };
        // Antes do primeiro item, os espaços só dizem se cada um tem a sua linha.
        let Some(vizinho) = [indice + 1, indice, 1]
            .into_iter()
            .find(|vizinho| (1..self.itens.len()).contains(vizinho))
        else {
            let compacto = !self.dois_pontos().ends_with([' ', '\t']);
            let em_linha = if compacto { "" } else { " " };
            return com_quebra(antes_de(0)).unwrap_or_else(|| em_linha.to_owned());
        };
        let espacos = antes_de(vizinho);
        com_quebra(espacos).unwrap_or_else(|| espacos.to_owned())
    }

    /// Como as outras formas de inserir, diz também onde o item acaba dentro do trecho novo.
    fn inserir_antes(&self, indice: usize, novo: &str) -> (Troca, usize) {
        let inicio = self.inicio(indice);
        // O item novo fica no lugar deste, e o que importa é a distância até ele.
        let vizinho = indice.saturating_sub(1);
        (Troca::nova(inicio..inicio, format!("{novo},{}", self.separador(vizinho))), novo.len())
    }

    fn inserir_depois(&self, indice: usize, novo: &str) -> (Troca, usize) {
        let parte = self.parte(indice);
        let mut separador = self.separador(indice);
        if self.fim_de_comentario_de_linha(parte.fim) && !comeca_com_quebra(&separador) {
            separador = self.nova_linha(parte.fim);
        }
        if parte.virgula.is_some() {
            let fim = separador.len() + novo.len();
            return (Troca::nova(parte.fim..parte.fim, format!("{separador}{novo},")), fim);
        }
        let comentarios = &self.texto[parte.fim_do_valor..parte.fim];
        let novo = format!(",{comentarios}{separador}{novo}");
        let fim = novo.len();
        (Troca::nova(parte.fim_do_valor..parte.fim, novo), fim)
    }

    /// Insere o primeiro item. Os comentários que já havia ficam antes dele.
    fn inserir_no_vazio(&self, item: &str) -> (Troca, usize) {
        let interior = &self.texto[self.interior.clone()];
        let mantido = interior.trim_end_matches(ESPACOS);
        let abertura = self.interior.start;
        let varias_linhas = quebras(interior) > 0
            || self.conteudo.estrutura().pai(self.aberto).is_none_or(|pai| {
                self.texto[self.conteudo.item(pai).valor.intervalo()].contains(QUEBRA)
            });
        let mut novo = mantido.to_owned();
        if varias_linhas {
            let linha = self.nova_linha(abertura);
            novo += &format!("{linha}{}{item}", self.recuo_predominante());
            let fim = novo.len();
            return (Troca::nova(self.interior.clone(), novo + &linha), fim);
        }
        if !mantido.is_empty() {
            novo.push(' ');
        }
        novo.push_str(item);
        let fim = novo.len();
        (Troca::nova(self.interior.clone(), novo), fim)
    }

    /// O que cada nível acrescenta ao recuo na maior parte do Documento.
    fn recuo_predominante(&self) -> String {
        let estrutura = self.conteudo.estrutura();
        let mut votos: Vec<(&str, usize)> = Vec::new();
        let com_filho = (0..estrutura.quantos_itens())
            .filter_map(|item| Some((item, estrutura.filhos(item).next()?)))
            .take(AMOSTRA_DO_RECUO);
        for (aberto, filho) in com_filho {
            let abertura = self.conteudo.item(aberto).valor.intervalo().start;
            let inicio = self.conteudo.item(filho).trecho().start;
            if !self.texto[abertura..inicio].contains(QUEBRA) {
                continue;
            }
            let Some(nivel) = self.recuo(inicio).strip_prefix(self.recuo(abertura)) else {
                continue;
            };
            match votos.iter_mut().find(|(recuo, _)| *recuo == nivel) {
                Some((_, votos)) => *votos += 1,
                None => votos.push((nivel, 1)),
            }
        }
        let vencedor = votos.into_iter().rev().max_by_key(|&(_, votos)| votos);
        vencedor.map_or("  ", |(recuo, _)| recuo).to_owned()
    }

    fn apagar(&self, indice: usize) -> Troca {
        let parte = self.parte(indice);
        let depois = &self.texto[parte.fim..];
        // Comentários separados do item, mas escritos antes da sua vírgula.
        let soltos = parte.virgula.map_or(0..0, |virgula| parte.fim_antes_da_virgula..virgula);
        let soltos_ate = soltos.start + self.texto[soltos.clone()].trim_end_matches(ESPACOS).len();
        let soltos = &self.texto[soltos.start..soltos_ate];

        if indice + 1 < self.itens.len() {
            let espacos = depois.len() - depois.trim_start_matches(ESPACOS).len();
            if soltos.is_empty() {
                return Troca::nova(parte.inicio..parte.fim + espacos, String::new());
            }
            let mut novo = soltos.trim_start_matches(ESPACOS).to_owned();
            self.fechar_linha(&mut novo, soltos_ate, depois);
            return Troca::nova(parte.inicio..parte.fim, novo);
        }

        let antes = self.espacos_antes(parte.inicio);
        let inicio = parte.inicio - antes.len();
        let Some(anterior) = indice.checked_sub(1).map(|anterior| self.parte(anterior)) else {
            let resto = &self.texto[parte.fim..self.interior.end];
            if inicio == self.interior.start && soltos.is_empty() && resto.trim().is_empty() {
                return Troca::nova(self.interior.clone(), String::new());
            }
            return self.apagar_ate(inicio, soltos, soltos_ate, parte.fim);
        };
        let Some(virgula) = anterior.virgula.filter(|_| parte.virgula.is_none()) else {
            return self.apagar_ate(inicio, soltos, soltos_ate, parte.fim);
        };
        // Sem vírgula final, a do item anterior também sai.
        let ate_a_virgula = &self.texto[anterior.fim_antes_da_virgula..virgula];
        let de = if ate_a_virgula.trim_matches(ESPACOS).is_empty() {
            anterior.fim_antes_da_virgula
        } else {
            virgula
        };
        let mantido = &self.texto[virgula + 1..inicio];
        self.apagar_ate(de, mantido, inicio, parte.fim)
    }

    /// Troca o trecho por `mantido`, que terminava em `fim_do_mantido`.
    fn apagar_ate(&self, de: usize, mantido: &str, fim_do_mantido: usize, ate: usize) -> Troca {
        let mut novo = String::new();
        let mut fim = de;
        if !mantido.is_empty() {
            self.fechar_linha(&mut novo, de, mantido);
            novo.push_str(mantido);
            fim = fim_do_mantido;
        }
        self.fechar_linha(&mut novo, fim, &self.texto[ate..]);
        Troca::nova(de..ate, novo)
    }

    /// Escreve o objeto como array, sem as chaves, ou o array como objeto, com os índices de chaves.
    fn trocar_objeto_e_array(&self) -> Troca {
        let aberto = self.conteudo.item(self.aberto);
        let trecho = aberto.valor.intervalo();
        let (abertura, fechamento) =
            if aberto.tipo == Tipo::Objeto { ('[', ']') } else { ('{', '}') };
        let dois_pontos = self.dois_pontos();
        let mut novo = String::with_capacity(trecho.len());
        novo.push(abertura);
        let mut blocos = vec![mesmo_item(&trecho)];
        let mut copiado = self.interior.start;
        for (indice, &item) in self.itens.iter().enumerate() {
            let valor = self.conteudo.item(item).valor.intervalo();
            novo.push_str(&self.texto[copiado..self.inicio_do_item(indice)]);
            match self.conteudo.item(item).chave {
                Some(chave) => novo += &self.sem_dois_pontos(chave.intervalo().end..valor.start),
                None => novo += &format!("\"{indice}\"{dois_pontos}"),
            }
            blocos.push(Bloco {
                antes: valor.start,
                depois: trecho.start + novo.len(),
                tamanho: valor.len(),
            });
            novo.push_str(&self.texto[valor.clone()]);
            copiado = valor.end;
        }
        novo.push_str(&self.texto[copiado..self.interior.end]);
        novo.push(fechamento);
        Troca { trecho, novo, blocos: blocos.into() }
    }

    /// O que sobra entre uma chave retirada e o seu valor: só os comentários, se houver.
    fn sem_dois_pontos(&self, trecho: Range<usize>) -> String {
        if self.comentarios(trecho.clone()).is_empty() {
            return String::new();
        }
        let sinal = self.fora_dos_comentarios(trecho.clone(), ':').unwrap_or(trecho.start);
        let (antes, depois) =
            (&self.texto[trecho.start..sinal], &self.texto[sinal + 1..trecho.end]);
        format!("{antes}{depois}").trim_start_matches(ESPACOS).to_owned()
    }

    fn trocar(&self, indice: usize, seguinte: usize) -> Troca {
        let (de_cima, de_baixo) = (self.parte(indice), self.parte(seguinte));
        let entre = &self.texto[de_cima.fim..de_baixo.inicio];
        let depois = &self.texto[de_baixo.fim..];
        let mut novo = String::with_capacity(de_baixo.fim - de_cima.inicio);
        let mut blocos = [Bloco::default(); 2];
        let lugares = [(de_cima, de_baixo, entre, entre), (de_baixo, de_cima, depois, "")];
        for (bloco, (lugar, parte, seguinte, copiar)) in blocos.iter_mut().zip(lugares) {
            let escrito = &self.texto[parte.inicio..parte.fim_do_valor];
            *bloco = Bloco {
                antes: parte.inicio,
                depois: de_cima.inicio + novo.len(),
                tamanho: escrito.len(),
            };
            novo.push_str(escrito);
            let (comentarios, fim) = self.comentarios_do_fim(parte);
            let ate_a_virgula =
                lugar.virgula.map(|virgula| &self.texto[lugar.fim_antes_da_virgula..virgula]);
            match ate_a_virgula {
                // A vírgula está em outra linha.
                Some(espacos) if quebras(espacos) > 0 => {
                    novo += &comentarios;
                    novo.push_str(espacos);
                    novo.push(',');
                }
                virgula => {
                    novo.push_str(if virgula.is_some() { "," } else { "" });
                    novo += &comentarios;
                    self.fechar_linha(&mut novo, fim, seguinte);
                }
            }
            novo.push_str(copiar);
        }
        let depois = blocos[1].depois - entre.len();
        let do_meio = Bloco { antes: de_cima.fim, depois, tamanho: entre.len() };
        let blocos = Arc::new([blocos[0], do_meio, blocos[1]]);
        Troca { trecho: de_cima.inicio..de_baixo.fim, novo, blocos }
    }

    /// Comentários do fim da linha, dos dois lados da vírgula, e onde terminava o último.
    fn comentarios_do_fim(&self, parte: Parte) -> (String, usize) {
        let mut escritos = self.texto[parte.fim_do_valor..parte.fim_antes_da_virgula].to_owned();
        let depois = parte.virgula.map_or("", |virgula| &self.texto[virgula + 1..parte.fim]);
        if depois.is_empty() {
            return (escritos, parte.fim_antes_da_virgula);
        }
        self.fechar_linha(&mut escritos, parte.fim_antes_da_virgula, depois);
        (escritos + depois, parte.fim)
    }
}

/// Espaços do JSON. `char::is_whitespace` aceita outros.
const ESPACOS: [char; 4] = [' ', '\t', '\n', '\r'];
const QUEBRA: [char; 2] = ['\n', '\r'];

/// O fim de linha cujo `\n` está nesta posição.
fn quebra_em(texto: &str, posicao: usize) -> &'static str {
    if texto[..posicao].ends_with('\r') { "\r\n" } else { "\n" }
}

fn quebras(texto: &str) -> usize {
    let bytes = texto.as_bytes();
    let sozinho = |i: usize| bytes[i] == b'\n' || bytes.get(i + 1) != Some(&b'\n');
    (0..bytes.len()).filter(|&i| matches!(bytes[i], b'\n' | b'\r') && sozinho(i)).count()
}

fn comeca_com_quebra(texto: &str) -> bool {
    texto.trim_start_matches([' ', '\t']).starts_with(QUEBRA)
}
