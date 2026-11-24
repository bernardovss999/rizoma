//! A última mensagem que a pessoa deve ler, pulando o prefixo genérico do despacho.
//! Origem: `apps/server/src/orchestration-v2/UserFacingErrors.ts`. Textos em português.

use serde_json::Value;

pub fn nome_do_provedor(instancia: &str) -> String {
    let conhecido = match instancia {
        "claude" | "claudeAgent" => Some("Claude"),
        "codex" => Some("Codex"),
        "grok" => Some("Grok"),
        "opencode" => Some("OpenCode"),
        "cursor" => Some("Cursor"),
        "pi" => Some("Pi"),
        "acp" => Some("ACP"),
        _ => None,
    };
    if let Some(nome) = conhecido {
        return nome.to_owned();
    }
    let mut base = instancia.trim_end_matches("Agent").trim().to_owned();
    if base.is_empty() {
        return instancia.to_owned();
    }
    let mut chars = base.chars();
    if let Some(p) = chars.next() {
        base = p.to_uppercase().collect::<String>() + chars.as_str();
    }
    base
}

pub fn mensagem_de_capacidade(capacidade: &str, provedor: &str) -> Option<String> {
    let nome = nome_do_provedor(provedor);
    let texto = match capacidade {
        "queued_messages" => format!("{nome} não enfileira mensagens atrás de um turno ativo."),
        "active_steering" | "interrupt_restart_steering" => format!("{nome} não redireciona um turno ativo. Pare o turno e envie a mensagem de novo."),
        "interrupt" => format!("{nome} não para um turno depois que ele começou."),
        "native_fork" => format!("{nome} não bifurca esta conversa no provedor."),
        "fork_from_turn" => format!("{nome} não bifurca a partir de um ponto anterior desta conversa."),
        "rollback" => format!("{nome} não rebobina a conversa, então este ponto não pode ser restaurado aqui."),
        "rollback_snapshot" => format!("{nome} não informou o estado rebobinado, então o ponto não foi restaurado."),
        "context_handoff" => format!("{nome} não recebe o handoff de contexto desta troca."),
        "strong_terminal_status" => format!("{nome} não confirma o fim dos turnos com segurança bastante para isto."),
        _ => return None,
    };
    Some(texto)
}

