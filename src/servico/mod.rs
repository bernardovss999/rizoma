//! Núcleo de serviço do T3 dentro do app: decisões que o `apps/server` toma sem HTTP.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Cada módulo cita o arquivo de origem. Não abre porta, não chama modelo e não fala com a nuvem.

pub mod agenda;
pub mod checkpoint;
pub mod coalescer;
pub mod comando;
pub mod compactacao;
pub mod continuacao;
pub mod cursor_modo;
pub mod dica;
pub mod diff;
pub mod erros;
pub mod escopo;
pub mod fila;
pub mod fundo;
pub mod ignorar;
pub mod modelo;
pub mod modos;
pub mod nota;
pub mod ociosa;
pub mod stream;
pub mod terminal;
pub mod texto;
pub mod titulo;
pub mod transicao;

#[cfg(test)]
#[path = "../../tests/regression/nucleo-servico-do-t3.rs"]
mod nucleo_servico_do_t3;
