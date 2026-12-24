//! Tema da barra de título, que o Windows desenha. O gpui só a deixa no tema do sistema.

#![allow(unsafe_code)]

use std::ptr::from_ref;
use windows_sys::{
    Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
    core::BOOL,
};

/// Escurece ou clareia a barra de título da janela `HWND`.
///
/// Uma versão do Windows que não conhece a opção a ignora, e a barra continua como estava.
pub fn escurecer(janela: isize, escura: bool) {
    let valor = BOOL::from(escura);
    // SAFETY: `valor` vive durante a chamada, com o tamanho informado. Um `HWND` que deixou de
    // existir só faz a chamada falhar.
    unsafe {
        DwmSetWindowAttribute(
            janela as *mut _,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            from_ref(&valor).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}
