//! Tipos wire e validadores compatíveis com o núcleo de `packages/contracts` do T3.

pub mod anexos;
pub mod base;
pub mod comandos;
pub mod eventos;
pub mod execucao;
#[cfg(test)]
mod testes;

pub use anexos::ChatAttachment;
pub use base::{CommandId, EventId, MessageId, ProjectId, ProviderInstanceId, ThreadId};
pub use comandos::OrchestrationCommand;
pub use eventos::{OrchestrationEvent, OrchestrationStreamItem, decode_stream_items};

