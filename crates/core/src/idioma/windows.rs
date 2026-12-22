#![allow(unsafe_code)]

use std::ptr::null_mut;
use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

/// Tag do primeiro idioma de exibição do usuário.
pub(super) fn idioma_de_exibicao() -> Option<String> {
    let mut quantidade = 0;
    let mut tamanho = 0;
    // SAFETY: com o buffer nulo e tamanho zero, a função só informa o tamanho necessário.
    let ok = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut quantidade, null_mut(), &mut tamanho)
    };
    if ok == 0 {
        return None;
    }
    let mut lista = vec![0u16; tamanho as usize];
    // SAFETY: `lista` tem `tamanho` elementos e vive durante toda a chamada.
    let ok = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut quantidade,
            lista.as_mut_ptr(),
            &mut tamanho,
        )
    };
    if ok == 0 {
        return None;
    }
    // A lista traz as tags em ordem de preferência, cada uma terminada em zero.
    let primeira = lista.split(|&c| c == 0).next()?;
    (!primeira.is_empty()).then(|| String::from_utf16_lossy(primeira))
}
