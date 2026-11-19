//! Orquestração por eventos, como `apps/server/src/orchestration-v2` do T3 Code: comando → decisor → evento → projeção,
//! com log de eventos persistido e reidratação ao abrir. As conversas do Rizoma (`threads::Thread`) são a projeção.
//!
//! Peças: `comando` (o que se quer), `decisor` (regras), `evento` (fatos), `projecao` (estado), `motor` (recibos, log,
//! compactação, alinhamento com a lista da tela), `ponte` (abrir/gravar no app).

pub mod comando;
pub mod decisor;
pub mod evento;
pub mod motor;
pub mod ponte;
pub mod projecao;

#[cfg(test)]
mod testes;

pub use comando::{Comando, Envelope};
pub use evento::Evento;
pub use motor::Motor;
pub use projecao::Projecao;
