//! Do T3:
//! - núcleo de `packages/shared/src/composerContextReferences.ts`: links `[rótulo](t3-context://v1/tipo/id)`
//!   (formatar, ler, coletar, trocar), rótulo saneado, id de contexto com resumo FNV-1a, e o pedido que
//!   substitui uma mensagem só com anexos;
//! - `packages/client-runtime/src/userMessage.ts`: cartões de arquivo da bolha, quem escreveu a mensagem
//!   (automação, agente, T3 Code, convidado) e agrupamento de mensagens próprias seguidas e de condução.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.


pub const ATTACHMENT_ONLY_BOOTSTRAP_PROMPT: &str =
    "[User attached one or more files without additional text. Respond using the conversation context and the attached files.]";

/// `isAttachmentOnlyBootstrapPrompt` (o `Ultrathink:` do Claude na frente também vale).
pub fn is_attachment_only_bootstrap_prompt(t: &str) -> bool {
    let sem = if t.len() >= 11 && t[..11].eq_ignore_ascii_case("ultrathink:") { t[11..].trim_start() } else { t };
    sem == ATTACHMENT_ONLY_BOOTSTRAP_PROMPT
}

// ------------------------------------------------------------------------------------------------
// userMessage.ts
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MensagemUsuario {
    pub id: Option<String>,
    pub role: String,
    pub text: String,
    /// `user` ou `agent`.
    pub created_by: Option<String>,
    /// `server`, `mcp`, `provider`...
    pub creation_source: Option<String>,
    pub scheduled_task_id: Option<String>,
    /// (nome, texto) do convidado.
    pub guest: Option<(String, String)>,
    /// `steer`, `promoted_queued_to_steer`...
    pub input_intent: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Atribuicao {
    Automation,
    Agent,
    T3code,
    Guest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApresentacaoMensagem {
    pub text: String,
    pub attribution: Option<Atribuicao>,
    pub scheduled_task_id: Option<String>,
    pub guest_name: Option<String>,
}

/// `^\[Triggered by schedule task: [^\r\n]+\]\r?\n\r?\n`: devolve o tamanho do prefixo.
fn prefixo_automacao(t: &str) -> Option<usize> {
    let r = t.strip_prefix("[Triggered by schedule task: ")?;
    let fecha = r.find(|c: char| c == '\r' || c == '\n').map_or(r.len(), |x| x);
    let linha = &r[..fecha];
    let fim = linha.rfind(']')?;
    if fim == 0 || fim + 1 != linha.len() {
        return None;
    }
    let mut resto = &r[fecha..];
    let base = t.len() - r.len() + fecha;
    for _ in 0..2 {
        resto = resto.strip_prefix("\r\n").or_else(|| resto.strip_prefix('\n'))?;
    }
    Some(base + (r.len() - fecha - resto.len()))
}

/// `^scheduled-task-message:(.+):\d+:(?:scheduled|manual)$`.
fn tarefa_do_id(id: &str) -> Option<String> {
    let r = id.strip_prefix("scheduled-task-message:")?;
    let r = r.strip_suffix(":scheduled").or_else(|| r.strip_suffix(":manual"))?;
    let (tarefa, num) = r.rsplit_once(':')?;
    (!tarefa.is_empty() && !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())).then(|| tarefa.to_owned())
}

/// `resolveUserMessagePresentation`.
pub fn resolve_user_message_presentation(m: &MensagemUsuario) -> ApresentacaoMensagem {
    let ap = |text: String, attribution, sched| ApresentacaoMensagem { text, attribution, scheduled_task_id: sched, guest_name: None };
    if m.role != "user" {
        return ap(m.text.clone(), None, None);
    }
    if let Some((nome, texto)) = &m.guest {
        return ApresentacaoMensagem { text: texto.clone(), attribution: Some(Atribuicao::Guest), scheduled_task_id: None, guest_name: Some(nome.clone()) };
    }
    if let Some(t) = &m.scheduled_task_id {
        return ap(m.text.clone(), Some(Atribuicao::Automation), Some(t.clone()));
    }
    if let Some(n) = prefixo_automacao(&m.text) {
        let tarefa = m.id.as_deref().and_then(tarefa_do_id);
        if tarefa.is_some() || m.created_by.as_deref() == Some("agent") {
            return ap(m.text[n..].to_owned(), Some(Atribuicao::Automation), tarefa);
        }
    }
    let texto = if is_attachment_only_bootstrap_prompt(&m.text) { String::new() } else { m.text.clone() };
    let atr = match (m.created_by.as_deref(), m.creation_source.as_deref()) {
        (Some("agent"), Some("server")) => Some(Atribuicao::T3code),
        (Some("agent"), _) => Some(Atribuicao::Agent),
        _ => None,
    };
    ap(texto, atr, None)
}

