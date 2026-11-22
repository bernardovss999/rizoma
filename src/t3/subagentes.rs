//! Subagentes na mesma pergunta, como o t3code mostra: cada subagente que o agente principal dispara (ferramenta
//! `Task`/`Agent` do Claude Code, `collabAgentToolCall` `spawnAgent` do Codex) vira um cartão na timeline com nome,
//! modelo, estado, a tarefa e os passos dele, e a conversa avisa "Aguardando 2 subagentes" enquanto eles rodam.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `packages/client-runtime/src/state/subagentRuntime.ts` (`isLiveSubagentTurnItem`, `waitingOnSubagentsLabel`);
//! - `packages/client-runtime/src/state/thread-execution.ts` (`formatProviderSubagentStatus`);
//! - `apps/web/src/components/chat/ProviderSubagentBar.tsx` ("Runs on its own", modelo e esforço);
//! - `apps/web/src/components/chat/MessagesTimeline.logic.ts` (`withoutSubagentDelegationRows`: a chamada que
//!   dispara o subagente não aparece também como passo comum).
//! Os textos foram traduzidos para o português.

use crate::sessions::Event;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Running,
    Done,
    Failed,
    /// O turno do agente principal acabou antes do subagente responder (interrompido).
    Stopped,
}

impl Status {
    pub fn live(self) -> bool {
        self == Status::Running
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subagent {
    /// O id da chamada que disparou o subagente (`tool_use.id` do Claude, `item.id` do Codex).
    pub id: String,
    /// Conversa filha, aberta por "Abrir conversa do subagente".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub thread_id: String,
    /// O tipo do subagente (`subagent_type`) ou a descrição curta.
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// O que o agente principal pediu.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub task: String,
    pub status: Status,
    /// Passos do subagente ("Read · src/main.rs"), no mesmo formato de `Message::tools`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// O começo da resposta que o subagente devolveu.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub summary: String,
    pub started_ms: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub finished_ms: u64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// Aplica um evento do turno à lista de subagentes da mensagem. Devolve se algo mudou.
pub fn apply(list: &mut Vec<Subagent>, event: &Event, now_ms: u64) -> bool {
    match event {
        Event::Subagent { id, name, model, task } => {
            if let Some(existing) = list.iter_mut().find(|s| &s.id == id) {
                // O Codex manda o mesmo item no início e no fim: reaproveita o cartão.
                if existing.model.is_empty() {
                    existing.model.clone_from(model);
                }
                return false;
            }
            list.push(Subagent {
                id: id.clone(),
                name: if name.trim().is_empty() { "Subagente".into() } else { name.clone() },
                model: model.clone(),
                task: task.clone(),
                started_ms: now_ms,
                ..Default::default()
            });
            true
        }
        Event::SubagentStep { parent, name, detail } => {
            // Passo de um subagente que ainda não apareceu (linha fora de ordem): cria o cartão sem nome.
            if !list.iter().any(|s| &s.id == parent) {
                list.push(Subagent { id: parent.clone(), name: "Subagente".into(), started_ms: now_ms, ..Default::default() });
            }
            let Some(sub) = list.iter_mut().find(|s| &s.id == parent) else { return false };
            sub.steps.push(if detail.is_empty() { name.clone() } else { format!("{name} · {detail}") });
            true
        }
        Event::SubagentDone { id, ok, summary } => {
            let Some(sub) = list.iter_mut().find(|s| &s.id == id) else { return false };
            sub.status = if *ok { Status::Done } else { Status::Failed };
            sub.finished_ms = now_ms;
            if !summary.trim().is_empty() {
                sub.summary = short(summary.trim(), 600);
            }
            true
        }
        Event::Done { ok, .. } => {
            // O turno principal acabou: quem ainda rodava terminou junto (ou foi interrompido).
            let mut changed = false;
            for sub in list.iter_mut().filter(|s| s.status.live()) {
                sub.status = if *ok { Status::Done } else { Status::Stopped };
                sub.finished_ms = now_ms;
                changed = true;
            }
            changed
        }
        _ => false,
    }
}

pub fn running(list: &[Subagent]) -> usize {
    list.iter().filter(|s| s.status.live()).count()
}

/// `waitingOnSubagentsLabel` do t3code.
pub fn waiting_label(count: usize) -> String {
    if count == 1 { "Aguardando um subagente".into() } else { format!("Aguardando {count} subagentes") }
}

/// `formatProviderSubagentStatus` do t3code, em português: "Rodando há 12s", "Concluído em 1m 05s"…
pub fn status_label(sub: &Subagent, now_ms: u64) -> String {
    let secs = |end: u64| end.saturating_sub(sub.started_ms) / 1000;
    match sub.status {
        Status::Running => format!("Rodando há {}", super::timeline::elapsed_label(secs(now_ms))),
        Status::Done if sub.finished_ms > 0 => format!("Concluído em {}", super::timeline::elapsed_label(secs(sub.finished_ms))),
        Status::Done => "Concluído".into(),
        Status::Failed => "Falhou".into(),
        Status::Stopped => "Parado".into(),
    }
}

/// "3 passos" / "1 passo".
pub fn steps_label(n: usize) -> String {
    if n == 1 { "1 passo".into() } else { format!("{n} passos") }
}

fn short(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    format!("{}…", text.chars().take(max).collect::<String>().trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn(id: &str) -> Event {
        Event::Subagent { id: id.into(), name: "Explore".into(), model: "haiku".into(), task: "Ache os testes".into() }
    }

    #[test]
    fn subagente_nasce_rodando_recebe_passos_e_termina() {
        let mut list = Vec::new();
        assert!(apply(&mut list, &spawn("t1"), 1_000));
        assert_eq!(running(&list), 1);
        assert!(apply(&mut list, &Event::SubagentStep { parent: "t1".into(), name: "Read".into(), detail: "a.rs".into() }, 2_000));
        assert_eq!(list[0].steps, vec!["Read · a.rs"]);
        assert!(apply(&mut list, &Event::SubagentDone { id: "t1".into(), ok: true, summary: "Achei 3 testes.".into() }, 66_000));
        assert_eq!(list[0].status, Status::Done);
        assert_eq!(status_label(&list[0], 99_000), "Concluído em 1m 05s");
        assert_eq!(list[0].summary, "Achei 3 testes.");
    }

    #[test]
    fn mesmo_item_do_codex_nao_duplica_o_cartao() {
        let mut list = Vec::new();
        apply(&mut list, &spawn("c1"), 0);
        assert!(!apply(&mut list, &spawn("c1"), 10));
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn fim_do_turno_fecha_quem_ainda_rodava() {
        let mut list = Vec::new();
        apply(&mut list, &spawn("a"), 0);
        apply(&mut list, &spawn("b"), 0);
        apply(&mut list, &Event::SubagentDone { id: "a".into(), ok: false, summary: String::new() }, 5);
        apply(&mut list, &Event::Done { ok: false, summary: String::new() }, 9);
        assert_eq!((list[0].status, list[1].status), (Status::Failed, Status::Stopped));
        assert_eq!(running(&list), 0);
    }

    #[test]
    fn passo_antes_do_cartao_cria_o_cartao() {
        let mut list = Vec::new();
        apply(&mut list, &Event::SubagentStep { parent: "x".into(), name: "Bash".into(), detail: String::new() }, 0);
        assert_eq!((list.len(), list[0].name.as_str(), list[0].steps[0].as_str()), (1, "Subagente", "Bash"));
    }

    #[test]
    fn linhas_do_claude_viram_cartao_passos_e_resultado() {
        use crate::sessions::parse_claude_line;
        let spawn = r#"{"type":"assistant","message":{"model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_T","name":"Task","input":{"description":"Achar os testes","prompt":"Procure os testes","subagent_type":"Explore","model":"haiku"}}]},"parent_tool_use_id":null}"#;
        let child = r#"{"type":"assistant","message":{"model":"claude-haiku-5-5","content":[{"type":"tool_use","id":"toolu_C","name":"Grep","input":{"pattern":"fn teste"}}]},"parent_tool_use_id":"toolu_T"}"#;
        let done = r#"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"toolu_T","type":"tool_result","content":[{"type":"text","text":"Achei 3."}]}]},"parent_tool_use_id":null,"tool_use_result":{"status":"completed","agentId":"a1","content":[{"type":"text","text":"Achei 3."}],"totalToolUseCount":1}}"#;
        let events: Vec<Event> = [spawn, child, done].iter().flat_map(|l| parse_claude_line(l)).collect();
        assert!(!events.iter().any(|e| matches!(e, Event::Tool { .. })), "a chamada Task e os passos do filho não viram passos do agente principal: {events:?}");
        let mut list = Vec::new();
        for e in &events {
            apply(&mut list, e, 0);
        }
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].name.as_str(), list[0].model.as_str(), list[0].task.as_str()), ("Explore", "haiku", "Achar os testes"));
        assert_eq!(list[0].steps, vec!["Grep · fn teste"]);
        assert_eq!((list[0].status, list[0].summary.as_str()), (Status::Done, "Achei 3."));
    }

    #[test]
    fn rotulos_como_o_t3() {
        assert_eq!(waiting_label(1), "Aguardando um subagente");
        assert_eq!(waiting_label(3), "Aguardando 3 subagentes");
        let sub = Subagent { started_ms: 0, ..Default::default() };
        assert_eq!(status_label(&sub, 12_000), "Rodando há 12s");
        assert_eq!(steps_label(1), "1 passo");
    }
}
