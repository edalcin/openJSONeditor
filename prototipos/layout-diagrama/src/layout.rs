//! PROTÓTIPO DESCARTÁVEL (ticket #14): medida dos Nós e três algoritmos de posição.
//! Os filhos têm sempre índice maior que o pai, então pós-ordem = ordem inversa dos índices.
use crate::modelo::{No, Valor, cor_css, milhar};

#[derive(Clone, Copy, PartialEq)]
pub enum Eixo {
    /// Todos os Nós da mesma profundidade começam no mesmo x.
    Colunas,
    /// O filho fica a uma distância fixa da borda direita do pai.
    Livre,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Vertical {
    /// Faixas, pai alinhado ao topo dos filhos.
    Topo,
    /// Faixas, pai centralizado nos filhos.
    Centro,
    /// Contorno: subárvores vizinhas se encaixam; pai no topo.
    Contorno,
}

pub struct Medidas {
    /// Largura de um caractere da fonte monoespaçada dos Nós.
    pub cw: f64,
    pub linha: f64,
    pub cab: f64,
    pub largura_max: f64,
    pub limite_linhas: usize,
    pub vao_x: f64,
    pub vao_y: f64,
}

pub const PAD: f64 = 10.;
pub const GAP: f64 = 14.;
pub const BOTAO: f64 = 24.;
pub const MIN_W: f64 = 120.;
pub const AMOSTRA: f64 = 16.;

pub fn texto_valor(v: &Valor) -> String {
    match v {
        Valor::Texto(s) if s.is_empty() => "\"\"".into(),
        Valor::Texto(s) => s.clone(),
        Valor::Num(s) => s.clone(),
        Valor::Bool(b) => b.to_string(),
        Valor::Nulo => "null".into(),
        Valor::Resumo(s) => s.clone(),
        Valor::Mais(n) => format!("mais {} campos ▸", milhar(*n)),
    }
}

/// Quebra na largura e em `\n`, até `limite` linhas; a última leva reticências se faltar texto.
fn quebrar(s: &str, max: usize, limite: usize) -> Vec<String> {
    let max = max.max(4);
    let mut out = Vec::new();
    let mut sobra = false;
    'fora: for parte in s.split('\n') {
        let cs: Vec<char> = parte.chars().collect();
        // Quebra entre palavras; palavra maior que a linha é cortada.
        let mut pedacos: Vec<String> = vec![];
        let mut atual: Vec<char> = vec![];
        for palavra in cs.split_inclusive(|c| *c == ' ') {
            if atual.len() + palavra.len() > max && !atual.is_empty() {
                pedacos.push(atual.drain(..).collect::<String>().trim_end().to_string());
            }
            for pedaco in palavra.chunks(max) {
                if atual.len() + pedaco.len() > max {
                    pedacos.push(atual.drain(..).collect());
                }
                atual.extend_from_slice(pedaco);
            }
        }
        if !atual.is_empty() || pedacos.is_empty() {
            pedacos.push(atual.into_iter().collect::<String>().trim_end().to_string());
        }
        for p in pedacos {
            if out.len() == limite {
                sobra = true;
                break 'fora;
            }
            out.push(p);
        }
    }
    if sobra && let Some(u) = out.last_mut() {
        let mut cs: Vec<char> = u.chars().collect();
        cs.truncate(max - 1);
        *u = cs.into_iter().collect::<String>() + "…";
    }
    out
}

fn medir(n: &mut No, m: &Medidas) {
    let cw = m.cw;
    let max_chave = ((m.largura_max * 0.4) / cw) as usize;
    let chars_chave = n.linhas.iter().filter_map(|l| l.chave.as_ref()).map(|k| k.chars().count().min(max_chave)).max();
    let kw = chars_chave.map_or(0., |c| c as f64 * cw);
    let botao = if n.linhas.iter().any(|l| l.tem_filhos) { BOTAO } else { 0. };
    let livre = m.largura_max - 2. * PAD - kw - if kw > 0. { GAP } else { 0. } - botao;
    let mut vw: f64 = 0.;
    let mut y = 0.;
    for l in &mut n.linhas {
        let amostra = matches!(&l.valor, Valor::Texto(s) if cor_css(s).is_some());
        let disp = livre - if amostra { AMOSTRA } else { 0. };
        let mut texto = texto_valor(&l.valor);
        if let (true, Valor::Mais(k)) = (n.fantasma, &l.valor) {
            texto = format!("mais {} itens ▸", milhar(*k));
        }
        l.quebra = match l.valor {
            Valor::Texto(_) => quebrar(&texto, (disp / cw) as usize, m.limite_linhas),
            _ => vec![texto],
        };
        let maior = l.quebra.iter().map(|q| q.chars().count()).max().unwrap_or(0);
        vw = vw.max(maior as f64 * cw + if amostra { AMOSTRA } else { 0. });
        l.y = y;
        y += l.quebra.len() as f64 * m.linha;
    }
    n.chave_w = kw;
    let cab = if n.fantasma { 0. } else { m.cab };
    let nome = if n.fantasma { 0. } else { n.nome.chars().count() as f64 * cw + 2. * PAD };
    n.w = (2. * PAD + kw + if kw > 0. { GAP } else { 0. } + vw + botao).max(nome).clamp(MIN_W, m.largura_max);
    n.h = cab + y + 4.;
}

pub fn posicionar(nos: &mut [No], m: &Medidas, eixo: Eixo, vertical: Vertical) {
    for n in nos.iter_mut() {
        medir(n, m);
    }
    // Horizontal.
    match eixo {
        Eixo::Colunas => {
            let prof = nos.iter().map(|n| n.prof).max().unwrap_or(0);
            let mut larg = vec![0f64; prof + 1];
            for n in nos.iter() {
                larg[n.prof] = larg[n.prof].max(n.w);
            }
            let mut xs = vec![0f64; prof + 1];
            for d in 1..=prof {
                xs[d] = xs[d - 1] + larg[d - 1] + m.vao_x;
            }
            for n in nos.iter_mut() {
                n.x = xs[n.prof];
            }
        }
        Eixo::Livre => {
            for i in 0..nos.len() {
                nos[i].x = match nos[i].pai {
                    Some((p, _)) => nos[p].x + nos[p].w + m.vao_x,
                    None => 0.,
                };
            }
        }
    }
    // Vertical.
    let filhos: Vec<Vec<usize>> = nos.iter().map(|n| n.filhos().collect()).collect();
    match vertical {
        Vertical::Topo | Vertical::Centro => {
            let k = nos.len();
            let (mut alt, mut off, mut cb) = (vec![0f64; k], vec![0f64; k], vec![0f64; k]);
            for i in (0..k).rev() {
                let f = &filhos[i];
                let bloco: f64 = f.iter().map(|&c| alt[c]).sum::<f64>() + m.vao_y * f.len().saturating_sub(1) as f64;
                let h = nos[i].h;
                if vertical == Vertical::Centro && !f.is_empty() {
                    // Centraliza o pai entre o centro do primeiro e do último filho.
                    let (a, z) = (f[0], f[f.len() - 1]);
                    let pos_z = bloco - alt[z];
                    let centro = ((off[a] + nos[a].h / 2.) + (pos_z + off[z] + nos[z].h / 2.)) / 2.;
                    let o = centro - h / 2.;
                    if o >= 0. {
                        (off[i], cb[i]) = (o, 0.);
                    } else {
                        (off[i], cb[i]) = (0., -o);
                    }
                    alt[i] = (off[i] + h).max(cb[i] + bloco);
                } else {
                    alt[i] = h.max(bloco);
                }
            }
            // Topo do bloco de cada subárvore, em ordem direta.
            let mut topo = vec![0f64; k];
            for i in 0..k {
                nos[i].y = topo[i] + off[i];
                let mut t = topo[i] + cb[i];
                for &c in &filhos[i] {
                    topo[c] = t;
                    t += alt[c] + m.vao_y;
                }
            }
        }
        Vertical::Contorno => {
            let k = nos.len();
            let mut cont: Vec<Vec<(f64, f64)>> = vec![vec![]; k];
            for i in (0..k).rev() {
                let mut acc: Vec<(f64, f64)> = vec![];
                for &c in &filhos[i] {
                    let cc = std::mem::take(&mut cont[c]);
                    let comum = acc.len().min(cc.len());
                    let dy = (0..comum).map(|d| acc[d].1 + m.vao_y - cc[d].0).fold(0f64, f64::max);
                    nos[c].dy = dy;
                    for (d, &(t, b)) in cc.iter().enumerate() {
                        if d < acc.len() {
                            acc[d] = (acc[d].0.min(t + dy), acc[d].1.max(b + dy));
                        } else {
                            acc.push((t + dy, b + dy));
                        }
                    }
                }
                let mut r = vec![(0., nos[i].h)];
                r.extend(acc);
                cont[i] = r;
            }
            for i in 0..k {
                nos[i].y = match nos[i].pai {
                    Some((p, _)) => nos[p].y + nos[i].dy,
                    None => 0.,
                };
            }
        }
    }
}
