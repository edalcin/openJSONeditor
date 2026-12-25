#![allow(unsafe_code)]

use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt as _,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOLDERID_Documents, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST,
            FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
            FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog,
            IShellItem, KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHGetKnownFolderPath,
            SIGDN_FILESYSPATH,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, Result},
};

/// COM ligado nesta thread enquanto existir.
struct Com;

impl Com {
    fn novo() -> Result<Self> {
        // SAFETY: a thread é nova, e o `drop` desfaz a chamada.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: há um `CoInitializeEx` bem-sucedido nesta thread.
        unsafe { CoUninitialize() };
    }
}

#[derive(Clone, Copy)]
pub(super) enum Alvo {
    Arquivos,
    Pasta,
}

pub(super) fn escolher(dono: isize, pasta: Option<&Path>, alvo: Alvo) -> Result<Vec<PathBuf>> {
    // Declarado antes, para ser o último a sair.
    let _com = Com::novo()?;
    // SAFETY: o COM está ligado nesta thread.
    let dialogo: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
    let opcoes = match alvo {
        Alvo::Arquivos => FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT,
        Alvo::Pasta => FOS_PICKFOLDERS | FOS_PATHMUSTEXIST,
    };
    // SAFETY: a interface é válida.
    unsafe { dialogo.SetOptions(opcoes | FOS_FORCEFILESYSTEM)? };
    comecar_em(&dialogo, pasta);
    // SAFETY: um `HWND` que deixou de existir faz a chamada falhar, sem outro efeito.
    let itens = unsafe {
        dialogo.Show(Some(HWND(dono as *mut _)))?;
        dialogo.GetResults()?
    };
    // SAFETY: a interface é válida.
    let quantos = unsafe { itens.GetCount()? };
    let caminho = |indice| {
        // SAFETY: o índice é menor que a quantidade, e o texto devolvido passa a ser nosso.
        unsafe {
            itens.GetItemAt(indice)?.GetDisplayName(SIGDN_FILESYSPATH).map(|texto| tomar(texto))
        }
    };
    (0..quantos).map(caminho).collect()
}

pub(super) fn escolher_destino(
    dono: isize,
    pasta: Option<&Path>,
    nome: &str,
    extensao: &str,
) -> Result<Option<PathBuf>> {
    // Declarado antes, para ser o último a sair.
    let _com = Com::novo()?;
    let tipo = HSTRING::from(extensao.to_uppercase());
    let filtro = HSTRING::from(format!("*.{extensao}"));
    let tipos =
        [COMDLG_FILTERSPEC { pszName: PCWSTR(tipo.as_ptr()), pszSpec: PCWSTR(filtro.as_ptr()) }];
    // SAFETY: o COM está ligado nesta thread, e os textos vivem durante as chamadas, que os copiam.
    let dialogo: IFileSaveDialog = unsafe {
        let dialogo: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        dialogo.SetOptions(FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM)?;
        dialogo.SetFileTypes(&tipos)?;
        dialogo.SetDefaultExtension(&HSTRING::from(extensao))?;
        dialogo.SetFileName(&HSTRING::from(nome))?;
        dialogo
    };
    comecar_em(&dialogo, pasta);
    // SAFETY: um `HWND` que deixou de existir faz a chamada falhar, sem outro efeito. O texto
    // devolvido passa a ser nosso.
    unsafe {
        dialogo.Show(Some(HWND(dono as *mut _)))?;
        dialogo.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH).map(|texto| Some(tomar(texto)))
    }
}

/// Uma pasta que sumiu só deixa o diálogo onde o Windows quiser.
fn comecar_em(dialogo: &IFileDialog, pasta: Option<&Path>) {
    let Some(pasta) = pasta else { return };
    // SAFETY: o texto vive durante a chamada, e a interface é válida.
    let _ = unsafe {
        SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(pasta), None)
            .and_then(|pasta| dialogo.SetFolder(&pasta))
    };
}

pub(super) fn documentos() -> Result<PathBuf> {
    // SAFETY: a função só recebe constantes, e o texto devolvido passa a ser nosso.
    unsafe {
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).map(|texto| tomar(texto))
    }
}

/// Copia e libera um texto alocado pelo COM.
///
/// # Safety
///
/// `texto` precisa ser válido, terminar em zero e ter vindo do alocador do COM.
unsafe fn tomar(texto: PWSTR) -> PathBuf {
    // SAFETY: garantido por quem chama.
    unsafe {
        let caminho = OsString::from_wide(texto.as_wide()).into();
        CoTaskMemFree(Some(texto.0.cast()));
        caminho
    }
}
