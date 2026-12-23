#![allow(unsafe_code)]

use std::{io, os::windows::ffi::OsStrExt as _, path::Path, ptr::null};
use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

/// Põe `novo` no lugar de `original`, que mantém permissões e atributos.
pub(super) fn trocar(original: &Path, novo: &Path) -> io::Result<()> {
    let terminado_em_zero =
        |caminho: &Path| caminho.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let original = terminado_em_zero(original);
    let novo = terminado_em_zero(novo);
    // SAFETY: os dois caminhos terminam em zero e vivem durante toda a chamada. Os demais
    // parâmetros são opcionais.
    let ok = unsafe { ReplaceFileW(original.as_ptr(), novo.as_ptr(), null(), 0, null(), null()) };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
