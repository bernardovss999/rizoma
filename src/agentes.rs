//! Agentes criados no Rizoma, separados dos bots do OpenBot.
//!
//! Cada agente é um nome, um texto de instrução e o CLI que executa. A ficha fica em `agentes.json`,
//! na pasta local do Rizoma. O bot do OpenBot não é copiado: quando o destino é um bot, a conversa
//! continua na API do OpenBot.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    /// O que este agente deve fazer, colocado antes de cada pedido.
    pub instructions: String,
    /// Rótulo do CLI, como em `harness::catalog` (`Claude Code`, `Codex CLI`…).
    pub cli: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
}

pub fn load(path: &Path) -> Vec<Agent> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, agents: &[Agent]) -> crate::local::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let staging = path.with_extension("tmp");
    fs::write(&staging, serde_json::to_string_pretty(agents)?)?;
    fs::rename(&staging, path)?;
    Ok(())
}

/// Junta a instrução do agente ao pedido. Sem instrução, o pedido sai como está.
pub fn with_instructions(instructions: &str, prompt: &str) -> String {
    let instructions = instructions.trim();
    if instructions.is_empty() {
        return prompt.to_owned();
    }
    format!("Instruções deste agente do Rizoma:\n{instructions}\n\nPedido:\n{prompt}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instrucao_vai_antes_do_pedido_e_some_quando_vazia() {
        assert_eq!(with_instructions("  ", "oi"), "oi");
        let text = with_instructions("Responda curto.", "Revise o README");
        assert!(text.starts_with("Instruções deste agente do Rizoma:\nResponda curto."));
        assert!(text.ends_with("Pedido:\nRevise o README"));
    }

    #[test]
    fn ficha_grava_e_reabre() {
        let dir = std::env::temp_dir().join(format!("rizoma-agentes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agentes.json");
        let agent = Agent {
            id: "a1".into(),
            name: "Revisor".into(),
            instructions: "Não invente arquivo.".into(),
            cli: "Claude Code".into(),
            model: "opus".into(),
            effort: "high".into(),
        };
        save(&path, &[agent.clone()]).unwrap();
        assert_eq!(load(&path), vec![agent]);
        let _ = fs::remove_dir_all(&dir);
    }
}
