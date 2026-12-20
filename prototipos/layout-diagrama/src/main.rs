//! PROTÓTIPO DESCARTÁVEL (ticket #14): layout e visual do Diagrama no GPUI Kit, em três variantes.
//! Uso: prototipo-layout <arquivo.json> [--variante A|B|C] [--tema escuro] [--largura 320] [--linhas 3]
//!      [--lote 100] [--lote-nos 50] [--zoom 1] [--origem x,y] [--enquadrar] [--recolher <id>]...
//!      [--recolher-apos <ms> <id>] [--editar-apos <ms> <agulha>] [--ancora <caminho>] [--sem-texto]
extern crate gpui_kit as gpui;
mod layout;
mod modelo;

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::*;
use gpui_kit::*;
use layout::{AMOSTRA, BOTAO, Eixo, GAP, Medidas, PAD, Vertical};
use modelo::{Config, J, No, Valor, cor_css, milhar};
use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

#[derive(Clone, Copy, PartialEq)]
enum Conexao {
    /// Ortogonal com tronco comum por Campo; raio dos cantos (0 = canto vivo).
    Ortogonal(f64),
    /// Uma curva por filho, saindo da linha do Campo.
    Curva,
}

#[derive(Clone, Copy, PartialEq)]
enum EstiloCor {
    /// Cabeçalho inteiro pintado com a cor do campo de origem.
    Cabecalho,
    /// Cabeçalho neutro com uma faixa fina colorida no topo.
    Faixa,
    /// Sem cabeçalho pintado: tarja lateral e Conexões na cor do campo de origem.
    Lateral,
}

struct Variante {
    nome: &'static str,
    eixo: Eixo,
    vertical: Vertical,
    conexao: Conexao,
    cor: EstiloCor,
}

const VARIANTES: [Variante; 3] = [
    Variante { nome: "A · colunas, pai no topo, ortogonal", eixo: Eixo::Colunas, vertical: Vertical::Topo, conexao: Conexao::Ortogonal(8.), cor: EstiloCor::Cabecalho },
    Variante { nome: "B · livre, pai centralizado, curvas", eixo: Eixo::Livre, vertical: Vertical::Centro, conexao: Conexao::Curva, cor: EstiloCor::Faixa },
    Variante { nome: "C · colunas compactas (contorno), cotovelo", eixo: Eixo::Colunas, vertical: Vertical::Contorno, conexao: Conexao::Ortogonal(0.), cor: EstiloCor::Lateral },
];

const LINHA: f64 = 22.;
const CAB: f64 = 26.;
const FONTE: f64 = 13.;

// Paleta das cores por campo de origem: fundo do cabeçalho (claro, escuro) e cor forte.
const PALETA_CLARA: [u32; 8] = [0xdbeafe, 0xdcfce7, 0xfef3c7, 0xfce7f3, 0xe0e7ff, 0xccfbf1, 0xffedd5, 0xf3e8ff];
const PALETA_ESCURA: [u32; 8] = [0x1e3a5f, 0x1f4d33, 0x574515, 0x5b2140, 0x312e81, 0x134e4a, 0x5c3310, 0x4a2a6b];
const PALETA_FORTE: [u32; 8] = [0x3b82f6, 0x22c55e, 0xeab308, 0xec4899, 0x6366f1, 0x14b8a6, 0xf97316, 0xa855f7];

struct Cores {
    fundo_no: Hsla,
    borda: Hsla,
    cab_neutro: Hsla,
    texto_cab: Hsla,
    chave: Hsla,
    texto: Hsla,
    numero: Hsla,
    logico: Hsla,
    nulo: Hsla,
    resumo: Hsla,
    esmaecido: Hsla,
    fio: Hsla,
    destaque: Hsla,
    escuro: bool,
}

fn c(u: u32) -> Hsla {
    rgb(u).into()
}

impl Cores {
    fn de(escuro: bool) -> Self {
        if escuro {
            Cores {
                fundo_no: c(0x24262c),
                borda: c(0x3b3e47),
                cab_neutro: c(0x2f323a),
                texto_cab: c(0xe5e7eb),
                chave: c(0xc4a7f5),
                texto: c(0x98c379),
                numero: c(0x6cb6ff),
                logico: c(0xf08d73),
                nulo: c(0x8b919c),
                resumo: c(0x9aa1ad),
                esmaecido: c(0x5d636e),
                fio: c(0x5f6672),
                destaque: c(0x6cb6ff),
                escuro,
            }
        } else {
            Cores {
                fundo_no: c(0xffffff),
                borda: c(0xd4d7dd),
                cab_neutro: c(0xf1f2f4),
                texto_cab: c(0x1f2328),
                chave: c(0x7e22ce),
                texto: c(0x2e7d32),
                numero: c(0x1d4ed8),
                logico: c(0xc2410c),
                nulo: c(0x6b7280),
                resumo: c(0x6b7280),
                esmaecido: c(0xb0b5bd),
                fio: c(0xa3a9b3),
                destaque: c(0x1d4ed8),
                escuro,
            }
        }
    }

    fn cab(&self, cor: Option<usize>) -> Hsla {
        match cor {
            Some(i) => c(if self.escuro { PALETA_ESCURA[i % 8] } else { PALETA_CLARA[i % 8] }),
            None => self.cab_neutro,
        }
    }

    fn forte(&self, cor: Option<usize>) -> Hsla {
        cor.map_or(self.fio, |i| c(PALETA_FORTE[i % 8]))
    }

    fn valor(&self, v: &Valor) -> Hsla {
        match v {
            Valor::Texto(s) if s.is_empty() => self.esmaecido,
            Valor::Texto(_) => self.texto,
            Valor::Num(_) => self.numero,
            Valor::Bool(_) => self.logico,
            Valor::Nulo => self.nulo,
            Valor::Resumo(_) => self.resumo,
            Valor::Mais(_) => self.destaque,
        }
    }
}

struct Prototipo {
    editor: Entity<EditorState>,
    arquivo: String,
    json: Option<J>,
    nos: Arc<Vec<No>>,
    cfg: Config,
    variante: usize,
    largura_max: f64,
    limite_linhas: usize,
    cw: f64,
    origem: (f64, f64),
    zoom: f64,
    com_texto: bool,
    arraste: Option<Point<Pixels>>,
    area: Rc<Cell<Bounds<Pixels>>>,
    foco: FocusHandle,
    ancora_edicao: Option<String>,
    invalido: bool,
    estado: String,
    leitura: Task<()>,
    _assinatura: Subscription,
}

impl Prototipo {
    fn medidas(&self) -> Medidas {
        Medidas { cw: self.cw, linha: LINHA, cab: CAB, largura_max: self.largura_max, limite_linhas: self.limite_linhas, vao_x: 72., vao_y: 18. }
    }

    fn refazer(&mut self) {
        let Some(j) = &self.json else { return };
        let t = std::time::Instant::now();
        let mut nos = modelo::projetar(j, &self.arquivo, &mut self.cfg);
        let v = &VARIANTES[self.variante];
        layout::posicionar(&mut nos, &self.medidas(), v.eixo, v.vertical);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let alt = nos.iter().map(|n| n.y + n.h).fold(0., f64::max);
        self.estado = format!("{} nós, altura {} px, projeção + layout em {ms:.1} ms", milhar(nos.len()), milhar(alt as usize));
        eprintln!("[layout] variante {} | {}", v.nome, self.estado);
        self.nos = Arc::new(nos);
    }

    fn posicao(&self, caminho: &str) -> Option<(f64, f64)> {
        self.nos.iter().find(|n| n.caminho == caminho).map(|n| (n.x, n.y))
    }

    /// Mantém o Nó `caminho` no mesmo lugar da tela depois de `f`.
    fn com_ancora(&mut self, caminho: Option<String>, f: impl FnOnce(&mut Self)) {
        let antes = caminho.as_deref().and_then(|c| self.posicao(c));
        f(self);
        if let (Some(a), Some(d)) = (antes, caminho.as_deref().and_then(|c| self.posicao(c))) {
            self.origem.0 += d.0 - a.0;
            self.origem.1 += d.1 - a.1;
            eprintln!("[ancora] {} moveu ({:.0}, {:.0}) no Diagrama; tela compensada", caminho.unwrap(), d.0 - a.0, d.1 - a.1);
        }
    }

    fn reler(&mut self, cx: &mut Context<Self>) {
        let texto = self.editor.read(cx).text().to_string();
        self.leitura = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(150)).await;
            this.update(cx, |this, cx| {
                match modelo::ler(&texto) {
                    Some(j) => {
                        this.json = Some(j);
                        this.invalido = false;
                        let ancora = this.ancora_edicao.clone();
                        this.com_ancora(ancora, Self::refazer);
                    }
                    None => this.invalido = true,
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn recolher(&mut self, id: &str) {
        let no = self.nos.iter().find(|n| n.linhas.iter().any(|l| l.id == id)).map(|n| n.caminho.clone());
        if !self.cfg.recolhidos.remove(id) {
            self.cfg.recolhidos.insert(id.to_string());
        }
        self.com_ancora(no, Self::refazer);
    }

    fn abrir_lote(&mut self, id: &str) {
        let no = self.nos.iter().find(|n| n.linhas.iter().any(|l| l.id == id)).map(|n| n.caminho.clone());
        *self.cfg.abertos.entry(id.to_string()).or_default() += 1;
        self.com_ancora(no, Self::refazer);
    }

    fn para_diagrama(&self, p: Point<Pixels>) -> (f64, f64) {
        let a = self.area.get().origin;
        (self.origem.0 + f32::from(p.x - a.x) as f64 / self.zoom, self.origem.1 + f32::from(p.y - a.y) as f64 / self.zoom)
    }

    fn clique(&mut self, p: Point<Pixels>) -> bool {
        let (x, y) = self.para_diagrama(p);
        let Some(n) = self.nos.iter().find(|n| x >= n.x && x <= n.x + n.w && y >= n.y && y <= n.y + n.h) else {
            return false;
        };
        let cab = if n.fantasma { 0. } else { CAB };
        let ry = y - n.y - cab;
        let Some(l) = n.linhas.iter().rev().find(|l| ry >= l.y) else { return false };
        let id = l.id.clone();
        if matches!(l.valor, Valor::Mais(_)) {
            self.abrir_lote(&id);
            return true;
        }
        if l.tem_filhos && x >= n.x + n.w - BOTAO {
            self.recolher(&id);
            return true;
        }
        false
    }

    fn zoom_em(&mut self, fator: f64, p: Point<Pixels>) {
        let a = self.area.get().origin;
        let (dx, dy) = (f32::from(p.x - a.x) as f64, f32::from(p.y - a.y) as f64);
        let novo = (self.zoom * fator).clamp(0.02, 4.);
        self.origem.0 += dx / self.zoom - dx / novo;
        self.origem.1 += dy / self.zoom - dy / novo;
        self.zoom = novo;
    }

    fn enquadrar(&mut self) {
        let b = self.area.get();
        let (w, h) = (f32::from(b.size.width) as f64, f32::from(b.size.height) as f64);
        let larg = self.nos.iter().map(|n| n.x + n.w).fold(0., f64::max);
        let alt = self.nos.iter().map(|n| n.y + n.h).fold(0., f64::max);
        if w < 10. || larg <= 0. {
            return;
        }
        self.zoom = ((w - 60.) / larg).min((h - 90.) / alt).min(1.);
        self.origem = (-30. / self.zoom, -30. / self.zoom);
    }

    fn trocar_variante(&mut self, passo: isize) {
        self.variante = (self.variante as isize + passo).rem_euclid(VARIANTES.len() as isize) as usize;
        self.refazer();
    }

    fn desenho(&self, cx: &Context<Self>) -> impl IntoElement {
        let (nos, (ox, oy), z, area) = (self.nos.clone(), self.origem, self.zoom, self.area.clone());
        let v = &VARIANTES[self.variante];
        let (conexao, estilo) = (v.conexao, v.cor);
        let cores = Cores::de(cx.theme().mode.is_dark());
        let com_texto = self.com_texto && z >= 0.35;
        canvas(
            move |b, _, _| area.set(b),
            move |b, _, window, cx| {
                let (w, h) = (f32::from(b.size.width) as f64 / z, f32::from(b.size.height) as f64 / z);
                let (vx0, vy0, vx1, vy1) = (ox - 20., oy - 20., ox + w + 20., oy + h + 20.);
                let esc = |v: f64| px((v * z) as f32);
                let tela = |x: f64, y: f64| point(b.origin.x + esc(x - ox), b.origin.y + esc(y - oy));
                let fonte = px(((FONTE * z * 2.).round() / 2.) as f32);
                let mono = font("Consolas");
                let negrito = Font { weight: FontWeight::BOLD, ..font("Consolas") };
                let espessura = (1.5 * z).max(1.);
                let escrever = |window: &mut Window, cx: &mut App, s: &str, x: f64, y: f64, cor: Hsla, f: &Font| {
                    if s.is_empty() {
                        return;
                    }
                    let s: SharedString = s.to_string().into();
                    let run = TextRun { len: s.len(), font: f.clone(), color: cor, background_color: None, underline: None, strikethrough: None };
                    let l = window.text_system().shape_line(s, fonte, &[run], None);
                    let _ = l.paint(tela(x, y), esc(LINHA), TextAlign::Left, None, window, cx);
                };
                // Segmentos retos como retângulos, recortados à área visível: troncos têm milhões de pixels.
                let hlinha = |window: &mut Window, x1: f64, x2: f64, y: f64, cor: Hsla| {
                    let (a, bb) = (x1.min(x2).max(vx0), x1.max(x2).min(vx1));
                    if a < bb && y >= vy0 && y <= vy1 {
                        window.paint_quad(fill(Bounds::new(tela(a, y - espessura / z / 2.), size(esc(bb - a), px(espessura as f32))), cor));
                    }
                };
                let vlinha = |window: &mut Window, x: f64, y1: f64, y2: f64, cor: Hsla| {
                    let (a, bb) = (y1.min(y2).max(vy0), y1.max(y2).min(vy1));
                    if a < bb && x >= vx0 && x <= vx1 {
                        window.paint_quad(fill(Bounds::new(tela(x - espessura / z / 2., a), size(px(espessura as f32), esc(bb - a))), cor));
                    }
                };
                let canto = |window: &mut Window, de: (f64, f64), ctrl: (f64, f64), ate: (f64, f64), cor: Hsla| {
                    if ctrl.0 < vx0 || ctrl.0 > vx1 || ctrl.1 < vy0 || ctrl.1 > vy1 {
                        return;
                    }
                    let mut p = PathBuilder::stroke(px(espessura as f32));
                    p.move_to(tela(de.0, de.1));
                    p.curve_to(tela(ate.0, ate.1), tela(ctrl.0, ctrl.1));
                    if let Ok(p) = p.build() {
                        window.paint_path(p, cor);
                    }
                };
                let cab_de = |n: &No| if n.fantasma { 0. } else { CAB };
                let entrada = |n: &No| n.y + if n.fantasma { n.h / 2. } else { CAB / 2. };

                window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| {
                    // 1. Conexões, por baixo dos Nós.
                    if z >= 0.2 {
                        for p in nos.iter() {
                            let mut k = 0.;
                            for l in &p.linhas {
                                if l.filhos.is_empty() {
                                    continue;
                                }
                                let (x0, y0) = (p.x + p.w, p.y + cab_de(p) + l.y + LINHA / 2.);
                                let kids: Vec<&No> = l.filhos.iter().map(|&f| &nos[f]).collect();
                                let x_min = kids.iter().map(|n| n.x).fold(f64::MAX, f64::min);
                                let x_max = kids.iter().map(|n| n.x).fold(0., f64::max);
                                let ytop = kids.iter().map(|n| entrada(n)).fold(y0, f64::min);
                                let ybot = kids.iter().map(|n| entrada(n)).fold(y0, f64::max);
                                if x_max < vx0 || x0 > vx1 || ybot < vy0 || ytop > vy1 {
                                    k += 1.;
                                    continue;
                                }
                                let cor = if estilo == EstiloCor::Lateral { cores.forte(kids[0].cor) } else { cores.fio };
                                match conexao {
                                    Conexao::Curva => {
                                        for n in &kids {
                                            let (x1, y1) = (n.x, entrada(n));
                                            if y0.max(y1) < vy0 || y0.min(y1) > vy1 {
                                                continue;
                                            }
                                            let d = (x1 - x0) / 2.;
                                            let mut c = PathBuilder::stroke(px(espessura as f32));
                                            c.move_to(tela(x0, y0));
                                            c.cubic_bezier_to(tela(x1, y1), tela(x0 + d, y0), tela(x1 - d, y1));
                                            if let Ok(c) = c.build() {
                                                window.paint_path(c, cor);
                                            }
                                        }
                                    }
                                    Conexao::Ortogonal(raio) => {
                                        // Tronco por Campo; o Campo de cima fica mais à direita para não cruzar.
                                        let tx = (x_min - 16. - k * 7.).max(x0 + 10.);
                                        let r = raio.min((ybot - ytop) / 2.);
                                        // Pontas: (y, vem da esquerda?).
                                        let mut pontas: Vec<(f64, bool, f64)> = vec![(y0, true, x0)];
                                        pontas.extend(kids.iter().map(|n| (entrada(n), false, n.x)));
                                        let no_topo = pontas.iter().filter(|p| (p.0 - ytop).abs() < 0.5).count();
                                        let no_fundo = pontas.iter().filter(|p| (p.0 - ybot).abs() < 0.5).count();
                                        let curva_topo = no_topo == 1 && r > 0.5;
                                        let curva_fundo = no_fundo == 1 && r > 0.5;
                                        vlinha(window, tx, ytop + if curva_topo { r } else { 0. }, ybot - if curva_fundo { r } else { 0. }, cor);
                                        for &(y, esquerda, x) in &pontas {
                                            let topo = curva_topo && (y - ytop).abs() < 0.5;
                                            let fundo = curva_fundo && (y - ybot).abs() < 0.5;
                                            let recuo = if topo || fundo { r } else { 0. };
                                            let sinal = if esquerda { -1. } else { 1. };
                                            hlinha(window, x, tx + sinal * recuo, y, cor);
                                            if topo {
                                                canto(window, (tx + sinal * r, y), (tx, y), (tx, y + r), cor);
                                            }
                                            if fundo {
                                                canto(window, (tx + sinal * r, y), (tx, y), (tx, y - r), cor);
                                            }
                                        }
                                    }
                                }
                                k += 1.;
                            }
                        }
                    }
                    // 2. Nós.
                    for n in nos.iter() {
                        if n.x > vx1 || n.x + n.w < vx0 || n.y > vy1 || n.y + n.h < vy0 {
                            continue;
                        }
                        let caixa = Bounds::new(tela(n.x, n.y), size(esc(n.w), esc(n.h)));
                        let raio = esc(6.);
                        if n.fantasma {
                            window.paint_quad(quad(caixa, raio, cores.cab_neutro, px(1.), cores.borda, BorderStyle::Dashed));
                        } else {
                            window.paint_quad(quad(caixa, raio, cores.fundo_no, px(1.), cores.borda, BorderStyle::Solid));
                            let cab = Bounds::new(tela(n.x, n.y), size(esc(n.w), esc(CAB)));
                            let cantos = Corners { top_left: raio, top_right: raio, bottom_left: px(0.), bottom_right: px(0.) };
                            let transparente = Hsla::transparent_black();
                            let mut cor_nome = cores.texto_cab;
                            match estilo {
                                EstiloCor::Cabecalho => window.paint_quad(quad(cab, cantos, cores.cab(n.cor), px(0.), transparente, BorderStyle::Solid)),
                                EstiloCor::Faixa => {
                                    window.paint_quad(quad(cab, cantos, cores.cab_neutro, px(0.), transparente, BorderStyle::Solid));
                                    if n.cor.is_some() {
                                        let faixa = Bounds::new(tela(n.x, n.y), size(esc(n.w), esc(4.)));
                                        window.paint_quad(quad(faixa, cantos, cores.forte(n.cor), px(0.), transparente, BorderStyle::Solid));
                                    }
                                }
                                EstiloCor::Lateral => {
                                    let tarja = Bounds::new(tela(n.x, n.y), size(esc(4.), esc(n.h)));
                                    let c2 = Corners { top_left: raio, bottom_left: raio, top_right: px(0.), bottom_right: px(0.) };
                                    window.paint_quad(quad(tarja, c2, cores.forte(n.cor), px(0.), transparente, BorderStyle::Solid));
                                    if n.cor.is_some() {
                                        cor_nome = cores.forte(n.cor);
                                    }
                                }
                            }
                            window.paint_quad(fill(Bounds::new(tela(n.x, n.y + CAB), size(esc(n.w), px(1.))), cores.borda));
                            if com_texto {
                                escrever(window, cx, &n.nome, n.x + PAD, n.y + (CAB - LINHA) / 2. + 1., cor_nome, &negrito);
                            }
                        }
                        if !com_texto {
                            continue;
                        }
                        let topo = n.y + cab_de(n);
                        let xv = n.x + PAD + n.chave_w + if n.chave_w > 0. { GAP } else { 0. };
                        for l in &n.linhas {
                            let y = topo + l.y;
                            if y > vy1 || y + l.quebra.len() as f64 * LINHA < vy0 {
                                continue;
                            }
                            if let Some(k) = &l.chave {
                                let maxc = (n.chave_w / CW.with(|c| c.get())).round() as usize;
                                let mut k2: String = k.chars().take(maxc).collect();
                                if k.chars().count() > maxc && maxc > 1 {
                                    k2 = k.chars().take(maxc - 1).collect::<String>() + "…";
                                }
                                escrever(window, cx, &k2, n.x + PAD, y, cores.chave, &mono);
                            }
                            let mut x = xv;
                            if let Valor::Texto(s) = &l.valor
                                && let Some((r, g, bl, hsl)) = cor_css(s)
                            {
                                let cor: Hsla = if hsl { hsla(r, g, bl, 1.) } else { Rgba { r, g, b: bl, a: 1. }.into() };
                                let q = Bounds::new(tela(x, y + (LINHA - 11.) / 2.), size(esc(11.), esc(11.)));
                                window.paint_quad(quad(q, esc(2.), cor, px(1.), cores.borda, BorderStyle::Solid));
                                x += AMOSTRA;
                            }
                            let cor = if n.fantasma { cores.destaque } else { cores.valor(&l.valor) };
                            for (i, q) in l.quebra.iter().enumerate() {
                                let x = if n.fantasma { n.x + PAD } else { x };
                                escrever(window, cx, q, x, y + i as f64 * LINHA, cor, &mono);
                            }
                            if l.tem_filhos {
                                let s = 15.;
                                let bx = n.x + n.w - BOTAO + (BOTAO - s) / 2. - 2.;
                                let q = Bounds::new(tela(bx, y + (LINHA - s) / 2.), size(esc(s), esc(s)));
                                window.paint_quad(quad(q, esc(3.), cores.cab_neutro, px(1.), cores.borda, BorderStyle::Solid));
                                let sinal = if l.recolhido { "+" } else { "−" };
                                escrever(window, cx, sinal, bx + 3.5, y, cores.resumo, &negrito);
                            }
                        }
                    }
                });
            },
        )
        .size_full()
    }
}

thread_local! {
    static CW: Cell<f64> = const { Cell::new(0.) };
}

impl Render for Prototipo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let v = &VARIANTES[self.variante];
        let barra = format!(
            "{} | largura máx. {} px, {} linhas/campo, lote {} campos, lote de nós {} | zoom {:.0}% | {}{}",
            v.nome,
            self.largura_max,
            self.limite_linhas,
            self.cfg.lote_linhas,
            if self.cfg.lote_nos == 0 { "desligado".to_string() } else { self.cfg.lote_nos.to_string() },
            self.zoom * 100.,
            self.estado,
            if self.invalido { " | JSON inválido: Diagrama na última versão válida" } else { "" }
        );
        let seletor = div()
            .absolute()
            .bottom_4()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(gpui::black().opacity(0.82))
                    .text_color(gpui::white())
                    .shadow_lg()
                    .child(Button::new("ant").label("◀").on_click(cx.listener(|this, _, _, cx| {
                        this.trocar_variante(-1);
                        cx.notify();
                    })))
                    .child(format!("PROTÓTIPO  {}", v.nome))
                    .child(Button::new("prox").label("▶").on_click(cx.listener(|this, _, _, cx| {
                        this.trocar_variante(1);
                        cx.notify();
                    }))),
            );
        let diagrama = div()
            .id("diagrama")
            .track_focus(&self.foco)
            .relative()
            .size_full()
            .overflow_hidden()
            .child(self.desenho(cx))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let dy = f32::from(e.delta.pixel_delta(px(20.)).y) as f64;
                this.zoom_em((dy * 0.003).exp(), e.position);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    window.focus(&this.foco, cx);
                    if this.clique(e.position) {
                        cx.notify();
                    } else {
                        this.arraste = Some(e.position);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button != Some(MouseButton::Left) {
                    this.arraste = None;
                }
                if let Some(a) = this.arraste {
                    this.origem.0 -= f32::from(e.position.x - a.x) as f64 / this.zoom;
                    this.origem.1 -= f32::from(e.position.y - a.y) as f64 / this.zoom;
                    this.arraste = Some(e.position);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.arraste = None))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                match e.keystroke.key.as_str() {
                    "left" => this.trocar_variante(-1),
                    "right" => this.trocar_variante(1),
                    "t" => {
                        let modo = if cx.theme().mode.is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
                        Theme::change(modo, Some(window), cx);
                    }
                    "l" => {
                        this.cfg.lote_nos = if this.cfg.lote_nos == 0 { 50 } else { 0 };
                        this.refazer();
                    }
                    "f" => this.enquadrar(),
                    _ => return,
                }
                cx.notify();
            }))
            .child(seletor);
        let botoes = div()
            .h_flex()
            .gap_2()
            .p_1()
            .child(Button::new("tema").label("Claro / escuro (T)").on_click(|_, window, cx| {
                let modo = if cx.theme().mode.is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
                Theme::change(modo, Some(window), cx);
            }))
            .child(Button::new("lote").label("Lote de nós (L)").on_click(cx.listener(|this, _, _, cx| {
                this.cfg.lote_nos = if this.cfg.lote_nos == 0 { 50 } else { 0 };
                this.refazer();
                cx.notify();
            })))
            .child(Button::new("enq").label("Enquadrar (F)").on_click(cx.listener(|this, _, _, cx| {
                this.enquadrar();
                cx.notify();
            })))
            .child("← →: variante. Roda: zoom. Arrastar: mover. Botão −/+ no Campo: Recolher. Linha \"mais N\": próximo Lote.");
        div()
            .v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(botoes)
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("paineis")
                        .child(resizable_panel().size(px(560.)).child(Editor::new(&self.editor).size_full()))
                        .child(resizable_panel().child(diagrama)),
                ),
            )
            .child(div().p_1().text_sm().child(barra))
    }
}

#[derive(Default)]
struct Opcoes {
    variante: usize,
    escuro: bool,
    largura: Option<f64>,
    linhas: Option<usize>,
    lote: Option<usize>,
    lote_nos: Option<usize>,
    zoom: Option<f64>,
    origem: Option<(f64, f64)>,
    enquadrar: bool,
    recolher: Vec<String>,
    recolher_apos: Option<(u64, String)>,
    editar_apos: Option<(u64, String)>,
    ancora: Option<String>,
    sem_texto: bool,
}

fn main() {
    let mut a = std::env::args().skip(1);
    let arquivo = a.next().expect("uso: prototipo-layout <arquivo.json> [opções]");
    let mut o = Opcoes::default();
    while let Some(k) = a.next() {
        let mut prox = || a.next().expect("valor da opção");
        match k.as_str() {
            "--variante" => o.variante = (prox().as_bytes()[0] - b'A') as usize,
            "--tema" => o.escuro = prox() == "escuro",
            "--largura" => o.largura = prox().parse().ok(),
            "--linhas" => o.linhas = prox().parse().ok(),
            "--lote" => o.lote = prox().parse().ok(),
            "--lote-nos" => o.lote_nos = prox().parse().ok(),
            "--zoom" => o.zoom = prox().parse().ok(),
            "--origem" => {
                let v = prox();
                let (x, y) = v.split_once(',').unwrap();
                o.origem = Some((x.parse().unwrap(), y.parse().unwrap()));
            }
            "--enquadrar" => o.enquadrar = true,
            "--recolher" => o.recolher.push(prox()),
            "--recolher-apos" => o.recolher_apos = Some((prox().parse().unwrap(), prox())),
            "--editar-apos" => o.editar_apos = Some((prox().parse().unwrap(), prox())),
            "--ancora" => o.ancora = Some(prox()),
            "--sem-texto" => o.sem_texto = true,
            outro => panic!("opção desconhecida: {outro}"),
        }
    }
    let texto = std::fs::read_to_string(&arquivo).expect("ler o arquivo JSON");
    let nome = std::path::Path::new(&arquivo).file_name().unwrap().to_string_lossy().into_owned();
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        let opcoes = WindowOptions {
            window_bounds: Some(WindowBounds::Maximized(Bounds::centered(None, size(px(1600.), px(900.)), cx))),
            ..Default::default()
        };
        gpui_kit::open_window(opcoes, cx, move |window, cx| {
            window.set_window_title("PROTÓTIPO layout do Diagrama");
            if o.escuro {
                Theme::change(ThemeMode::Dark, Some(window), cx);
            }
            // Largura de um caractere da fonte dos Nós, medida de verdade.
            let run = TextRun { len: 10, font: font("Consolas"), color: gpui::black(), background_color: None, underline: None, strikethrough: None };
            let cw = f32::from(window.text_system().shape_line("0000000000".into(), px(FONTE as f32), &[run], None).width) as f64 / 10.;
            CW.with(|c| c.set(cw));
            let app = cx.new(|cx| {
                let editor = cx.new(|cx| {
                    EditorState::new(window, cx).language("json").line_number(true).folding(false).soft_wrap(false).default_value(texto.clone())
                });
                let _assinatura = cx.subscribe(&editor, |this: &mut Prototipo, _, e: &InputEvent, cx| {
                    if matches!(e, InputEvent::Change) {
                        this.reler(cx);
                    }
                });
                let mut p = Prototipo {
                    editor,
                    arquivo: nome.clone(),
                    json: modelo::ler(&texto),
                    nos: Arc::new(vec![]),
                    cfg: Config {
                        recolhidos: o.recolher.iter().cloned().collect(),
                        lote_linhas: o.lote.unwrap_or(100),
                        lote_nos: o.lote_nos.unwrap_or(50),
                        abertos: Default::default(),
                        cores: Default::default(),
                    },
                    variante: o.variante,
                    largura_max: o.largura.unwrap_or(320.),
                    limite_linhas: o.linhas.unwrap_or(3),
                    cw,
                    origem: o.origem.unwrap_or((-40., -40.)),
                    zoom: o.zoom.unwrap_or(1.),
                    com_texto: !o.sem_texto,
                    arraste: None,
                    area: Default::default(),
                    foco: cx.focus_handle(),
                    ancora_edicao: o.ancora.clone(),
                    invalido: false,
                    estado: String::new(),
                    leitura: Task::ready(()),
                    _assinatura,
                };
                p.invalido = p.json.is_none();
                p.refazer();
                p
            });
            let (enquadrar, recolher_apos, editar_apos) = (o.enquadrar, o.recolher_apos.clone(), o.editar_apos.clone());
            let alvo = app.clone();
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(Duration::from_millis(400)).await;
                    if enquadrar {
                        alvo.update(cx, |p, cx| {
                            p.enquadrar();
                            cx.notify();
                        });
                    }
                    if let Some((ms, id)) = recolher_apos {
                        cx.background_executor().timer(Duration::from_millis(ms)).await;
                        alvo.update(cx, |p, cx| {
                            p.recolher(&id);
                            cx.notify();
                        });
                    }
                    if let Some((ms, agulha)) = editar_apos {
                        cx.background_executor().timer(Duration::from_millis(ms)).await;
                        alvo.update_in(cx, |p, window, cx| {
                            let t = p.editor.read(cx).text().to_string();
                            let fim = t.find(&agulha).expect("agulha no Texto") + agulha.len();
                            p.editor.update(cx, |e, cx| {
                                e.set_selected_range(fim..fim, cx);
                                e.replace("\n      \"novo_campo\": \"inserido pela edição\",\n      \"outro\": 42,", window, cx);
                            });
                            eprintln!("[edicao] inserido após {agulha:?}");
                        })
                        .ok();
                    }
                })
                .detach();
            app
        })
        .detach_and_log_err(cx);
    });
}
