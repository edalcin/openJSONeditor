//! Pastas do perfil do Windows e os dados do aplicativo que ficam nelas.

use openjsoneditor_core::{
    arquivo::{self, Motivo, mesmo_caminho},
    dialogo,
    perfil::{
        ArranjosPorArquivo, EscolhasDaExportacao, EsquemasPorArquivo, Leitura, Ocorrencia,
        OcultosPorArquivo, Preferencias, Rascunhos, Recentes, Registro, Sessao,
    },
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError},
};

/// Recentes, escolhas da exportação, chaves ocultas, arranjo das Visões, schemas associados, sessão,
/// Rascunhos e log.
pub fn pasta_local() -> PathBuf {
    pasta_em("LOCALAPPDATA")
}

/// Onde fica a cópia do conteúdo durante uma gravação direta.
pub fn pasta_de_recuperacao() -> PathBuf {
    pasta_local().join("recuperacao")
}

pub fn rascunhos() -> Rascunhos {
    Rascunhos::em(&pasta_local())
}

static REGISTRO: LazyLock<Registro> = LazyLock::new(|| Registro::novo(&pasta_local()));

/// Onde o log fica, se já há um.
pub fn registro() -> PathBuf {
    REGISTRO.caminho().to_owned()
}

/// Põe a falha no log. Se nem isso é possível, não há mais o que fazer.
pub fn registrar(ocorrencia: Ocorrencia) {
    let _ = REGISTRO.escrever(ocorrencia);
}

pub fn registrar_falha(operacao: &'static str, motivo: Motivo) {
    registrar(Ocorrencia::Falha { operacao, motivo });
}

pub fn gravar_sessao(sessao: &Sessao) {
    if let Err(falha) = sessao.gravar(&pasta_local(), &pasta_de_recuperacao()) {
        registrar_falha("gravar a sessão", falha.motivo);
    }
}

fn pasta_em(variavel: &str) -> PathBuf {
    let raiz = std::env::var_os(variavel).map_or_else(std::env::temp_dir, PathBuf::from);
    raiz.join("openJSONeditor")
}

/// Preferências que ainda não estão em disco. Uma mudança mais nova toma o lugar da outra.
static A_GRAVAR: Mutex<Option<Preferencias>> = Mutex::new(None);

pub fn arquivo_de_preferencias() -> PathBuf {
    Preferencias::caminho(&pasta_em("APPDATA"))
}

/// Informa se a identidade é a do arquivo de preferências.
pub fn e_das_preferencias(identidade: &Path) -> bool {
    static DAS_PREFERENCIAS: LazyLock<PathBuf> =
        LazyLock::new(|| arquivo::identidade(&arquivo_de_preferencias()));
    mesmo_caminho(identidade, &DAS_PREFERENCIAS)
}

/// Lê o arquivo de preferências e o cria, se ainda não há um.
pub fn abrir_preferencias() -> (Preferencias, Leitura) {
    let (preferencias, leitura) = ler_preferencias(&Preferencias::default());
    if leitura == Leitura::Ausente {
        // Sem o arquivo valem os mesmos padrões: uma falha aqui não muda nada.
        pedir_preferencias(preferencias.clone());
        let _ = gravar_preferencias();
    }
    (preferencias, leitura)
}

pub fn ler_preferencias(em_uso: &Preferencias) -> (Preferencias, Leitura) {
    Preferencias::ler(&pasta_em("APPDATA"), em_uso)
}

/// Deixa as preferências para a próxima [`gravar_preferencias`].
pub fn pedir_preferencias(preferencias: Preferencias) {
    *A_GRAVAR.lock().unwrap_or_else(PoisonError::into_inner) = Some(preferencias);
}

/// Grava as preferências pedidas, se há alguma. Acessa o disco.
pub fn gravar_preferencias() -> Result<(), Motivo> {
    // Uma por vez, para que a mais nova seja sempre a última.
    static GRAVANDO: Mutex<()> = Mutex::new(());
    let _gravando = GRAVANDO.lock().unwrap_or_else(PoisonError::into_inner);
    let pedidas = A_GRAVAR.lock().unwrap_or_else(PoisonError::into_inner).take();
    let Some(pedidas) = pedidas else { return Ok(()) };
    pedidas.gravar(&pasta_em("APPDATA"), &pasta_de_recuperacao()).map_err(|falha| {
        registrar_falha("gravar as preferências", falha.motivo);
        falha.motivo
    })
}

/// Uma cópia aponta para os mesmos dados, para que sejam gravados em segundo plano.
#[derive(Clone)]
pub struct Perfil {
    recentes: Arc<Mutex<Recentes>>,
    exportacao: Arc<Mutex<EscolhasDaExportacao>>,
    ocultos: Arc<Mutex<OcultosPorArquivo>>,
    arranjos: Arc<Mutex<ArranjosPorArquivo>>,
    esquemas: Arc<Mutex<EsquemasPorArquivo>>,
}

impl Perfil {
    pub fn abrir() -> Self {
        let local = pasta_local();
        Self {
            recentes: Arc::new(Mutex::new(Recentes::ler(&local))),
            exportacao: Arc::new(Mutex::new(EscolhasDaExportacao::ler(&local))),
            ocultos: Arc::new(Mutex::new(OcultosPorArquivo::ler(&local))),
            arranjos: Arc::new(Mutex::new(ArranjosPorArquivo::ler(&local))),
            esquemas: Arc::new(Mutex::new(EsquemasPorArquivo::ler(&local))),
        }
    }

    pub fn recentes(&self) -> MutexGuard<'_, Recentes> {
        self.recentes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Grava os recentes como estão agora. Acessa o disco.
    pub fn gravar_recentes(&self) {
        // Travados durante a gravação, para que a mais nova seja sempre a última.
        // Perder a lista não atrapalha o uso: a falha não interrompe o usuário.
        let gravacao = self.recentes().gravar(&pasta_local(), &pasta_de_recuperacao());
        if let Err(falha) = gravacao {
            registrar_falha("gravar os recentes", falha.motivo);
        }
    }

    pub fn exportacao(&self) -> MutexGuard<'_, EscolhasDaExportacao> {
        self.exportacao.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Como [`Self::gravar_recentes`].
    pub fn gravar_exportacao(&self) {
        let gravacao = self.exportacao().gravar(&pasta_local(), &pasta_de_recuperacao());
        if let Err(falha) = gravacao {
            registrar_falha("gravar as escolhas da exportação", falha.motivo);
        }
    }

    pub fn ocultos(&self) -> MutexGuard<'_, OcultosPorArquivo> {
        self.ocultos.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Como [`Self::gravar_recentes`].
    pub fn gravar_ocultos(&self) {
        let gravacao = self.ocultos().gravar(&pasta_local(), &pasta_de_recuperacao());
        if let Err(falha) = gravacao {
            registrar_falha("gravar as chaves ocultas", falha.motivo);
        }
    }

    pub fn arranjos(&self) -> MutexGuard<'_, ArranjosPorArquivo> {
        self.arranjos.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Como [`Self::gravar_recentes`].
    pub fn gravar_arranjos(&self) {
        let gravacao = self.arranjos().gravar(&pasta_local(), &pasta_de_recuperacao());
        if let Err(falha) = gravacao {
            registrar_falha("gravar o arranjo das Visões", falha.motivo);
        }
    }

    pub fn esquemas(&self) -> MutexGuard<'_, EsquemasPorArquivo> {
        self.esquemas.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Como [`Self::gravar_recentes`].
    pub fn gravar_esquemas(&self) {
        let gravacao = self.esquemas().gravar(&pasta_local(), &pasta_de_recuperacao());
        if let Err(falha) = gravacao {
            registrar_falha("gravar os schemas associados", falha.motivo);
        }
    }

    /// Pasta em que "Abrir" e "Salvar como" começam. Acessa o disco.
    pub fn pasta_inicial(
        &self,
        do_documento: Option<PathBuf>,
        padrao: Option<PathBuf>,
    ) -> Option<PathBuf> {
        let ultima = self.recentes().ultima_pasta().map(Path::to_owned);
        let candidatas = [do_documento, ultima, padrao];
        candidatas.into_iter().flatten().find(|pasta| pasta.is_dir()).or_else(dialogo::documentos)
    }

    /// Apaga recentes, escolhas da exportação, chaves ocultas, arranjo das Visões, schemas
    /// associados, sessão, Rascunhos e log. Tenta cada um, e devolve a primeira falha.
    pub fn apagar_dados_locais(&self) -> Result<(), Motivo> {
        let local = pasta_local();
        let resultados = [
            self.recentes().apagar(&local),
            self.exportacao().apagar(&local),
            self.ocultos().apagar(&local),
            self.arranjos().apagar(&local),
            self.esquemas().apagar(&local),
            Sessao::apagar(&local),
            rascunhos().apagar_todos(),
            REGISTRO.apagar(),
        ];
        resultados.into_iter().collect::<Result<(), _>>().map_err(Motivo::from)
    }
}
