//! Sessões de agente importadas de Claude, Codex e Pi.
//! Espelha `packages/contracts/src/agentSessions.ts`.
//! Projeto sumido e projeto que trocou de pasta têm frases estáveis. Fonte fora da lista não entra.

pub const AGENT_SESSION_SOURCES: &[&str] = &["claudeAgent", "codex", "pi"];

pub fn agent_session_import_not_found(project_id: &str) -> String {
    format!("Project '{project_id}' does not exist.")
}

pub fn agent_session_import_changed(project_id: &str) -> String {
    format!("Project '{project_id}' changed directories. Scan for projects again before importing history.")
}

pub fn agent_session_scan_error(operation: &str) -> Result<String, &'static str> {
    if operation != "read-settings" && operation != "read-projects" {
        return Err("operation");
    }
    Ok(format!("Failed to scan agent sessions during {operation}."))
}

pub fn agent_session_source(value: &str) -> Option<&'static str> {
    AGENT_SESSION_SOURCES.iter().copied().find(|source| *source == value)
}
