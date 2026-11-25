//! Núcleo de serviço do T3 dentro do app: decisões que o `apps/server` toma sem HTTP.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Cada módulo cita o arquivo de origem. Não abre porta, não chama modelo e não fala com a nuvem.

pub mod agenda;
pub mod checkpoint;
pub mod comando;
pub mod continuacao;
pub mod erros;
pub mod fila;
pub mod ignorar;
pub mod stream;

#[cfg(test)]
#[path = "../../tests/regression/nucleo-servico-do-t3.rs"]
mod nucleo_servico_do_t3;
