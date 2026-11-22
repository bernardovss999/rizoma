//! Tipos wire e validadores compatíveis com o núcleo de `packages/contracts` do T3.

pub mod acesso;
pub mod ajustes;
pub mod arquivos_alterados;
pub mod checagens_revisao;
pub mod ambiente;
pub mod anexos;
pub mod atalhos;
pub mod atraso;
pub mod ativos;
pub mod base;
pub mod cliente;
pub mod citacoes;
pub mod clone_url;
pub mod comando_saida;
pub mod contexto;
pub mod dica_vencimento;
pub mod comandos;
pub mod endpoint;
pub mod eventos;
pub mod execucao;
pub mod fala;
pub mod filesystem;
pub mod git;
pub mod imagens_markdown;
pub mod importacao_navegador;
pub mod issues;
pub mod leitura_preview;
pub mod linha_comando;
pub mod metadados;
pub mod modelos;
pub mod navegador;
pub mod orquestrador;
pub mod ordem_diff;
pub mod permissoes_rpc;
pub mod preview;
pub mod preview_arquivo;
pub mod provedor;
pub mod projeto;
pub mod registro_acp;
pub mod revisao;
pub mod segredo;
pub mod selecao_revisao;
pub mod sessoes_agente;
pub mod servidor;
pub mod tabela_ids;
pub mod tarefa;
pub mod vcs_erro;
pub mod terminal;
pub mod worktree_preparo;
#[cfg(test)]
mod testes;

pub use anexos::ChatAttachment;
pub use base::{CommandId, EventId, MessageId, ProjectId, ProviderInstanceId, ThreadId};
pub use comandos::OrchestrationCommand;
pub use eventos::{OrchestrationEvent, OrchestrationStreamItem, decode_stream_items};

