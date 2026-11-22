//! Acabamento da linha do tempo e do texto (fatia do c-polimento).
//! A lógica fica aqui; o desenho em egui fica em `desktop`.

pub mod atalho;
pub mod codigo_por_recuo;
pub mod direcao;
pub mod formula;
pub mod meta;
pub mod video;

#[cfg(test)]
#[path = "../../../tests/regression/direcao-rtl-do-texto.rs"]
mod regressao_direcao;
#[cfg(test)]
#[path = "../../../tests/regression/atalho-1-a-9-da-pergunta.rs"]
mod regressao_atalho;
#[cfg(test)]
#[path = "../../../tests/regression/codigo-por-recuo-de-4-espacos.rs"]
mod regressao_recuo;
#[cfg(test)]
#[path = "../../../tests/regression/formula-matriz-e-somatorio.rs"]
mod regressao_formula;
#[cfg(test)]
#[path = "../../../tests/regression/meta-do-turno-com-hover.rs"]
mod regressao_meta;
#[cfg(test)]
#[path = "../../../tests/regression/video-no-markdown.rs"]
mod regressao_video;
