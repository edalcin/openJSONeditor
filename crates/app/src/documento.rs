//! Documento aberto: o Texto e, em segundo plano, a análise e o Diagrama que o acompanham.

mod disco;
mod rascunho;

use crate::{janela::nome_de, perfil::e_das_preferencias, violacoes};
use disco::Disco;
pub use disco::{Conferido, FalhaAoSalvar, NoDisco};
use gpui_kit::{
    component::{
        ActiveTheme as _, Theme,
        highlighter::{Diagnostic, DiagnosticSeverity},
        input::{
            EditorState, InputEditsEvent, RangeDecoration, RangeDecorationCollection,
            RangeDecorationStyle, Rope, RopeExt as _,
        },
    },
    *,
};
use openjsoneditor_core::{
    analise::{Erro, Falha, Trecho},
    arquivo::{Codificacao, Versao},
    conteudo::{Conteudo, Mudanca, avancar, recuar},
    digitacao::{self, Linha},
    edicao::{Insercao, Recusa, Troca},
    esquema::Violacoes,
    historico::Historico,
    layout::{Contagem, Diagrama, Rotulos},
    perfil::Preferencias,
    projecao::{
        ChavesOcultas, Cores, Dobras, Limite, Linha as LinhaDoNo, Projecao, TAMANHO_FLUIDO,
        TipoDeNo,
    },
    selecao::Alvo,
};
use rascunho::Guarda;
use rust_i18n::t;
use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Tempo sem digitar até um Erro aparecer, para não piscar a cada tecla.
const ESPERA_DO_ERRO: Duration = Duration::from_millis(500);

/// Tempo sem digitar até analisar um Texto acima do tamanho fluido, que é copiado por inteiro.
const ESPERA_DO_TEXTO_GRANDE: Duration = Duration::from_millis(500);

/// Quantos Lotes o cursor do Texto pode abrir de uma vez. Mostrar mais deixaria o Diagrama lento.
const LOTES_PELO_CURSOR: usize = 50;

/// Acima disto, em bytes, o Texto fica sem cores, o Rascunho é gravado com menos frequência e a
/// recarga do disco só acontece a pedido.
pub const TAMANHO_GRANDE: usize = 50 * 1024 * 1024;

/// De onde o Documento veio, e para onde volta ao ser salvo.
pub struct Origem {
    /// Caminho escolhido pelo usuário e a identidade do arquivo. Ausente em um Documento novo.
    pub arquivo: Option<(PathBuf, PathBuf)>,
    /// Aparece no nome enquanto não há arquivo.
    pub numero: usize,
    pub codificacao: Codificacao,
    /// O arquivo, quando foi lido.
    pub base: Option<Versao>,
    /// Nome do Rascunho de onde o Texto veio.
    pub rascunho: Option<String>,
    /// O aplicativo criou o Texto, que ainda não está em nenhum arquivo.
    pub criado: bool,
}

pub struct Documento {
    texto: Entity<EditorState>,
    origem: Origem,
    /// Número de mudanças no Texto: a atual e a que está no arquivo.
    versao: u64,
    versao_salva: u64,
    /// Última gravação feita: caminho, versão do Texto e o arquivo que ela deixou. Travada durante
    /// uma, para que rodem uma por vez.
    ultima_gravacao: Arc<Mutex<Option<(PathBuf, u64, Versao)>>>,
    disco: Disco,
    guarda: Guarda,
    ultima_mudanca: Instant,
    /// Trocas no Texto desde a versão mostrada no Diagrama.
    mudancas: Vec<Mudanca>,
    /// Edição do Diagrama que o editor de Texto ainda vai informar como mudança.
    edicao: Option<Mudanca>,
    historico: Historico,
    /// Onde começa, no Texto, o valor que o Diagrama acabou de inserir. Ele será selecionado.
    inserido: Option<usize>,
    pendente: Pendente,
    /// Trabalho em segundo plano e o seu sinal de cancelamento. Há no máximo um.
    em_andamento: Option<(Trabalho, Arc<AtomicBool>)>,
    /// Última análise exibida. Ausente até a primeira terminar.
    analise: Option<Result<Arc<Conteudo>, Erro>>,
    /// Versão do Texto na última análise exibida.
    versao_analisada: u64,
    /// Última versão sem Erro.
    valido: Option<Arc<Conteudo>>,
    /// O que não cumpre o schema nela. Ausente se ela não é validada.
    violacoes: Option<Arc<Violacoes>>,
    /// Há sublinhados no Texto.
    sublinhado: bool,
    /// Da última versão sem Erro.
    diagrama: Option<Arc<Diagrama>>,
    /// O mesmo Diagrama sem o lugar aberto para um Campo novo, enquanto ele é digitado.
    sem_vaga: Option<Arc<Diagrama>>,
    /// Limite que a última versão sem Erro ultrapassa.
    limite: Option<Limite>,
    /// O Diagrama já foi gerado, e continua ligado mesmo que uma edição ultrapasse um limite.
    ligado: bool,
    /// O usuário pediu o Diagrama apesar do limite.
    forcado: bool,
    /// Lotes abertos, Campos recolhidos e chaves ocultas, na versão mostrada no Diagrama.
    dobras: Dobras,
    /// O perfil ainda não tem as chaves ocultas deste arquivo como estão.
    lembrar_ocultas: bool,
    cores: Cores,
    /// O que está selecionado, na versão mostrada no Diagrama.
    selecao: Vec<Alvo>,
    /// A Seleção, no Texto.
    destaque: RangeDecorationCollection,
    /// Aviso mostrado na barra de estado.
    aviso_atual: usize,
    espera_do_erro: Option<Task<()>>,
    _mudancas: Subscription,
    _tema: Subscription,
}

/// Por que uma edição do Diagrama não foi feita.
#[derive(Clone, Copy)]
pub enum FalhaAoEditar {
    /// O Texto mudou, ou está com Erro, e o Diagrama ainda não o acompanha.
    Desatualizado,
    Recusada(Recusa),
}

/// O Diagrama foi trocado.
pub struct DiagramaTrocado {
    pub anterior: Option<Arc<Diagrama>>,
    /// O que mudou no Texto desde o anterior.
    pub mudancas: Vec<Mudanca>,
    /// Quanto o Nó com o cursor do Texto saiu do lugar.
    pub deslocamento: (f64, f64),
}

impl EventEmitter<DiagramaTrocado> for Documento {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trabalho {
    /// Analisar o Texto e refazer o Diagrama.
    Texto,
    /// Refazer o Diagrama da mesma versão, com outros Lotes, Campos recolhidos ou chaves ocultas.
    Dobras,
}

#[derive(Default)]
struct Pendente {
    texto: bool,
    dobras: bool,
}

/// O que um trabalho precisa para refazer o Diagrama.
struct Pedido {
    violacoes: Option<(Arc<Conteudo>, Arc<Violacoes>)>,
    anterior: Option<Arc<Diagrama>>,
    mudancas: Vec<Mudanca>,
    dobras: Dobras,
    cores: Cores,
    cursor: usize,
    rotulos: Rotulos,
    ligado: bool,
    forcado: bool,
}

struct Resultado {
    conteudo: Arc<Conteudo>,
    /// As da versão anterior, até esta ser validada.
    violacoes: Option<Arc<Violacoes>>,
    limite: Option<Limite>,
    /// Ausente se o limite o desliga.
    diagrama: Option<Diagrama>,
    dobras: Dobras,
    cores: Cores,
    deslocamento: (f64, f64),
}

impl Pedido {
    fn executar(self, conteudo: Arc<Conteudo>, cancelar: &AtomicBool) -> Result<Resultado, Falha> {
        let Self {
            violacoes,
            anterior,
            mudancas,
            dobras,
            mut cores,
            cursor,
            rotulos,
            ligado,
            forcado,
        } = self;
        let violacoes = violacoes.map(|(antigo, violacoes)| {
            Arc::new(violacoes.acompanhar(&antigo, &conteudo, &mudancas))
        });
        let limite = Limite::de(&conteudo);
        let gerar = ligado
            || match limite {
                None => true,
                Some(Limite::Profundidade) => false,
                Some(Limite::Tamanho | Limite::Nos) => forcado,
            };
        if !gerar {
            let deslocamento = (0., 0.);
            return Ok(Resultado {
                conteudo,
                violacoes,
                limite,
                diagrama: None,
                dobras,
                cores,
                deslocamento,
            });
        }
        let dobras = match &anterior {
            Some(anterior) if !Arc::ptr_eq(anterior.projecao().conteudo(), &conteudo) => {
                dobras.acompanhar(anterior.projecao().conteudo(), &conteudo, &mudancas)
            }
            _ => dobras,
        };
        let projecao = Projecao::nova(conteudo.clone(), &dobras, &mut cores, cancelar);
        let diagrama = projecao
            .and_then(|projecao| Diagrama::novo(projecao, rotulos, cancelar))
            .ok_or(Falha::Cancelada)?;
        let deslocamento = anterior
            .map_or((0., 0.), |anterior| diagrama.deslocamento(&anterior, &mudancas, cursor));
        let diagrama = Some(diagrama);
        Ok(Resultado { conteudo, violacoes, limite, diagrama, dobras, cores, deslocamento })
    }
}

impl Documento {
    pub fn novo(
        texto: Entity<EditorState>,
        origem: Origem,
        ocultas: ChavesOcultas,
        cx: &mut Context<Self>,
    ) -> Self {
        let mudancas = cx.subscribe(&texto, |documento, _, evento: &InputEditsEvent, cx| {
            let edicao = documento.edicao.take();
            documento.mudancas.extend(evento.edits().iter().map(|(troca, texto)| {
                let mudanca =
                    Mudanca::nova(troca.start_byte, troca.old_end_byte, troca.new_end_byte);
                // A do Diagrama também diz para onde foi cada item, mesmo ao ser desfeita.
                let do_diagrama =
                    edicao.clone().filter(|edicao| edicao.mesmo_trecho(&mudanca)).or_else(|| {
                        let escrito = |trecho| texto.slice(trecho).to_string();
                        documento.historico.reconhecer(&mudanca, escrito)
                    });
                do_diagrama.unwrap_or(mudanca)
            }));
            documento.texto_mudou(cx);
        });
        let destaque =
            texto.update(cx, |texto, cx| texto.create_range_decorations_collection(Vec::new(), cx));
        // O que veio de um Rascunho ainda não está no arquivo.
        let versao = u64::from(origem.rascunho.is_some() || origem.criado);
        let mut dobras = Dobras::default();
        dobras.ocultar(ocultas);
        let mut documento = Self {
            texto,
            versao,
            versao_salva: 0,
            ultima_gravacao: Arc::default(),
            disco: Disco::novo(origem.base),
            guarda: Guarda::nova(origem.rascunho.clone(), versao),
            origem,
            ultima_mudanca: Instant::now(),
            mudancas: Vec::new(),
            edicao: None,
            historico: Historico::default(),
            inserido: None,
            pendente: Pendente { texto: true, dobras: false },
            em_andamento: None,
            analise: None,
            versao_analisada: versao,
            valido: None,
            violacoes: None,
            sublinhado: false,
            diagrama: None,
            sem_vaga: None,
            limite: None,
            ligado: false,
            forcado: false,
            dobras,
            lembrar_ocultas: false,
            cores: Cores::default(),
            selecao: Vec::new(),
            destaque,
            aviso_atual: 0,
            espera_do_erro: None,
            _mudancas: mudancas,
            _tema: cx.observe_global::<Theme>(|documento, cx| documento.destacar(cx)),
        };
        documento.trabalhar(cx);
        documento
    }

    pub fn texto(&self) -> &Entity<EditorState> {
        &self.texto
    }

    pub fn caminho(&self) -> Option<&Path> {
        self.origem.arquivo.as_ref().map(|(caminho, _)| &**caminho)
    }

    /// Identifica o arquivo entre as abas, conforme `arquivo::identidade`.
    pub fn identidade(&self) -> Option<&Path> {
        self.origem.arquivo.as_ref().map(|(_, identidade)| &**identidade)
    }

    /// Número no nome de um Documento sem arquivo.
    pub fn numero(&self) -> Option<usize> {
        self.origem.arquivo.is_none().then_some(self.origem.numero)
    }

    /// Nome do arquivo ou, em um Documento novo, "Sem título".
    pub fn nome(&self) -> String {
        match self.caminho() {
            Some(caminho) => nome_de(caminho),
            None => t!("documento.sem_titulo", numero = self.origem.numero).into(),
        }
    }

    /// Número de mudanças no Texto até agora.
    pub fn versao(&self) -> u64 {
        self.versao
    }

    /// O Texto tem algo que não está no arquivo, ou o arquivo não existe mais.
    pub fn alterado(&self) -> bool {
        self.versao != self.versao_salva
            || matches!(self.no_disco(), NoDisco::Ausente | NoDisco::Mudou { dispensado: true })
    }

    /// Só tem espaços, ou nada.
    pub fn vazio(&self, cx: &App) -> bool {
        self.texto.read(cx).text().chars().all(char::is_whitespace)
    }

    /// Limite que mantém o Diagrama desligado.
    pub fn diagrama_desligado(&self) -> Option<Limite> {
        self.limite.filter(|_| !self.ligado)
    }

    /// Limite ultrapassado durante a edição, com o Diagrama ligado.
    pub fn limite_ultrapassado(&self) -> Option<Limite> {
        self.limite.filter(|&limite| self.ligado && !self.forcado && limite != Limite::Profundidade)
    }

    /// Gera o Diagrama apesar do limite.
    pub fn gerar_mesmo_assim(&mut self, cx: &mut Context<Self>) {
        self.forcado = true;
        self.pendente.texto = true;
        self.cancelar();
        self.trabalhar(cx);
    }

    pub fn analise(&self) -> Option<&Result<Arc<Conteudo>, Erro>> {
        self.analise.as_ref()
    }

    /// Última versão sem Erro.
    pub fn valido(&self) -> Option<&Arc<Conteudo>> {
        self.valido.as_ref()
    }

    /// O que não cumpre o schema na última versão sem Erro, que é a das Visões. Ausente se ela não é
    /// validada.
    pub fn violacoes(&self) -> Option<&Arc<Violacoes>> {
        self.violacoes.as_ref()
    }

    /// Troca as Violações da versão dada, se ela ainda é a última.
    pub fn mostrar_violacoes(
        &mut self,
        conteudo: &Arc<Conteudo>,
        violacoes: Option<Arc<Violacoes>>,
        cx: &mut Context<Self>,
    ) {
        if self.valido.as_ref().is_some_and(|valido| Arc::ptr_eq(valido, conteudo)) {
            self.violacoes = violacoes;
            self.sublinhar(cx);
            cx.notify();
        }
    }

    /// Há quanto tempo o Texto não muda.
    pub fn parado_ha(&self) -> Duration {
        self.ultima_mudanca.elapsed()
    }

    /// Onde uma parte da última versão sem Erro está no Texto. Ausente se foi reescrita.
    pub fn no_texto(&self, trecho: Range<usize>) -> Option<Range<usize>> {
        let inicio = avancar(trecho.start, &self.mudancas)?;
        let ultimo = avancar(trecho.end - 1, &self.mudancas)?;
        Some(inicio..ultimo + 1)
    }

    /// Sublinha as Violações no Texto, com a explicação ao passar o mouse. Com Erro, nada.
    fn sublinhar(&mut self, cx: &mut Context<Self>) {
        let (Some(conteudo), Some(violacoes), None) = (&self.valido, &self.violacoes, self.erro())
        else {
            return self.tirar_sublinhados(cx);
        };
        let mut trechos: Vec<(Range<usize>, String)> = Vec::new();
        for violacao in violacoes.lista() {
            let Some(trecho) = self.no_texto(violacao.trecho(conteudo)) else { continue };
            let explicacao = violacoes::em_markdown(&violacao.regra);
            match trechos.iter_mut().rev().take(2).find(|(outro, _)| *outro == trecho) {
                Some((_, explicacoes)) => {
                    *explicacoes += "\n\n";
                    *explicacoes += &explicacao;
                }
                None => trechos.push((trecho, explicacao)),
            }
        }
        if trechos.is_empty() {
            return self.tirar_sublinhados(cx);
        }
        // O editor os procura pela posição.
        trechos.sort_by_key(|(trecho, _)| trecho.start);
        self.sublinhado = true;
        self.texto.update(cx, |texto, cx| {
            let atual = texto.text().clone();
            let Some(sublinhados) = texto.diagnostics_mut() else { return };
            sublinhados.reset(&atual);
            sublinhados.extend(trechos.into_iter().map(|(trecho, explicacao)| {
                let posicao = |onde: usize| atual.offset_to_position(onde.min(atual.len()));
                Diagnostic::new(posicao(trecho.start)..posicao(trecho.end), explicacao)
                    .with_severity(DiagnosticSeverity::Error)
            }));
            cx.notify();
        });
    }

    fn tirar_sublinhados(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.sublinhado) {
            self.texto.update(cx, |texto, cx| {
                if let Some(sublinhados) = texto.diagnostics_mut() {
                    sublinhados.clear();
                }
                cx.notify();
            });
        }
    }

    pub fn diagrama(&self) -> Option<&Arc<Diagrama>> {
        self.diagrama.as_ref()
    }

    /// O Diagrama para exportar, sem o lugar de um Campo que ainda é digitado.
    pub fn para_exportar(&self) -> Option<&Arc<Diagrama>> {
        self.sem_vaga.as_ref().or(self.diagrama.as_ref())
    }

    /// Erro do Texto atual, que deixa o Diagrama desatualizado.
    pub fn erro(&self) -> Option<Erro> {
        self.analise.as_ref()?.as_ref().err().copied()
    }

    pub fn aviso_atual(&self) -> usize {
        self.aviso_atual
    }

    /// Linha do Texto onde o trecho começa, a partir de 1.
    pub fn linha(&self, trecho: Trecho, cx: &App) -> usize {
        self.linha_em(trecho.intervalo().start, cx)
    }

    /// Linha de uma posição do Texto, a partir de 1.
    pub fn linha_em(&self, posicao: usize, cx: &App) -> usize {
        let texto = self.texto.read(cx).text();
        // A posição pode ser de uma revisão anterior, mais longa.
        texto.offset_to_point(posicao.min(texto.len())).row + 1
    }

    /// Seleciona o trecho no Texto e leva o foco até ele.
    pub fn ir_ate(&self, trecho: Trecho, window: &mut Window, cx: &mut App) {
        self.texto.update(cx, |texto, cx| {
            let ate = |posicao: usize| posicao.min(texto.text().len());
            let trecho = trecho.intervalo();
            texto.set_selected_range(ate(trecho.start)..ate(trecho.end), cx);
            texto.focus(window, cx);
        });
    }

    /// Vai até o Aviso mostrado ou, se ele já está selecionado, até o próximo.
    pub fn ir_ao_aviso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(conteudo)) = &self.analise else { return };
        let avisos = conteudo.estrutura().avisos();
        let Some(mut aviso) = avisos.get(self.aviso_atual) else { return };
        if self.texto.read(cx).selected_range() == aviso.trecho.intervalo() {
            self.aviso_atual = (self.aviso_atual + 1) % avisos.len();
            aviso = &avisos[self.aviso_atual];
        }
        self.ir_ate(aviso.trecho, window, cx);
        cx.notify();
    }

    /// Troca um trecho do Texto, em um só passo do desfazer.
    ///
    /// `calcular` recebe a versão mostrada no Diagrama, que precisa ser a do Texto.
    pub fn editar(
        &mut self,
        calcular: impl FnOnce(&Conteudo) -> Result<Troca, Recusa>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), FalhaAoEditar> {
        let atual = match (&self.analise, &self.diagrama) {
            (Some(Ok(_)), Some(diagrama)) if self.mudancas.is_empty() => {
                diagrama.projecao().conteudo().clone()
            }
            _ => return Err(FalhaAoEditar::Desatualizado),
        };
        let troca = calcular(&atual).map_err(FalhaAoEditar::Recusada)?;
        self.historico.registrar(&troca, atual.texto());
        self.edicao = Some(troca.mudanca());
        self.texto.update(cx, |texto, cx| {
            texto.set_selected_range(troca.trecho, cx);
            texto.replace(troca.novo, window, cx);
        });
        Ok(())
    }

    /// Conserta o Erro mostrado, em um só passo do desfazer. O cursor vai para o conserto.
    ///
    /// Não faz nada se o Erro não tem conserto ou se o Texto mudou desde que ele apareceu.
    pub fn corrigir(&self, window: &mut Window, cx: &mut App) {
        let Some(correcao) = self.erro().and_then(|erro| erro.correcao) else { return };
        if self.versao_analisada != self.versao {
            return;
        }
        self.texto.update(cx, |texto, cx| {
            texto.set_selected_range(correcao.trecho.intervalo(), cx);
            texto.replace(correcao.novo, window, cx);
        });
    }

    /// Faz o `Enter` onde falta uma vírgula, que entra antes da quebra, ou onde a linha vizinha
    /// termina em CRLF, porque o editor só insere LF. Informa se o fez.
    ///
    /// Com vários cursores, uma só troca vai do primeiro ao último, para ser um passo do desfazer.
    pub fn quebrar_linha(&self, window: &mut Window, cx: &mut App) -> bool {
        self.texto.update(cx, |texto, cx| {
            if !texto.is_editable() || texto.is_composing() {
                return false;
            }
            let mut selecoes = texto.selections();
            let ativa = selecoes[0].0.clone();
            selecoes.sort_by_key(|(trecho, _)| trecho.start);
            let atual = texto.text().clone();
            let um_cursor = selecoes.len() == 1 && ativa.is_empty();
            // Em um Texto grande, procurar o Erro atrasaria a tecla.
            let falta_virgula = um_cursor
                && atual.len() <= TAMANHO_FLUIDO
                && digitacao::falta_virgula(&atual.to_string(), ativa.start);
            let com_crlf =
                |(trecho, _): &(Range<usize>, bool)| fim_de_linha(&atual, trecho.start) == "\r\n";
            if !falta_virgula && !selecoes.iter().any(com_crlf) {
                return false;
            }

            let (mut inicio, mut fim) = (0, 0);
            let mut novo = String::from(if falta_virgula { "," } else { "" });
            let mut cursores = Vec::new();
            for (selecao, invertida) in selecoes {
                // Um cursor a mais pode ficar entre o CR e o LF, que não são separados.
                let antes_do_cr = |posicao: usize| {
                    let no_meio = atual.char_at(posicao) == Some('\n')
                        && atual.slice(..posicao).chars_at(posicao).prev() == Some('\r');
                    posicao - usize::from(no_meio)
                };
                let trecho = antes_do_cr(selecao.start)..antes_do_cr(selecao.end);
                if cursores.is_empty() {
                    inicio = trecho.start;
                    fim = inicio;
                } else if trecho == (fim..fim) {
                    // O mesmo lugar do cursor anterior.
                    continue;
                }
                novo.extend(atual.slice(fim..trecho.start).chunks());
                let cursor = if invertida { trecho.start } else { trecho.end };
                let linha = atual.offset_to_point(cursor).row;
                let comeco = atual.line_start_offset(linha);
                let escrita = atual.slice_line(linha).to_string();
                let (antes, depois) = escrita.split_at(cursor - comeco);
                let seguinte = atual.slice_line(linha + 1).to_string();
                let linha = Linha { antes, depois, seguinte: &seguinte };
                // Como o do editor, não procura o começo de um texto ou comentário em um Texto
                // grande, o que atrasaria a tecla.
                let no_codigo = || {
                    cursor > TAMANHO_FLUIDO || digitacao::no_codigo(atual.slice(..cursor).chunks())
                };
                let fim_de_linha = fim_de_linha(&atual, trecho.start);
                let quebra = digitacao::quebrar(linha, fim_de_linha, um_cursor, no_codigo);
                let cursor = inicio + novo.len() + quebra.cursor;
                let lugar = if selecao == ativa { 0 } else { cursores.len() };
                cursores.insert(lugar, (cursor..cursor, false));
                novo.push_str(&quebra.novo);
                fim = trecho.end;
            }
            let trecho = atual.offset_to_offset_utf16(inicio)..atual.offset_to_offset_utf16(fim);
            texto.replace_text_in_range(Some(trecho), &novo, window, cx);
            texto.set_selections(cursores, cx);
            true
        })
    }

    /// Insere um item e, quando o Diagrama o mostrar, o seleciona.
    pub fn inserir(
        &mut self,
        calcular: impl FnOnce(&Conteudo) -> Result<Insercao, Recusa>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), FalhaAoEditar> {
        let mut inserido = None;
        let calcular = |conteudo: &_| {
            let insercao = calcular(conteudo)?;
            inserido = Some(insercao.valor);
            Ok(insercao.troca)
        };
        self.editar(calcular, window, cx)?;
        self.inserido = inserido;
        Ok(())
    }

    /// Abre no Diagrama o lugar de uma linha nova, antes do Campo `antes_de` ou no fim do Nó.
    pub fn abrir_vaga(&mut self, no: usize, antes_de: usize, cx: &mut Context<Self>) {
        self.fechar_vaga(cx);
        if let Some(diagrama) = &self.diagrama {
            let com_vaga = Arc::new(diagrama.com_vaga(no, antes_de));
            self.sem_vaga = self.diagrama.replace(com_vaga);
            cx.notify();
        }
    }

    pub fn fechar_vaga(&mut self, cx: &mut Context<Self>) {
        if let Some(diagrama) = self.sem_vaga.take() {
            self.diagrama = Some(diagrama);
            cx.notify();
        }
    }

    /// Mostra mais um Lote do objeto ou array de `diagrama`.
    pub fn abrir_lote(&mut self, diagrama: &Arc<Diagrama>, item: usize, cx: &mut Context<Self>) {
        // O Diagrama pode ter sido trocado depois de desenhado.
        if !self.diagrama.as_ref().is_some_and(|atual| Arc::ptr_eq(atual, diagrama)) {
            return;
        }
        // A linha selecionada dá lugar ao primeiro item do Lote.
        if self.selecao == [Alvo::Mais(item)] {
            let primeiro = primeiro_do_lote(diagrama.projecao(), item);
            self.selecionar(primeiro.into_iter().collect(), cx);
        }
        self.dobras.abrir(item);
        self.redobrar(cx);
    }

    /// Recolhe ou expande o Campo do item.
    pub fn recolher(&mut self, diagrama: &Arc<Diagrama>, item: usize, cx: &mut Context<Self>) {
        if !self.diagrama.as_ref().is_some_and(|atual| Arc::ptr_eq(atual, diagrama)) {
            return;
        }
        self.dobras.alternar(item);
        // O que ficou escondido não continua selecionado: vale o Campo que o esconde.
        let conteudo = diagrama.projecao().conteudo();
        let escondido = conteudo.item(item).valor.intervalo();
        let mut selecao: Vec<Alvo> = Vec::new();
        for &alvo in &self.selecao {
            let dentro = escondido.contains(&conteudo.item(alvo.item()).valor.intervalo().start);
            let alvo = if dentro { Alvo::Campo(item) } else { alvo };
            if !selecao.contains(&alvo) {
                selecao.push(alvo);
            }
        }
        self.selecao = selecao;
        self.destacar(cx);
        self.redobrar(cx);
    }

    /// Chaves que o Diagrama não mostra.
    pub fn ocultas(&self) -> &ChavesOcultas {
        self.dobras.ocultas()
    }

    /// Troca as chaves que o Diagrama não mostra.
    pub fn ocultar(&mut self, chaves: ChavesOcultas, cx: &mut Context<Self>) {
        if chaves == *self.ocultas() {
            return;
        }
        self.dobras.ocultar(chaves);
        self.lembrar_ocultas = true;
        self.redobrar(cx);
        cx.notify();
    }

    /// O arquivo e as suas chaves ocultas, se elas ainda não foram para o perfil.
    pub fn ocultas_a_lembrar(&mut self) -> Option<(PathBuf, ChavesOcultas)> {
        let caminho = self.caminho()?.to_owned();
        std::mem::take(&mut self.lembrar_ocultas).then(|| (caminho, self.ocultas().clone()))
    }

    /// Abre os Lotes que faltam para a posição do Texto aparecer. Informa se abriu algum.
    pub fn abrir_ate(&mut self, posicao: usize, cx: &mut Context<Self>) -> bool {
        let Some(diagrama) = &self.diagrama else { return false };
        let conteudo = diagrama.projecao().conteudo();
        let abriu = self.dobras.abrir_ate(conteudo, posicao, LOTES_PELO_CURSOR);
        if abriu {
            self.redobrar(cx);
        }
        abriu
    }

    /// Seleciona o alvo e abre o que o esconde, se ele não aparece. Informa se abriu algo.
    pub fn abrir_caminho(&mut self, alvo: Alvo, cx: &mut Context<Self>) -> bool {
        let Some(diagrama) = &self.diagrama else { return false };
        let conteudo = diagrama.projecao().conteudo();
        let abriu = self.dobras.abrir_caminho(conteudo, alvo.item());
        self.selecionar(vec![alvo], cx);
        if abriu {
            self.redobrar(cx);
        }
        abriu
    }

    fn redobrar(&mut self, cx: &mut Context<Self>) {
        self.pendente.dobras = true;
        // Um trabalho em andamento usa as dobras de antes.
        self.cancelar();
        self.trabalhar(cx);
    }

    pub fn selecao(&self) -> &[Alvo] {
        &self.selecao
    }

    /// Diz o que fica selecionado depois de uma edição que ainda não chegou ao Diagrama.
    pub fn selecionar_depois(&mut self, alvo: Option<Alvo>) {
        self.selecao = alvo.into_iter().collect();
    }

    /// Troca a Seleção e a destaca no Texto. Se ela é uma só, o Texto rola até ela.
    pub fn selecionar(&mut self, selecao: Vec<Alvo>, cx: &mut Context<Self>) {
        self.selecao = selecao;
        if let [alvo] = *self.selecao
            && let Some(trecho) = self.trecho_do_alvo(alvo)
        {
            self.texto.update(cx, |texto, cx| texto.set_selected_range(trecho, cx));
        }
        self.destacar(cx);
        cx.notify();
    }

    /// Onde o alvo está no Texto, que pode estar à frente do Diagrama.
    fn trecho_do_alvo(&self, alvo: Alvo) -> Option<Range<usize>> {
        let item = self.diagrama.as_ref()?.projecao().conteudo().item(alvo.item());
        let trecho = match alvo {
            Alvo::Campo(_) => item.trecho(),
            Alvo::No(_) | Alvo::Mais(_) | Alvo::Ocultos(_) => item.valor.intervalo(),
        };
        self.no_texto(trecho)
    }

    /// Marca a Seleção no Texto. O editor só pinta a seleção dele quando tem o foco.
    fn destacar(&self, cx: &mut Context<Self>) {
        let trechos = self.selecao.iter().filter_map(|&alvo| self.trecho_do_alvo(alvo));
        let cor = cx.theme().selection;
        let marcar = |trecho| {
            RangeDecoration::new(trecho).with_style(RangeDecorationStyle::Fill).with_color(cor)
        };
        self.destaque.set(trechos.map(marcar).collect(), cx);
    }

    /// Posição do cursor na versão mostrada no Diagrama. Ausente se o trecho foi reescrito.
    ///
    /// No espaço antes de um item, como o do começo da linha, vale o começo do item.
    pub fn cursor(&self, cx: &App) -> Option<usize> {
        let texto = self.texto.read(cx);
        let cursor = texto.cursor();
        let (antes, depois) = (texto.text().slice(..cursor), texto.text().slice(cursor..));
        let espaco = |letra: &char| matches!(letra, ' ' | '\t');
        let avanco = match antes.chars_at(antes.len()).prev() {
            Some(letra) if !espaco(&letra) && letra != '\n' => 0,
            _ => depois.chars().take_while(espaco).count(),
        };
        recuar(cursor + avanco, &self.mudancas)
    }

    /// Trocas no Texto que o Diagrama ainda não acompanha.
    pub fn mudancas(&self) -> &[Mudanca] {
        &self.mudancas
    }

    fn texto_mudou(&mut self, cx: &mut Context<Self>) {
        let ja_alterado = self.alterado();
        self.versao += 1;
        if self.disco.recarregou() {
            self.versao_salva = self.versao;
            cx.notify();
        }
        if !ja_alterado {
            cx.notify();
        }
        self.ultima_mudanca = Instant::now();
        if self.sublinhado {
            // O editor tira os sublinhados a cada mudança.
            self.sublinhar(cx);
        }
        self.espera_do_erro = None;
        self.pendente.texto = true;
        if matches!(self.em_andamento, Some((Trabalho::Texto, _))) {
            self.cancelar();
        }
        self.trabalhar(cx);
    }

    fn cancelar(&self) {
        if let Some((_, cancelar)) = &self.em_andamento {
            cancelar.store(true, Ordering::Relaxed);
        }
    }

    /// Começa o próximo trabalho pendente, se não há outro em andamento.
    fn trabalhar(&mut self, cx: &mut Context<Self>) {
        if self.em_andamento.is_some() {
            return;
        }
        let trabalho = if std::mem::take(&mut self.pendente.dobras) {
            Trabalho::Dobras
        } else if std::mem::take(&mut self.pendente.texto) {
            Trabalho::Texto
        } else {
            return;
        };

        let cancelar = Arc::new(AtomicBool::new(false));
        self.em_andamento = Some((trabalho, cancelar.clone()));
        let texto = self.texto.read(cx);
        let mut pedido = Pedido {
            violacoes: None,
            anterior: self.diagrama.clone(),
            mudancas: Vec::new(),
            dobras: self.dobras.clone(),
            cores: self.cores.clone(),
            cursor: texto.cursor(),
            rotulos: rotulos(self.nome()),
            ligado: self.ligado,
            forcado: self.forcado,
        };
        let resultado = match (trabalho, &self.diagrama) {
            (Trabalho::Dobras, Some(diagrama)) => {
                // Abrir um Lote ou Recolher só muda o que está abaixo e à direita: nada a compensar.
                // Ao ocultar chaves, quem compensa é a vista.
                pedido.anterior = None;
                let conteudo = diagrama.projecao().conteudo().clone();
                let cancelar = cancelar.clone();
                cx.background_spawn(async move { pedido.executar(conteudo, &cancelar) })
            }
            _ => {
                pedido.mudancas = self.mudancas.clone();
                pedido.violacoes = self.valido.clone().zip(self.violacoes.clone());
                let texto = texto.text().clone();
                let cancelar = cancelar.clone();
                let preferencias = self.identidade().is_some_and(e_das_preferencias);
                let espera = (self.versao > 0 && texto.len() > TAMANHO_FLUIDO)
                    .then(|| cx.background_executor().timer(ESPERA_DO_TEXTO_GRANDE));
                cx.background_spawn(async move {
                    if let Some(espera) = espera {
                        espera.await;
                    }
                    if cancelar.load(Ordering::Relaxed) {
                        return Err(Falha::Cancelada);
                    }
                    let analisar =
                        if preferencias { Preferencias::analisar } else { Conteudo::analisar };
                    let conteudo = analisar(String::from(&texto), &cancelar)?;
                    pedido.executar(Arc::new(conteudo), &cancelar)
                })
            }
        };
        cx.spawn(async move |documento, cx| {
            let resultado = resultado.await;
            // Falha só se a aba já foi fechada.
            let _ = documento.update(cx, |documento, cx| {
                documento.em_andamento = None;
                match resultado {
                    // O pedido mudou enquanto ele era atendido.
                    _ if cancelar.load(Ordering::Relaxed) => match trabalho {
                        Trabalho::Texto => documento.pendente.texto = true,
                        Trabalho::Dobras => documento.pendente.dobras = true,
                    },
                    Ok(resultado) => documento.mostrar_resultado(trabalho, resultado, cx),
                    Err(Falha::Erro(erro)) => documento.mostrar_erro_apos_a_espera(erro, cx),
                    Err(Falha::Cancelada) => {}
                }
                documento.trabalhar(cx);
            });
        })
        .detach();
    }

    fn mostrar_resultado(
        &mut self,
        trabalho: Trabalho,
        resultado: Resultado,
        cx: &mut Context<Self>,
    ) {
        let Resultado { conteudo, violacoes, limite, diagrama, dobras, cores, deslocamento } =
            resultado;
        self.limite = limite;
        self.ligado = diagrama.is_some();
        self.sem_vaga = None;
        let anterior = std::mem::replace(&mut self.diagrama, diagrama.map(Arc::new));
        self.dobras = dobras;
        self.cores = cores;
        let mut mudancas = Vec::new();
        if trabalho == Trabalho::Texto {
            mudancas = std::mem::take(&mut self.mudancas);
            let antigo = anterior.as_ref().map(|anterior| anterior.projecao().conteudo());
            let acompanhar = |alvo: &Alvo| alvo.acompanhar(antigo?, &conteudo, &mudancas);
            self.selecao = self.selecao.iter().filter_map(acompanhar).collect();
            // A inserção é a primeira das mudanças: ela só é feita com o Diagrama em dia.
            let inserido = self.inserido.take().and_then(|inicio| {
                let inicio = avancar(inicio, mudancas.get(1..)?)?;
                Some((inicio, conteudo.estrutura().item_em(inicio)?))
            });
            if let Some((inicio, item)) = inserido {
                self.selecao = vec![Alvo::Campo(item)];
                self.pendente.dobras |= self.dobras.abrir_ate(&conteudo, inicio, LOTES_PELO_CURSOR);
            }
            self.valido = Some(conteudo.clone());
            self.violacoes = violacoes;
            self.mostrar_analise(Ok(conteudo));
        }
        if let Some(diagrama) = &self.diagrama {
            let no_lugar = |alvo: &mut Alvo| *alvo = alvo.no_lugar(diagrama.projecao());
            self.selecao.iter_mut().for_each(no_lugar);
        }
        // Antes do destaque, que notifica o editor de Texto: quem observa os dois guarda itens do
        // Diagrama anterior até este aviso.
        cx.emit(DiagramaTrocado { anterior, mudancas, deslocamento });
        if trabalho == Trabalho::Texto {
            self.destacar(cx);
            self.sublinhar(cx);
        }
        cx.notify();
    }

    fn mostrar_erro_apos_a_espera(&mut self, erro: Erro, cx: &mut Context<Self>) {
        let espera = ESPERA_DO_ERRO.saturating_sub(self.ultima_mudanca.elapsed());
        self.espera_do_erro = Some(cx.spawn(async move |documento, cx| {
            cx.background_executor().timer(espera).await;
            let _ = documento.update(cx, |documento, cx| {
                documento.fechar_vaga(cx);
                documento.mostrar_analise(Err(erro));
                documento.tirar_sublinhados(cx);
                if documento.diagrama.is_none() && documento.limite.is_none() {
                    documento.diagrama = documento.diagrama_vazio();
                }
                cx.notify();
            });
        }));
    }

    /// O que aparece no lugar do Diagrama de um Documento que só teve versões com Erro.
    fn diagrama_vazio(&self) -> Option<Arc<Diagrama>> {
        let projecao = Projecao::sem_conteudo();
        let vazio = Diagrama::novo(projecao, rotulos(self.nome()), &AtomicBool::new(false));
        vazio.map(Arc::new)
    }

    /// Refaz os textos do Diagrama no idioma atual.
    pub fn traduzir(&mut self, cx: &mut Context<Self>) {
        self.sublinhar(cx);
        let Some(diagrama) = &self.diagrama else { return };
        let sem_itens = diagrama.projecao().conteudo().estrutura().raiz().is_none();
        if sem_itens && self.erro().is_some() {
            self.diagrama = self.diagrama_vazio();
            cx.notify();
        } else {
            self.redobrar(cx);
        }
    }

    fn mostrar_analise(&mut self, analise: Result<Arc<Conteudo>, Erro>) {
        let avisos = analise.as_ref().map_or(0, |conteudo| conteudo.estrutura().avisos().len());
        if self.aviso_atual >= avisos {
            self.aviso_atual = 0;
        }
        self.analise = Some(analise);
        self.versao_analisada = self.versao;
    }
}

impl Drop for Documento {
    fn drop(&mut self) {
        self.cancelar();
    }
}

/// Como termina a linha de cima ou, na primeira, a própria. Sem nenhuma, LF.
fn fim_de_linha(texto: &Rope, posicao: usize) -> &'static str {
    let linha = texto.offset_to_point(posicao).row.saturating_sub(1);
    // A linha vem com o CR, mas sem o LF.
    let escrita = texto.slice_line(linha);
    let com_lf = texto.line_start_offset(linha) + escrita.len() < texto.len();
    if com_lf && escrita.chars_at(escrita.len()).prev() == Some('\r') { "\r\n" } else { "\n" }
}

/// Primeiro alvo que o próximo Lote do objeto ou array vai mostrar.
fn primeiro_do_lote(projecao: &Projecao, item: usize) -> Option<Alvo> {
    let (no, _) = Alvo::Mais(item).posicao(projecao)?;
    let nos_a_mais = projecao.nos()[no].tipo == TipoDeNo::Mais;
    let mostrados = if nos_a_mais {
        // O próprio Nó vem no lugar dele.
        projecao.campos()[projecao.campo_pai(no)?].filhos.len() - 1
    } else {
        let campos = &projecao.campos()[projecao.nos()[no].campos.clone()];
        campos.iter().filter(|campo| matches!(campo.linha, LinhaDoNo::Valor { .. })).count()
    };
    let novo = projecao.filho_visivel(item, mostrados)?;
    Some(if nos_a_mais { Alvo::No(novo) } else { Alvo::Campo(novo) })
}

/// Textos do Diagrama no idioma da interface.
fn rotulos(documento: String) -> Rotulos {
    macro_rules! contagem {
        ($chave:literal) => {
            Contagem {
                um: t!(concat!($chave, ".um")).into(),
                varios: t!(concat!($chave, ".varios")).into(),
            }
        };
    }
    Rotulos {
        documento,
        documento_vazio: t!("estado.vazio").into(),
        chaves: contagem!("diagrama.chaves"),
        itens: contagem!("diagrama.itens"),
        mais_campos: contagem!("diagrama.mais_campos"),
        mais_itens: contagem!("diagrama.mais_itens"),
        campos_ocultos: contagem!("diagrama.campos_ocultos"),
    }
}
