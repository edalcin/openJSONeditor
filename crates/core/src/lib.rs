//! Núcleo do openJSONeditor: tudo o que não é interface.
//!
//! Só oferece funções síncronas. As demoradas recebem um sinal de cancelamento e devem rodar fora
//! da thread da interface.

pub mod analise;
pub mod atualizacao;
pub mod idioma;
