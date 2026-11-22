//! Tipos wire e validadores compatíveis com o núcleo de `packages/contracts` do T3.

pub mod acesso;
pub mod ajustes;
pub mod ambiente;
pub mod anexos;
pub mod area_transferencia;
pub mod armazem_local;
pub mod aparelho;
pub mod atalhos;
pub mod atraso;
pub mod ativos;
pub mod base;
pub mod busca_modelos;
pub mod cliente;
pub mod desfazer_conversa;
pub mod contexto;
pub mod comandos;
pub mod eventos;
pub mod execucao;
pub mod fila_ajustes;
pub mod filesystem;
pub mod ganchos;
pub mod ganchos_tempo;
pub mod git;
pub mod issue_apresentacao;
pub mod issues;
pub mod issues_extras;
pub mod issues_servico;
pub mod links_pedido;
pub mod menu_conversa;
pub mod metadados;
pub mod modelos;
pub mod navegador;
pub mod nova_conversa;
pub mod orquestrador;
pub mod ordem_diff;
pub mod painel_direito;
pub mod preview;
pub mod provedor;
pub mod projeto;
pub mod projeto_remover;
pub mod projeto_t3;
pub mod registro_acp;
pub mod relogio;
pub mod revisao;
pub mod segredo;
pub mod servidor;
pub mod tabela_ids;
pub mod tarefa;
pub mod terminal;
#[cfg(test)]
mod testes;

pub use anexos::ChatAttachment;
pub use base::{CommandId, EventId, MessageId, ProjectId, ProviderInstanceId, ThreadId};
pub use comandos::OrchestrationCommand;
pub use eventos::{OrchestrationEvent, OrchestrationStreamItem, decode_stream_items};

