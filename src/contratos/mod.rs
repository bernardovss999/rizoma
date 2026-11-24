//! Tipos wire e validadores compatíveis com o núcleo de `packages/contracts` do T3.

pub mod arquivo_t3;
pub mod anexos;
pub mod armazem_local;
pub mod atraso;
pub mod prazo;
pub mod base;
pub mod comandos;
pub mod issues;
pub mod json_leniente;
pub mod linhas_cortadas;
pub mod fila_ajustes;
pub mod ganchos;
pub mod ganchos_tempo;
pub mod issue_apresentacao;
pub mod issues_extras;
pub mod issues_servico;
pub mod linear_api;
pub mod nova_conversa;
pub mod painel_direito;
pub mod preview_arquivo;
pub mod projeto_t3;
pub mod ssh_remoto;
pub mod escrita_atomica;
pub mod links_arquivo;
pub mod tokens_compositor;
pub mod caminhos;
pub mod execucao;
pub mod largura_redimensionavel;
pub mod aviso_desfazer;
pub use anexos::ChatAttachment;
pub use base::{CommandId, EventId, MessageId, ProjectId, ProviderInstanceId, ThreadId};
pub use comandos::OrchestrationCommand;


// v0.1.8 (worker contratos)
pub mod data_iso;
pub mod url;
pub mod idiomas;
pub mod utilitarios_web;
pub mod zip_previa;
pub mod colar_e_refs;
pub mod typeahead_esforco;
pub mod reacoes_pr;
pub mod ranking_busca;
pub mod mensagem_usuario;
pub mod navegacao_pastas;
pub mod json_js;
pub mod saida_terminal;
pub mod registro_controle;
pub mod clientes_controle;
pub mod pedidos_conversa;
pub mod paineis_proativos;
pub mod sincronizar_ramo;
pub mod tema_arquivo;
pub mod rascunho_t3_json;
pub mod saida_notebook;
pub mod link_descricao_pr;
pub mod texto_inteiro;
pub mod grupo_projetos;
pub mod rtf_texto;
pub mod modo_rapido; // ENCAIXE paridade-c: Modo rápido do Claude (T3 #33588)
pub mod opcoes_adiar; // ENCAIXE paridade-c: opções de adiar editáveis (T3 #33279)
