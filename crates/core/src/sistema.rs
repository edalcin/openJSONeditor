//! Versão do Windows, para o relato de problemas.
#![allow(unsafe_code)]

use windows_sys::{
    Wdk::System::SystemServices::RtlGetVersion, Win32::System::SystemInformation::OSVERSIONINFOW,
};

/// Primeiro build do Windows 11, que ainda se identifica como versão 10.0.
const PRIMEIRO_BUILD_DO_11: u32 = 22_000;

/// Nome e build do Windows, como `Windows 11 (10.0.26300)`.
pub fn versao_do_windows() -> String {
    let mut versao = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `versao` tem o tamanho informado e vive durante a chamada, que nunca falha.
    unsafe { RtlGetVersion(&mut versao) };
    let (maior, menor, build) =
        (versao.dwMajorVersion, versao.dwMinorVersion, versao.dwBuildNumber);
    let nome = if build >= PRIMEIRO_BUILD_DO_11 { 11 } else { maior };
    format!("Windows {nome} ({maior}.{menor}.{build})")
}
