//! Tamanho e posição dos Nós, e traçado das Conexões. Medidas em pixels, com zoom de 100%.

use crate::{
    analise::{Tipo, caracteres},
    conteudo::{Conteudo, Mudanca, origem},
    cor::{Cor, ler_cor},
    projecao::{Campo, Linha, No, Projecao, TipoDeNo},
    quebra::{colunas, cortar, quebrar},
};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

/// Tamanho da fonte Consolas nos Nós.
pub const FONTE: f64 = 13.;
/// Largura de uma coluna da Consolas nesse tamanho. O avanço da fonte é de 1126/2048 do tamanho.
pub const COLUNA: f64 = FONTE * 1126. / 2048.;
pub const ALTURA_DA_LINHA: f64 = 22.;
pub const ALTURA_DO_CABECALHO: f64 = 26.;
/// Entre as bordas laterais do Nó e o texto.
pub const MARGEM: f64 = 10.;
/// Lado do quadrado que mostra a cor de um valor.
pub const AMOSTRA: f64 = 11.;

pub const RAIO_DO_NO: f64 = 6.;
pub const RAIO_DA_AMOSTRA: f64 = 2.;
pub const ESPESSURA_DA_CONEXAO: f64 = 1.5;

const MARGEM_DE_BAIXO: f64 = 4.;
const LARGURA_MAXIMA: f64 = 320.;
/// Parte da largura máxima que as chaves podem ocupar.
const PARTE_DAS_CHAVES: f64 = 0.4;
const ENTRE_CHAVE_E_VALOR: f64 = 14.;
const ENTRE_AMOSTRA_E_VALOR: f64 = 5.;
const LINHAS_POR_CAMPO: usize = 3;

/// Lado do botão de Recolher, e o seu espaço até o valor.
pub const BOTAO: f64 = 14.;
const ENTRE_VALOR_E_BOTAO: f64 = 10.;

const ENTRE_COLUNAS: f64 = 72.;
const ENTRE_SUBARVORES: f64 = 18.;
const ENTRE_TRONCOS: f64 = 7.;
const RAIO: f64 = 8.;
/// Distância mínima do tronco aos Nós de cada lado.
const ANTES_DO_TRONCO: f64 = 10.;
const DEPOIS_DO_TRONCO: f64 = 16.;

const NOS_POR_CONSULTA: usize = 1024;

/// Textos que o Diagrama acrescenta aos do Documento, no idioma da interface.
#[derive(Clone, Debug)]
pub struct Rotulos {
    /// Cabeçalho do Nó raiz.
    pub documento: String,
    pub documento_vazio: String,
    /// Resumo de um objeto.
    pub chaves: Contagem,
    /// Resumo de um array.
    pub itens: Contagem,
    pub mais_campos: Contagem,
    pub mais_itens: Contagem,
    pub campos_ocultos: Contagem,
}

/// Texto com um número no lugar de `{n}`.
#[derive(Clone, Debug)]
pub struct Contagem {
    pub um: String,
    pub varios: String,
}

impl Contagem {
    fn de(&self, quantos: usize) -> String {
        let modelo = if quantos == 1 { &self.um } else { &self.varios };
        modelo.replace("{n}", &quantos.to_string())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Retangulo {
    pub x: f64,
    pub y: f64,
    pub largura: f64,
    pub altura: f64,
}

impl Retangulo {
    pub fn direita(self) -> f64 {
        self.x + self.largura
    }

    pub fn baixo(self) -> f64 {
        self.y + self.altura
    }

    pub fn encosta(self, outro: Self) -> bool {
        self.x <= outro.direita()
            && outro.x <= self.direita()
            && self.y <= outro.baixo()
            && outro.y <= self.baixo()
    }

    pub fn contem(self, x: f64, y: f64) -> bool {
        self.x <= x && x <= self.direita() && self.y <= y && y <= self.baixo()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estilo {
    Texto,
    TextoVazio,
    Numero,
    Booleano,
    Nulo,
    Resumo,
    /// Linha que mostra o próximo Lote, ou que abre a lista de chaves ocultas.
    Mais,
    DocumentoVazio,
}

/// O que se lê em um Campo.
#[derive(Clone, Debug)]
pub struct Exibido {
    /// Ausente nas linhas sem chave, que começam na margem do Nó.
    pub chave: Option<String>,
    pub valor: Vec<String>,
    pub estilo: Estilo,
    /// Cor do valor, se ele inteiro for uma.
    pub amostra: Option<Cor>,
}

/// Linha que liga um Campo aos seus Nós.
#[derive(Clone, Debug)]
pub struct Conexao {
    /// Saída, na borda direita do Nó do Campo.
    x: f64,
    y: f64,
    /// Posição horizontal do tronco.
    tronco: f64,
    /// Nós ligados, em sequência de cima para baixo.
    pub filhos: Range<usize>,
}

impl Conexao {
    /// Só a parte que chega a estes Nós.
    pub fn ate(&self, filhos: Range<usize>) -> Self {
        Self { filhos, ..self.clone() }
    }
}

/// Parte de uma Conexão.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Traco {
    /// Segmento horizontal ou vertical.
    Reta { de: (f64, f64), ate: (f64, f64) },
    /// Curva quadrática que arredonda o canto.
    Canto { de: (f64, f64), canto: (f64, f64), ate: (f64, f64) },
}

#[derive(Clone, Copy, Debug)]
struct Posicao {
    /// A partir do topo do Nó.
    y: f64,
    linhas: usize,
}

/// Diagrama pronto para desenhar.
#[derive(Clone, Debug)]
pub struct Diagrama {
    projecao: Projecao,
    rotulos: Rotulos,
    /// Na ordem dos Nós.
    caixas: Vec<Retangulo>,
    /// Largura da coluna de chaves de cada Nó, com o espaço até os valores.
    chaves: Vec<f64>,
    /// Na ordem dos Campos.
    posicoes: Vec<Posicao>,
    conexoes: Vec<Conexao>,
    /// Nó com lugar para mais uma linha, e onde ela fica a partir do topo dele.
    vaga: Option<(usize, f64)>,
    largura: f64,
    altura: f64,
}

impl Diagrama {
    /// Mede e posiciona os Nós. Devolve `None` se for cancelado.
    pub fn novo(projecao: Projecao, rotulos: Rotulos, cancelar: &AtomicBool) -> Option<Self> {
        let quantos = projecao.nos().len();
        let mut diagrama = Self {
            caixas: Vec::with_capacity(quantos),
            chaves: Vec::with_capacity(quantos),
            posicoes: Vec::with_capacity(projecao.campos().len()),
            conexoes: Vec::new(),
            vaga: None,
            largura: 0.,
            altura: 0.,
            projecao,
            rotulos,
        };
        for no in 0..quantos {
            if no.is_multiple_of(NOS_POR_CONSULTA) && cancelar.load(Ordering::Relaxed) {
                return None;
            }
            diagrama.medir(no);
        }
        diagrama.posicionar();
        diagrama.conectar();
        Some(diagrama)
    }

    /// O mesmo Diagrama, com lugar para mais uma linha no Nó, antes do Campo `antes_de` ou no fim.
    pub fn com_vaga(&self, no: usize, antes_de: usize) -> Self {
        let campos = self.no(no).campos.clone();
        let y = match campos.clone().next_back() {
            None => ALTURA_DO_CABECALHO,
            Some(_) if antes_de < campos.end => self.posicoes[antes_de].y,
            Some(ultimo) => {
                let Posicao { y, linhas } = self.posicoes[ultimo];
                y + linhas as f64 * ALTURA_DA_LINHA
            }
        };
        let mut novo =
            Self { vaga: Some((no, y)), largura: 0., conexoes: Vec::new(), ..self.clone() };
        for posicao in &mut novo.posicoes[antes_de..campos.end] {
            posicao.y += ALTURA_DA_LINHA;
        }
        // Um Nó sem linhas também não tem a margem de baixo.
        let margem = if campos.is_empty() { MARGEM_DE_BAIXO } else { 0. };
        novo.caixas[no].altura += ALTURA_DA_LINHA + margem;
        novo.posicionar();
        novo.conectar();
        novo
    }

    /// Nó e lugar abertos por [`Self::com_vaga`], de borda a borda dele.
    pub fn vaga(&self) -> Option<(usize, Retangulo)> {
        let (no, y) = self.vaga?;
        let caixa = self.caixas[no];
        Some((no, Retangulo { y: caixa.y + y, altura: ALTURA_DA_LINHA, ..caixa }))
    }

    pub fn projecao(&self) -> &Projecao {
        &self.projecao
    }

    pub fn largura(&self) -> f64 {
        self.largura
    }

    pub fn altura(&self) -> f64 {
        self.altura
    }

    pub fn caixa(&self, no: usize) -> Retangulo {
        self.caixas[no]
    }

    /// Nós que aparecem na área.
    pub fn nos_em(&self, area: Retangulo) -> impl Iterator<Item = usize> {
        let caixas = self.caixas.iter().enumerate();
        caixas.filter(move |(_, caixa)| caixa.encosta(area)).map(|(no, _)| no)
    }

    /// Nó e Campo no ponto.
    pub fn em(&self, x: f64, y: f64) -> Option<(usize, Option<usize>)> {
        let no = self.caixas.iter().position(|caixa| caixa.contem(x, y))?;
        let y = y - self.caixas[no].y;
        let campo = self.no(no).campos.clone().find(|&campo| {
            let Posicao { y: topo, linhas } = self.posicoes[campo];
            topo <= y && y < topo + linhas as f64 * ALTURA_DA_LINHA
        });
        Some((no, campo))
    }

    /// Cabeçalho do Nó, já cortado para caber. Ausente no Nó "mais".
    pub fn cabecalho(&self, no: usize) -> Option<String> {
        let maximo = em_colunas(LARGURA_MAXIMA - 2. * MARGEM);
        if self.no(no).tipo == TipoDeNo::Mais {
            return None;
        }
        Some(match self.projecao.nome(no) {
            None => cortar(self.rotulos.documento.chars(), maximo),
            Some((nome, indice)) => cortar(nome.chars(), maximo - colunas(&indice)) + &indice,
        })
    }

    /// Topo do Campo, no Diagrama.
    pub fn topo_do_campo(&self, no: usize, campo: usize) -> f64 {
        self.caixas[no].y + self.posicoes[campo].y
    }

    /// Linha inteira do Campo, de borda a borda do Nó.
    pub fn linha_do_campo(&self, no: usize, campo: usize) -> Retangulo {
        let altura = self.posicoes[campo].linhas as f64 * ALTURA_DA_LINHA;
        Retangulo { y: self.topo_do_campo(no, campo), altura, ..self.caixas[no] }
    }

    /// Botão de Recolher. Ausente se nada parte do Campo.
    pub fn botao(&self, no: usize, campo: usize) -> Option<Retangulo> {
        let Campo { filhos, recolhido, .. } = self.campo(campo);
        (*recolhido || !filhos.is_empty()).then(|| Retangulo {
            x: self.caixas[no].direita() - MARGEM - BOTAO,
            y: self.topo_do_campo(no, campo) + (ALTURA_DA_LINHA - BOTAO) / 2.,
            largura: BOTAO,
            altura: BOTAO,
        })
    }

    /// Onde começam os valores dos Campos com chave, no Diagrama.
    pub fn x_dos_valores(&self, no: usize) -> f64 {
        self.caixas[no].x + MARGEM + self.chaves[no]
    }

    /// Distância que a amostra de cor afasta o texto do valor.
    pub const fn recuo_da_amostra() -> f64 {
        AMOSTRA + ENTRE_AMOSTRA_E_VALOR
    }

    /// O que se lê no Campo. É calculado a cada chamada, para não guardar cópias do Texto.
    pub fn exibido(&self, no: usize, campo: usize) -> Exibido {
        self.exibir(no, campo, self.chaves[no])
    }

    /// Valor de um item desta ou de outra versão do Documento, em até `maximo` colunas. Vale para
    /// os que não aparecem no Diagrama.
    pub fn em_uma_linha(&self, conteudo: &Conteudo, item: usize, maximo: usize) -> String {
        let escrito = conteudo.valor(item);
        let quantos = || conteudo.estrutura().filhos(item).count();
        match conteudo.item(item).tipo {
            Tipo::Objeto => self.rotulos.chaves.de(quantos()),
            Tipo::Array => self.rotulos.itens.de(quantos()),
            Tipo::Texto if escrito != "\"\"" => cortar(caracteres(escrito), maximo),
            _ => cortar(escrito.chars(), maximo),
        }
    }

    pub fn conexoes(&self) -> &[Conexao] {
        &self.conexoes
    }

    /// Traça a parte da Conexão que aparece na área. Os troncos podem ter milhões de pixels, e por
    /// isso as retas são cortadas na área.
    pub fn tracar(&self, conexao: &Conexao, area: Retangulo, mut desenhar: impl FnMut(Traco)) {
        let Conexao { x, y, tronco, ref filhos } = *conexao;
        let entrada = |no: usize| self.entrada(no);
        let destino = self.caixas[filhos.start].x;
        let primeira = entrada(filhos.start);
        let ultima = entrada(filhos.end - 1);
        let topo = y.min(primeira);
        let fundo = y.max(ultima);
        if x > area.direita() || destino < area.x || topo > area.baixo() || fundo < area.y {
            return;
        }

        // O tronco só vira um canto na ponta em que há uma linha só. A curva termina antes da linha
        // seguinte, ou deixaria um vão entre as duas.
        let segunda = entrada(filhos.end.min(filhos.start + 2) - 1);
        let penultima = entrada(filhos.start.max(filhos.end.saturating_sub(2)));
        let raio = |ponta: f64, do_filho: f64, vizinha: f64| {
            let seguinte = match (y == ponta, do_filho == ponta) {
                (true, false) => do_filho,
                (false, true) if vizinha == do_filho => y,
                (false, true) if (vizinha - ponta).abs() < (y - ponta).abs() => vizinha,
                (false, true) => y,
                _ => ponta,
            };
            RAIO.min((seguinte - ponta).abs() / 2.)
        };
        let raio_no_topo = raio(topo, primeira, segunda);
        let raio_no_fundo = raio(fundo, ultima, penultima);

        let (inicio, fim) = (topo + raio_no_topo, fundo - raio_no_fundo);
        let (inicio, fim) = (inicio.max(area.y), fim.min(area.baixo()));
        if inicio < fim {
            desenhar(Traco::Reta { de: (tronco, inicio), ate: (tronco, fim) });
        }

        let mut ramal = |de: f64, y: f64| {
            if y < area.y - RAIO || y > area.baixo() + RAIO {
                return;
            }
            let (raio, sentido) = if y == topo && raio_no_topo > 0. {
                (raio_no_topo, 1.)
            } else if y == fundo {
                (raio_no_fundo, -1.)
            } else {
                (0., 0.)
            };
            let encontro = if de < tronco { tronco - raio } else { tronco + raio };
            desenhar(Traco::Reta { de: (de, y), ate: (encontro, y) });
            if raio > 0. {
                desenhar(Traco::Canto {
                    de: (encontro, y),
                    canto: (tronco, y),
                    ate: (tronco, y + sentido * raio),
                });
            }
        };
        ramal(x, y);
        // As entradas estão em ordem: só as que aparecem são percorridas.
        let caixas = &self.caixas[filhos.clone()];
        let primeiro = caixas.partition_point(|caixa| caixa.baixo() < area.y - RAIO);
        let visiveis = caixas[primeiro..].iter().take_while(|caixa| caixa.y <= area.baixo() + RAIO);
        for (no, _) in (filhos.start + primeiro..).zip(visiveis) {
            ramal(destino, entrada(no));
        }
    }

    /// Quanto o Nó que contém a posição do Texto saiu do lugar em relação a um Diagrama anterior.
    ///
    /// Se o Nó não existia, vale o pai. Se o pai também não existia, nada se moveu.
    pub fn deslocamento(
        &self,
        anterior: &Self,
        mudancas: &[Mudanca],
        posicao: usize,
    ) -> (f64, f64) {
        let no = self.projecao.no_da_posicao(posicao);
        let candidatos = [Some(no), self.no(no).pai];
        let deslocamento = candidatos.into_iter().flatten().find_map(|no| {
            let antigo = match self.no(no).item {
                Some(item) if no > 0 => {
                    let (antes, agora) = (anterior.projecao.conteudo(), self.projecao.conteudo());
                    anterior.projecao.no_do_item(origem(item, antes, agora, mudancas)?)?
                }
                // O Nó raiz existe sempre, seja qual for o valor.
                _ => 0,
            };
            let (antes, agora) = (anterior.caixas[antigo], self.caixas[no]);
            Some((agora.x - antes.x, agora.y - antes.y))
        });
        deslocamento.unwrap_or_default()
    }

    fn no(&self, no: usize) -> &No {
        &self.projecao.nos()[no]
    }

    fn campo(&self, campo: usize) -> &Campo {
        &self.projecao.campos()[campo]
    }

    /// Altura em que as Conexões chegam ao Nó.
    fn entrada(&self, no: usize) -> f64 {
        let caixa = self.caixas[no];
        let altura =
            if self.no(no).tipo == TipoDeNo::Mais { caixa.altura } else { ALTURA_DO_CABECALHO };
        caixa.y + altura / 2.
    }

    /// Chave ou índice do Campo, já cortado para caber.
    fn chave(&self, no: usize, campo: usize) -> Option<String> {
        let Linha::Valor { item, .. } = self.campo(campo).linha else { return None };
        let maximo = em_colunas(LARGURA_MAXIMA * PARTE_DAS_CHAVES);
        match self.no(no).tipo {
            TipoDeNo::Objeto => Some(cortar(self.projecao.conteudo().chave(item), maximo)),
            TipoDeNo::Lista => Some((campo - self.no(no).campos.start).to_string()),
            TipoDeNo::Raiz | TipoDeNo::Mais => None,
        }
    }

    fn exibir(&self, no: usize, campo: usize, largura_das_chaves: f64) -> Exibido {
        let chave = self.chave(no, campo);
        let inteira = LARGURA_MAXIMA - 2. * MARGEM;
        let sem_chave = |texto: String, estilo| Exibido {
            chave: None,
            valor: vec![cortar(texto.chars(), em_colunas(inteira))],
            estilo,
            amostra: None,
        };
        let (item, quantos) = match self.campo(campo).linha {
            Linha::Valor { item, quantos } => (item, quantos),
            Linha::Mais { quantos } => {
                let rotulo = match self.no(no).tipo {
                    TipoDeNo::Mais => &self.rotulos.mais_itens,
                    _ => &self.rotulos.mais_campos,
                };
                return sem_chave(rotulo.de(quantos), Estilo::Mais);
            }
            Linha::Ocultos { quantos } => {
                return sem_chave(self.rotulos.campos_ocultos.de(quantos), Estilo::Mais);
            }
            Linha::DocumentoVazio => {
                return sem_chave(self.rotulos.documento_vazio.clone(), Estilo::DocumentoVazio);
            }
        };

        let livre = if chave.is_some() { inteira - largura_das_chaves } else { inteira };
        let conteudo = self.projecao.conteudo();
        let escrito = conteudo.valor(item);
        let quebrado = |texto: &mut dyn Iterator<Item = char>, livre: f64| {
            quebrar(texto, em_colunas(livre), LINHAS_POR_CAMPO)
        };
        let mut amostra = None;
        let (valor, estilo) = match conteudo.item(item).tipo {
            Tipo::Objeto => (vec![self.rotulos.chaves.de(quantos)], Estilo::Resumo),
            Tipo::Array => (vec![self.rotulos.itens.de(quantos)], Estilo::Resumo),
            Tipo::Texto if escrito == "\"\"" => (vec![escrito.to_owned()], Estilo::TextoVazio),
            Tipo::Texto => {
                amostra = ler_cor(&escrito[1..escrito.len() - 1]);
                let recuo = if amostra.is_some() { Self::recuo_da_amostra() } else { 0. };
                (quebrado(&mut caracteres(escrito), livre - recuo), Estilo::Texto)
            }
            Tipo::Numero => (quebrado(&mut escrito.chars(), livre), Estilo::Numero),
            Tipo::Booleano => (vec![escrito.to_owned()], Estilo::Booleano),
            Tipo::Nulo => (vec![escrito.to_owned()], Estilo::Nulo),
        };
        Exibido { chave, valor, estilo, amostra }
    }

    /// Calcula o tamanho do Nó e a altura dos seus Campos.
    fn medir(&mut self, no: usize) {
        let campos = self.no(no).campos.clone();
        let chaves = campos.clone().filter_map(|campo| self.chave(no, campo));
        let maior = chaves.map(|chave| colunas(&chave)).max();
        let largura_das_chaves =
            maior.map_or(0., |maior| maior as f64 * COLUNA + ENTRE_CHAVE_E_VALOR);

        let cabecalho = self.cabecalho(no);
        let mut largura = cabecalho.as_deref().map_or(0, colunas) as f64 * COLUNA;
        let mut y = if cabecalho.is_some() { ALTURA_DO_CABECALHO } else { 0. };
        if campos.is_empty() {
            y -= MARGEM_DE_BAIXO;
        }
        for campo in campos {
            let exibido = self.exibir(no, campo, largura_das_chaves);
            let maior = exibido.valor.iter().map(|linha| colunas(linha)).max().unwrap_or(0);
            let antes = if exibido.chave.is_some() { largura_das_chaves } else { 0. };
            let recuo = if exibido.amostra.is_some() { Self::recuo_da_amostra() } else { 0. };
            let Campo { filhos, recolhido, .. } = self.campo(campo);
            let com_botao = *recolhido || !filhos.is_empty();
            let botao = if com_botao { ENTRE_VALOR_E_BOTAO + BOTAO } else { 0. };
            largura = largura.max(antes + recuo + maior as f64 * COLUNA + botao);
            let linhas = exibido.valor.len();
            self.posicoes.push(Posicao { y, linhas });
            y += linhas as f64 * ALTURA_DA_LINHA;
        }
        self.chaves.push(largura_das_chaves);
        self.caixas.push(Retangulo {
            largura: (largura + 2. * MARGEM).min(LARGURA_MAXIMA),
            altura: y + MARGEM_DE_BAIXO,
            ..Retangulo::default()
        });
    }

    /// Colunas por profundidade, com o pai alinhado ao topo dos filhos.
    fn posicionar(&mut self) {
        let nos = self.projecao.nos();
        let niveis = nos.last().map_or(0, |no| no.profundidade) + 1;
        let mut larguras = vec![0_f64; niveis];
        for (no, caixa) in nos.iter().zip(&self.caixas) {
            larguras[no.profundidade] = larguras[no.profundidade].max(caixa.largura);
        }
        let mut colunas = Vec::with_capacity(niveis);
        for largura in larguras {
            colunas.push(self.largura);
            self.largura += largura + ENTRE_COLUNAS;
        }
        self.largura -= ENTRE_COLUNAS;

        // Altura de cada Nó com tudo o que parte dele. Os filhos vêm depois do pai.
        let mut alturas: Vec<f64> = self.caixas.iter().map(|caixa| caixa.altura).collect();
        for (indice, no) in nos.iter().enumerate().rev() {
            if !no.filhos.is_empty() {
                let espacos = (no.filhos.len() - 1) as f64 * ENTRE_SUBARVORES;
                let filhos = alturas[no.filhos.clone()].iter().sum::<f64>() + espacos;
                alturas[indice] = alturas[indice].max(filhos);
            }
        }
        for (indice, no) in nos.iter().enumerate() {
            self.caixas[indice].x = colunas[no.profundidade];
            let mut y = self.caixas[indice].y;
            for filho in no.filhos.clone() {
                self.caixas[filho].y = y;
                y += alturas[filho] + ENTRE_SUBARVORES;
            }
        }
        self.altura = alturas[0];
    }

    fn conectar(&mut self) {
        for no in 0..self.caixas.len() {
            let caixa = self.caixas[no];
            let ligados =
                self.no(no).campos.clone().filter(|&campo| !self.campo(campo).filhos.is_empty());
            // O Campo de cima fica com o tronco mais à direita, para as linhas não se cruzarem.
            let novas: Vec<Conexao> = ligados
                .zip(0..)
                .map(|(campo, ordem)| {
                    let filhos = self.campo(campo).filhos.clone();
                    let destino = self.caixas[filhos.start].x;
                    let recuo = DEPOIS_DO_TRONCO + f64::from(ordem) * ENTRE_TRONCOS;
                    Conexao {
                        x: caixa.direita(),
                        y: self.topo_do_campo(no, campo) + ALTURA_DA_LINHA / 2.,
                        tronco: (destino - recuo).max(caixa.direita() + ANTES_DO_TRONCO),
                        filhos,
                    }
                })
                .collect();
            self.conexoes.extend(novas);
        }
    }
}

fn em_colunas(largura: f64) -> usize {
    (largura / COLUNA) as usize
}
