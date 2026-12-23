//! Pastas do perfil do Windows e os dados do aplicativo que ficam nelas.

use openjsoneditor_core::{
    dialogo,
    perfil::{Leitura, Preferencias, Recentes},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// Recentes, sessão, Rascunhos e log.
pub fn pasta_local() -> PathBuf {
    pasta_em("LOCALAPPDATA")
}

/// Onde fica a cópia do conteúdo durante uma gravação direta.
pub fn pasta_de_recuperacao() -> PathBuf {
    pasta_local().join("recuperacao")
}

fn pasta_em(variavel: &str) -> PathBuf {
    let raiz = std::env::var_os(variavel).map_or_else(std::env::temp_dir, PathBuf::from);
    raiz.join("openJSONeditor")
}

/// Uma cópia aponta para os mesmos recentes, para que sejam gravados em segundo plano.
#[derive(Clone)]
pub struct Perfil {
    preferencias: Preferencias,
    recentes: Arc<Mutex<Recentes>>,
}

impl Perfil {
    /// Lê os dados e cria o arquivo de preferências, se ainda não há um.
    pub fn abrir() -> (Self, Leitura) {
        let pasta = pasta_em("APPDATA");
        let (preferencias, leitura) = Preferencias::ler(&pasta);
        if leitura == Leitura::Ausente {
            // Sem o arquivo valem os mesmos padrões: uma falha aqui não muda nada.
            let _ = preferencias.gravar(&pasta, &pasta_de_recuperacao());
        }
        let recentes = Arc::new(Mutex::new(Recentes::ler(&pasta_local())));
        (Self { preferencias, recentes }, leitura)
    }

    pub fn recentes(&self) -> MutexGuard<'_, Recentes> {
        self.recentes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Grava os recentes como estão agora. Acessa o disco.
    pub fn gravar_recentes(&self) {
        // Travados durante a gravação, para que a mais nova seja sempre a última.
        // Perder a lista não atrapalha o uso: a falha não interrompe o usuário.
        let _ = self.recentes().gravar(&pasta_local(), &pasta_de_recuperacao());
    }

    /// Pasta em que "Abrir" e "Salvar como" começam. Acessa o disco.
    pub fn pasta_inicial(&self, do_documento: Option<&Path>) -> Option<PathBuf> {
        let ultima = self.recentes().ultima_pasta().map(Path::to_owned);
        let candidatas =
            [do_documento.map(Path::to_owned), ultima, self.preferencias.pasta_padrao.clone()];
        candidatas.into_iter().flatten().find(|pasta| pasta.is_dir()).or_else(dialogo::documentos)
    }
}
