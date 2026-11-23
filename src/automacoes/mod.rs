//! Automações (as tarefas agendadas do T3) sem interface: rótulos, fuso por instante, lógica do editor e o
//! histórico do compositor que pula mensagens de automação. O motor (arquivo, conferência, disparo) fica em
//! `crate::agenda` e `crate::agendador`; a tela, em `crate::desktop::agenda_view` e `crate::desktop::automacoes_conversa`.

pub mod fuso;
pub mod git;
pub mod historico;
pub mod rascunho;
pub mod rotulos;
