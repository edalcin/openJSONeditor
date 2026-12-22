//! Leitura do Texto, sem recursão.

use super::{
    Aviso, Erro, Estrutura, Falha, Item, PROFUNDIDADE_MAXIMA, Tipo, TipoDeAviso, TipoDeErro,
    Trecho, filhos, numero,
};
use std::{
    borrow::Cow,
    sync::atomic::{AtomicBool, Ordering},
};

/// Quantos itens são lidos entre duas consultas ao sinal de cancelamento.
const ITENS_POR_CONSULTA: usize = 4096;

pub(super) struct Leitor<'a> {
    texto: &'a str,
    cancelar: &'a AtomicBool,
    pos: usize,
    /// Objetos e arrays ainda abertos, do mais externo ao mais interno.
    abertos: Vec<u32>,
    /// O que veio antes, no objeto ou array atual, foi um valor.
    depois_de_valor: bool,
    /// Reaproveitado entre objetos.
    chaves: Vec<(Cow<'a, [u8]>, Trecho)>,
    nao_estrito: Option<Trecho>,
    muito_profundo: Option<Trecho>,
    estrutura: Estrutura,
}

impl<'a> Leitor<'a> {
    pub(super) fn novo(texto: &'a str, cancelar: &'a AtomicBool) -> Self {
        Self {
            texto,
            cancelar,
            pos: 0,
            abertos: Vec::new(),
            depois_de_valor: false,
            chaves: Vec::new(),
            nao_estrito: None,
            muito_profundo: None,
            estrutura: Estrutura::default(),
        }
    }

    pub(super) fn ler(mut self) -> Result<Estrutura, Falha> {
        self.espacos()?;
        if self.byte().is_some() {
            self.valor(None)?;
            while let Some(&aberto) = self.abertos.last() {
                self.membro(aberto as usize)?;
            }
            self.espacos()?;
            if self.byte().is_some() {
                return self.erro_aqui(TipoDeErro::ConteudoExtra);
            }
        }
        for (tipo, trecho) in [
            (TipoDeAviso::NaoEstrito, self.nao_estrito),
            (TipoDeAviso::MuitoProfundo, self.muito_profundo),
        ] {
            self.estrutura.avisos.extend(trecho.map(|trecho| Aviso { tipo, trecho }));
        }
        // As chaves duplicadas só são vistas ao fechar cada objeto.
        self.estrutura.avisos.sort_by_key(|aviso| aviso.trecho.inicio);
        Ok(self.estrutura)
    }

    /// Lê o próximo membro do objeto ou array `aberto`, ou o seu fechamento.
    fn membro(&mut self, aberto: usize) -> Result<(), Falha> {
        let objeto = self.estrutura.itens[aberto].tipo == Tipo::Objeto;
        let fechamento = if objeto { b'}' } else { b']' };

        self.espacos()?;
        let mut virgula = None;
        if self.depois_de_valor {
            match self.byte() {
                Some(b',') => {
                    virgula = Some(Trecho::novo(self.pos, self.pos + 1));
                    self.pos += 1;
                    self.espacos()?;
                }
                Some(byte) if byte != fechamento => {
                    return self.erro_aqui(TipoDeErro::FaltaVirgula);
                }
                _ => {}
            }
        }
        match self.byte() {
            None => {
                let tipo = if objeto { TipoDeErro::ObjetoAberto } else { TipoDeErro::ArrayAberto };
                let inicio = self.estrutura.itens[aberto].valor.inicio as usize;
                erro(tipo, inicio, inicio + 1)
            }
            Some(byte) if byte == fechamento => {
                if let Some(virgula) = virgula {
                    self.marcar_nao_estrito(virgula);
                }
                self.pos += 1;
                self.fechar(aberto);
                Ok(())
            }
            Some(_) if objeto => {
                let chave = self.chave()?;
                self.valor(Some(chave))
            }
            Some(_) => self.valor(None),
        }
    }

    fn fechar(&mut self, aberto: usize) {
        self.abertos.pop();
        self.depois_de_valor = true;
        let fim = self.estrutura.itens.len() as u32;
        let item = &mut self.estrutura.itens[aberto];
        item.fim = fim;
        item.valor.fim = self.pos as u32;
        if item.tipo == Tipo::Objeto {
            self.avisar_duplicadas(aberto);
        }
    }

    fn avisar_duplicadas(&mut self, objeto: usize) {
        let texto = self.texto;
        let itens = &self.estrutura.itens;
        self.chaves.clear();
        self.chaves.extend(filhos(itens, objeto).filter_map(|filho| {
            let trecho = itens[filho].chave?;
            Some((sem_escapes(&texto[trecho.intervalo()]), trecho))
        }));
        // A ordenação é estável: entre chaves iguais, a primeira do Texto continua na frente.
        self.chaves.sort_by(|a, b| a.0.cmp(&b.0));
        let repetidas = self.chaves.windows(2).filter(|par| par[0].0 == par[1].0);
        self.estrutura.avisos.extend(
            repetidas.map(|par| Aviso { tipo: TipoDeAviso::ChaveDuplicada, trecho: par[1].1 }),
        );
    }

    /// Lê a chave e os dois-pontos.
    fn chave(&mut self) -> Result<Trecho, Falha> {
        if self.byte() != Some(b'"') {
            return self.erro_aqui(TipoDeErro::FaltaChave);
        }
        let inicio = self.pos;
        self.texto_entre_aspas()?;
        let chave = Trecho::novo(inicio, self.pos);
        self.espacos()?;
        if self.byte() != Some(b':') {
            return self.erro_aqui(TipoDeErro::FaltaDoisPontos);
        }
        self.pos += 1;
        self.espacos()?;
        Ok(chave)
    }

    /// Lê um valor simples inteiro, ou só a abertura de um objeto ou array.
    fn valor(&mut self, chave: Option<Trecho>) -> Result<(), Falha> {
        let indice = self.estrutura.itens.len();
        if indice.is_multiple_of(ITENS_POR_CONSULTA) && self.cancelar.load(Ordering::Relaxed) {
            return Err(Falha::Cancelada);
        }

        let inicio = self.pos;
        let tipo = match self.byte() {
            Some(b'{') => Tipo::Objeto,
            Some(b'[') => Tipo::Array,
            Some(b'"') => {
                self.texto_entre_aspas()?;
                Tipo::Texto
            }
            Some(b'-' | b'0'..=b'9') => {
                self.numero()?;
                Tipo::Numero
            }
            Some(byte) if byte.is_ascii_alphabetic() => self.palavra()?,
            _ => return self.erro_aqui(TipoDeErro::FaltaValor),
        };
        let abre = matches!(tipo, Tipo::Objeto | Tipo::Array);
        if abre {
            self.pos += 1;
            self.abertos.push(indice as u32);
            if self.abertos.len() > PROFUNDIDADE_MAXIMA {
                self.muito_profundo.get_or_insert(Trecho::novo(inicio, self.pos));
            }
        }
        self.depois_de_valor = !abre;
        // O fim de objetos e arrays é corrigido ao fechar.
        let valor = Trecho::novo(inicio, self.pos);
        self.estrutura.itens.push(Item { chave, valor, tipo, fim: indice as u32 + 1 });
        Ok(())
    }

    fn texto_entre_aspas(&mut self) -> Result<(), Falha> {
        let bytes = self.texto.as_bytes();
        let inicio = self.pos;
        self.pos += 1;
        loop {
            match self.byte() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(());
                }
                Some(b'\\') => {
                    let tamanho = match bytes.get(self.pos + 1) {
                        Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => 2,
                        Some(b'u') if hexadecimal(bytes, self.pos + 2).is_some() => 6,
                        // Uma barra no fim da linha é um texto sem as aspas finais.
                        None | Some(b'\n' | b'\r') => {
                            return erro(TipoDeErro::TextoAberto, inicio, self.pos + 1);
                        }
                        Some(_) => {
                            let seguinte = self.texto[self.pos + 1..].chars().next();
                            let fim = self.pos + 1 + seguinte.map_or(0, char::len_utf8);
                            return erro(TipoDeErro::EscapeInvalido, self.pos, fim);
                        }
                    };
                    self.pos += tamanho;
                }
                None | Some(b'\n' | b'\r') => {
                    return erro(TipoDeErro::TextoAberto, inicio, self.pos);
                }
                Some(..0x20) => return self.erro_aqui(TipoDeErro::CaractereDeControle),
                Some(_) => self.pos += 1,
            }
        }
    }

    fn numero(&mut self) -> Result<(), Falha> {
        let inicio = self.pos;
        let fim = self.fim_da_palavra();
        let literal = &self.texto[inicio..fim];
        if !numero_valido(literal.as_bytes()) {
            return erro(TipoDeErro::NumeroInvalido, inicio, fim);
        }
        self.pos = fim;
        if numero::muda_em_f64(literal) {
            let trecho = Trecho::novo(inicio, fim);
            self.estrutura.avisos.push(Aviso { tipo: TipoDeAviso::NumeroSemPrecisao, trecho });
        }
        Ok(())
    }

    fn palavra(&mut self) -> Result<Tipo, Falha> {
        let fim = self.fim_da_palavra();
        let tipo = match &self.texto[self.pos..fim] {
            "true" | "false" => Tipo::Booleano,
            "null" => Tipo::Nulo,
            _ => return erro(TipoDeErro::PalavraInvalida, self.pos, fim),
        };
        self.pos = fim;
        Ok(tipo)
    }

    /// Onde termina a palavra ou o número da posição atual, válido ou não.
    fn fim_da_palavra(&self) -> usize {
        let resto = &self.texto[self.pos..];
        let fora = |c: char| !(c.is_alphanumeric() || matches!(c, '+' | '-' | '.' | '_'));
        self.pos + resto.find(fora).unwrap_or(resto.len())
    }

    /// Pula espaços e comentários.
    fn espacos(&mut self) -> Result<(), Falha> {
        loop {
            match self.byte() {
                Some(b' ' | b'\t' | b'\n' | b'\r') => self.pos += 1,
                Some(b'/') => {
                    let inicio = self.pos;
                    let resto = &self.texto[inicio..];
                    let tamanho = if resto.starts_with("//") {
                        resto.find(['\n', '\r']).unwrap_or(resto.len())
                    } else if let Some(conteudo) = resto.strip_prefix("/*") {
                        match conteudo.find("*/") {
                            Some(fim) => fim + 4,
                            None => return erro(TipoDeErro::ComentarioAberto, inicio, inicio + 2),
                        }
                    } else {
                        // Uma barra solta: quem chamou dá o Erro conforme o que esperava.
                        return Ok(());
                    };
                    self.pos += tamanho;
                    let comentario = Trecho::novo(inicio, self.pos);
                    self.estrutura.comentarios.push(comentario);
                    self.marcar_nao_estrito(comentario);
                }
                _ => return Ok(()),
            }
        }
    }

    fn marcar_nao_estrito(&mut self, trecho: Trecho) {
        // Um comentário depois da vírgula final é lido antes de ela ser reconhecida.
        if self.nao_estrito.is_none_or(|atual| trecho.inicio < atual.inicio) {
            self.nao_estrito = Some(trecho);
        }
    }

    fn byte(&self) -> Option<u8> {
        self.texto.as_bytes().get(self.pos).copied()
    }

    /// Erro no caractere atual ou, no fim do Texto, logo depois do último conteúdo.
    fn erro_aqui<T>(&self, tipo: TipoDeErro) -> Result<T, Falha> {
        match self.texto[self.pos..].chars().next() {
            Some(caractere) => erro(tipo, self.pos, self.pos + caractere.len_utf8()),
            None => {
                let fim = self.texto.trim_end().len();
                erro(tipo, fim, fim)
            }
        }
    }
}

fn erro<T>(tipo: TipoDeErro, inicio: usize, fim: usize) -> Result<T, Falha> {
    Err(Falha::Erro(Erro { tipo, trecho: Trecho::novo(inicio, fim) }))
}

fn numero_valido(literal: &[u8]) -> bool {
    fn algarismos(bytes: &[u8]) -> (usize, &[u8]) {
        let quantos = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
        (quantos, &bytes[quantos..])
    }

    let literal = literal.strip_prefix(b"-").unwrap_or(literal);
    let (inteiros, mut resto) = algarismos(literal);
    if inteiros == 0 || (inteiros > 1 && literal[0] == b'0') {
        return false;
    }
    if let Some(fracao) = resto.strip_prefix(b".") {
        let (quantos, depois) = algarismos(fracao);
        if quantos == 0 {
            return false;
        }
        resto = depois;
    }
    if let [b'e' | b'E', expoente @ ..] = resto {
        let expoente = match expoente {
            [b'+' | b'-', sem_sinal @ ..] => sem_sinal,
            _ => expoente,
        };
        let (quantos, depois) = algarismos(expoente);
        if quantos == 0 {
            return false;
        }
        resto = depois;
    }
    resto.is_empty()
}

/// Valor dos quatro algarismos hexadecimais a partir de `inicio`.
fn hexadecimal(bytes: &[u8], inicio: usize) -> Option<u32> {
    bytes
        .get(inicio..inicio + 4)?
        .iter()
        .try_fold(0, |valor, &byte| Some(valor * 16 + char::from(byte).to_digit(16)?))
}

/// Conteúdo de um texto já validado, sem as aspas e com os escapes decodificados.
///
/// Serve só para comparar. O resultado são bytes porque o JSON permite metade de um par
/// substituto, como `\ud800`, que não existe em UTF-8: ela é gravada como se existisse, para
/// não se confundir com outra.
fn sem_escapes(escrito: &str) -> Cow<'_, [u8]> {
    let bytes = &escrito.as_bytes()[1..escrito.len() - 1];
    if !bytes.contains(&b'\\') {
        return Cow::Borrowed(bytes);
    }
    let mut saida = Vec::with_capacity(bytes.len());
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] != b'\\' {
            saida.push(bytes[pos]);
            pos += 1;
            continue;
        }
        let escape = bytes[pos + 1];
        pos += 2;
        match escape {
            b'b' => saida.push(0x08),
            b'f' => saida.push(0x0c),
            b'n' => saida.push(b'\n'),
            b'r' => saida.push(b'\r'),
            b't' => saida.push(b'\t'),
            b'u' => {
                let mut codigo = hexadecimal(bytes, pos).unwrap_or_default();
                pos += 4;
                if (0xd800..0xdc00).contains(&codigo)
                    && bytes[pos..].starts_with(b"\\u")
                    && let Some(baixo @ 0xdc00..0xe000) = hexadecimal(bytes, pos + 2)
                {
                    codigo = 0x10000 + ((codigo - 0xd800) << 10) + (baixo - 0xdc00);
                    pos += 6;
                }
                match char::from_u32(codigo) {
                    Some(c) => saida.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
                    None => saida.extend_from_slice(&[
                        0xe0 | (codigo >> 12) as u8,
                        0x80 | (codigo >> 6 & 0x3f) as u8,
                        0x80 | (codigo & 0x3f) as u8,
                    ]),
                }
            }
            literal => saida.push(literal),
        }
    }
    Cow::Owned(saida)
}
