//! Núcleo do openJSONeditor: tudo o que não é interface.
//!
//! Só oferece funções síncronas. As demoradas recebem um sinal de cancelamento e devem rodar fora
//! da thread da interface.

pub mod analise;
pub mod arquivo;
pub mod arvore;
pub mod atualizacao;
pub mod barra_de_titulo;
pub mod busca;
pub mod chaves;
pub mod conteudo;
pub mod cor;
pub mod dialogo;
pub mod digitacao;
pub mod edicao;
pub mod esquema;
pub mod exportacao;
pub mod historico;
pub mod idioma;
pub mod instancia;
pub mod layout;
pub mod perfil;
pub mod projecao;
mod quebra;
pub mod selecao;
pub mod sistema;
pub mod tabela;
