//! Tipos wire e validadores compatíveis com o núcleo de `packages/contracts` do T3.

pub mod ambiente;
pub mod anexos;
pub mod atalhos;
pub mod ativos;
pub mod base;
pub mod comandos;
pub mod eventos;
pub mod execucao;
pub mod filesystem;
pub mod git;
pub mod issues;
pub mod metadados;
pub mod modelos;
pub mod navegador;
pub mod preview;
pub mod provedor;
pub mod projeto;
pub mod revisao;
pub mod segredo;
pub mod tabela_ids;
pub mod tarefa;
pub mod terminal;
#[cfg(test)]
mod testes;

pub use anexos::ChatAttachment;
pub use base::{CommandId, EventId, MessageId, ProjectId, ProviderInstanceId, ThreadId};
pub use comandos::OrchestrationCommand;
pub use eventos::{OrchestrationEvent, OrchestrationStreamItem, decode_stream_items};

