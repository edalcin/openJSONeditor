//! PROTÓTIPO DESCARTÁVEL (ticket #14): leitura do JSON e projeção em Nós pelas regras do ticket #13.
//! O analisador é mínimo (sem posições nem recuperação de erros): só serve para desenhar.
use std::collections::{HashMap, HashSet};

pub enum J {
    Obj(Vec<(String, J)>),
    Arr(Vec<J>),
    Str(String),
    Num(String),
    Bool(bool),
    Null,
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        loop {
            while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
                self.i += 1;
            }
            if self.s[self.i..].starts_with(b"//") {
                while self.s.get(self.i).is_some_and(|&c| c != b'\n') {
                    self.i += 1;
                }
            } else if self.s[self.i..].starts_with(b"/*") {
                self.i += 2;
                while self.i < self.s.len() && !self.s[self.i..].starts_with(b"*/") {
                    self.i += 1;
                }
                self.i = (self.i + 2).min(self.s.len());
            } else {
                return;
            }
        }
    }

    fn texto(&mut self) -> Option<String> {
        if *self.s.get(self.i)? != b'"' {
            return None;
        }
        self.i += 1;
        let mut b = Vec::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return Some(String::from_utf8_lossy(&b).into_owned()),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                            self.i += 4;
                            char::from_u32(u32::from_str_radix(h, 16).ok()?).unwrap_or('\u{fffd}')
                        }
                        o => o as char,
                    };
                    let mut t = [0; 4];
                    b.extend_from_slice(ch.encode_utf8(&mut t).as_bytes());
                }
                _ => b.push(c),
            }
        }
    }

    fn valor(&mut self) -> Option<J> {
        self.ws();
        match *self.s.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if *self.s.get(self.i)? == b'}' {
                        self.i += 1;
                        return Some(J::Obj(v));
                    }
                    let k = self.texto()?;
                    self.ws();
                    if *self.s.get(self.i)? != b':' {
                        return None;
                    }
                    self.i += 1;
                    v.push((k, self.valor()?));
                    self.ws();
                    if *self.s.get(self.i)? == b',' {
                        self.i += 1;
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if *self.s.get(self.i)? == b']' {
                        self.i += 1;
                        return Some(J::Arr(v));
                    }
                    v.push(self.valor()?);
                    self.ws();
                    if *self.s.get(self.i)? == b',' {
                        self.i += 1;
                    }
                }
            }
            b'"' => self.texto().map(J::Str),
            _ => {
                let ini = self.i;
                while self.s.get(self.i).is_some_and(|c| !c.is_ascii_whitespace() && !b",]}".contains(c)) {
                    self.i += 1;
                }
                match &self.s[ini..self.i] {
                    b"true" => Some(J::Bool(true)),
                    b"false" => Some(J::Bool(false)),
                    b"null" => Some(J::Null),
                    b"" => None,
                    n => Some(J::Num(String::from_utf8_lossy(n).into_owned())),
                }
            }
        }
    }
}

pub fn ler(t: &str) -> Option<J> {
    let mut p = P { s: t.as_bytes(), i: 0 };
    let v = p.valor()?;
    p.ws();
    (p.i >= p.s.len()).then_some(v)
}

#[derive(Clone)]
pub enum Valor {
    Texto(String),
    Num(String),
    Bool(bool),
    Nulo,
    Resumo(String),
    /// Linha que abre o próximo Lote de campos.
    Mais(usize),
}

pub struct Linha {
    /// `None` só no valor simples da raiz e no Nó "mais N itens".
    pub chave: Option<String>,
    pub valor: Valor,
    /// Identidade do Campo: caminho do Nó + chave. Serve para Recolher e para ancorar.
    pub id: String,
    pub filhos: Vec<usize>,
    pub tem_filhos: bool,
    pub recolhido: bool,
    // Preenchidos pelo layout.
    pub quebra: Vec<String>,
    pub y: f64,
}

pub struct No {
    pub nome: String,
    pub caminho: String,
    pub linhas: Vec<Linha>,
    pub pai: Option<(usize, usize)>,
    /// Índice na paleta, pela chave do campo de origem. `None` na raiz.
    pub cor: Option<usize>,
    pub prof: usize,
    /// Nó que substitui os itens além do Lote de Nós.
    pub fantasma: bool,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub dy: f64,
    pub chave_w: f64,
}

impl No {
    pub fn filhos(&self) -> impl Iterator<Item = usize> + '_ {
        self.linhas.iter().flat_map(|l| l.filhos.iter().copied())
    }
}

pub struct Config {
    pub recolhidos: HashSet<String>,
    pub lote_linhas: usize,
    /// 0 desliga o Lote de Nós.
    pub lote_nos: usize,
    /// Lotes extras abertos, por id da linha "mais".
    pub abertos: HashMap<String, usize>,
    /// Cor estável por chave de origem, mantida entre releituras.
    pub cores: HashMap<String, usize>,
}

struct B<'c> {
    nos: Vec<No>,
    cfg: &'c mut Config,
}

fn plural(n: usize, um: &str, varios: &str) -> String {
    format!("{} {}", milhar(n), if n == 1 { um } else { varios })
}

pub fn milhar(n: usize) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    o
}

fn linha(chave: Option<String>, valor: Valor, id: String) -> Linha {
    Linha { chave, valor, id, filhos: vec![], tem_filhos: false, recolhido: false, quebra: vec![], y: 0. }
}

impl B<'_> {
    fn cor(&mut self, chave: &str) -> usize {
        let n = self.cfg.cores.len();
        *self.cfg.cores.entry(chave.to_string()).or_insert(n)
    }

    fn no(&mut self, nome: String, caminho: String, pai: Option<(usize, usize)>, cor: Option<usize>, prof: usize) -> usize {
        self.nos.push(No {
            nome,
            caminho,
            linhas: vec![],
            pai,
            cor,
            prof,
            fantasma: false,
            x: 0.,
            y: 0.,
            w: 0.,
            h: 0.,
            dy: 0.,
            chave_w: 0.,
        });
        self.nos.len() - 1
    }

    fn lote(&self, id: &str) -> usize {
        self.cfg.lote_linhas * (1 + self.cfg.abertos.get(id).copied().unwrap_or(0))
    }

    fn objeto(&mut self, id: usize, campos: &[(String, J)]) {
        let caminho = self.nos[id].caminho.clone();
        let mais_id = format!("{caminho}/+");
        let lote = self.lote(&mais_id);
        for (k, v) in campos.iter().take(lote) {
            self.campo(id, Some(k.clone()), k.clone(), v, format!("{caminho}.{k}"));
        }
        if campos.len() > lote {
            self.nos[id].linhas.push(linha(None, Valor::Mais(campos.len() - lote), mais_id));
        }
    }

    fn lista(&mut self, id: usize, itens: &[J]) {
        let caminho = self.nos[id].caminho.clone();
        let nome = self.nos[id].nome.clone();
        let mais_id = format!("{caminho}/+");
        let lote = self.lote(&mais_id);
        for (i, v) in itens.iter().enumerate().take(lote) {
            // Objeto dentro de lista leva o nome da lista e o índice (`orders[0]`).
            let base = if matches!(v, J::Obj(_)) { format!("{nome}[{i}]") } else { i.to_string() };
            self.campo(id, Some(i.to_string()), base, v, format!("{caminho}[{i}]"));
        }
        if itens.len() > lote {
            self.nos[id].linhas.push(linha(None, Valor::Mais(itens.len() - lote), mais_id));
        }
    }

    /// Acrescenta ao Nó `id` a linha de um valor e, se for o caso, os Nós que ele contém.
    fn campo(&mut self, id: usize, chave: Option<String>, nome: String, v: &J, caminho: String) {
        let prof = self.nos[id].prof + 1;
        let l = self.nos[id].linhas.len();
        let lid = caminho.clone();
        let recolhido = self.cfg.recolhidos.contains(&lid);
        let mut ln = match v {
            J::Str(s) => linha(chave, Valor::Texto(s.clone()), lid),
            J::Num(s) => linha(chave, Valor::Num(s.clone()), lid),
            J::Bool(b) => linha(chave, Valor::Bool(*b), lid),
            J::Null => linha(chave, Valor::Nulo, lid),
            J::Obj(c) => linha(chave, Valor::Resumo(format!("{{{}}}", plural(c.len(), "key", "keys"))), lid),
            J::Arr(a) => linha(chave, Valor::Resumo(format!("[{}]", plural(a.len(), "item", "items"))), lid),
        };
        let nao_vazio = matches!(v, J::Obj(c) if !c.is_empty()) || matches!(v, J::Arr(a) if !a.is_empty());
        ln.tem_filhos = nao_vazio;
        ln.recolhido = nao_vazio && recolhido;
        self.nos[id].linhas.push(ln);
        if !nao_vazio || recolhido {
            return;
        }
        let cor = Some(self.cor(&nome.split('[').next().unwrap_or(&nome).to_string()));
        let mut filhos = vec![];
        match v {
            J::Obj(c) => {
                let f = self.no(nome, caminho, Some((id, l)), cor, prof);
                self.objeto(f, c);
                filhos.push(f);
            }
            J::Arr(a) if a.iter().all(|x| matches!(x, J::Obj(_))) => {
                // Array só de objetos: um Nó por objeto, sem Nó de lista.
                let lote = if self.cfg.lote_nos == 0 { usize::MAX } else { self.lote_nos(&caminho) };
                for (i, x) in a.iter().enumerate().take(lote) {
                    let J::Obj(c) = x else { unreachable!() };
                    let f = self.no(format!("{nome}[{i}]"), format!("{caminho}[{i}]"), Some((id, l)), cor, prof);
                    self.objeto(f, c);
                    filhos.push(f);
                }
                if a.len() > lote {
                    let f = self.no(String::new(), format!("{caminho}/+n"), Some((id, l)), cor, prof);
                    self.nos[f].fantasma = true;
                    let n = a.len() - lote;
                    self.nos[f].linhas.push(linha(None, Valor::Mais(n), format!("{caminho}/+n")));
                    filhos.push(f);
                }
            }
            J::Arr(a) => {
                let f = self.no(nome, caminho, Some((id, l)), cor, prof);
                self.lista(f, a);
                filhos.push(f);
            }
            _ => {}
        }
        self.nos[id].linhas[l].filhos = filhos;
    }

    fn lote_nos(&self, caminho: &str) -> usize {
        self.cfg.lote_nos * (1 + self.cfg.abertos.get(&format!("{caminho}/+n")).copied().unwrap_or(0))
    }
}

pub fn projetar(j: &J, arquivo: &str, cfg: &mut Config) -> Vec<No> {
    let mut b = B { nos: vec![], cfg };
    let raiz = b.no(arquivo.to_string(), "$".into(), None, None, 0);
    match j {
        J::Obj(c) if c.is_empty() => b.nos[raiz].linhas.push(linha(None, Valor::Resumo("{0 keys}".into()), "$".into())),
        J::Obj(c) => b.objeto(raiz, c),
        J::Arr(a) if !a.is_empty() && a.iter().all(|x| matches!(x, J::Obj(_))) => {
            b.campo(raiz, None, String::new(), j, "$".into());
        }
        J::Arr(a) if a.is_empty() => b.nos[raiz].linhas.push(linha(None, Valor::Resumo("[0 items]".into()), "$".into())),
        J::Arr(a) => b.lista(raiz, a),
        v => b.campo(raiz, None, String::new(), v, "$".into()),
    }
    b.nos
}

/// Cor do valor inteiro (`#RGB`, `rgb()`, `hsl()`...), para a amostra.
pub fn cor_css(s: &str) -> Option<(f32, f32, f32, bool)> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let d: Vec<u32> = h.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
        let (r, g, b) = match d.len() {
            3 | 4 => (d[0] * 17, d[1] * 17, d[2] * 17),
            6 | 8 => (d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5]),
            _ => return None,
        };
        return Some((r as f32 / 255., g as f32 / 255., b as f32 / 255., false));
    }
    let (f, resto) = s.split_once('(')?;
    let nums: Vec<f32> = resto.strip_suffix(')')?.split([',', ' ', '/']).filter(|x| !x.is_empty()).map(|x| x.trim_end_matches('%').parse().ok()).collect::<Option<_>>()?;
    if nums.len() < 3 {
        return None;
    }
    match f {
        "rgb" | "rgba" => Some((nums[0] / 255., nums[1] / 255., nums[2] / 255., false)),
        "hsl" | "hsla" => Some((nums[0] / 360., nums[1] / 100., nums[2] / 100., true)),
        _ => None,
    }
}
