//! Chamadas de ferramenta na conversa: o ajuste "Tool calls in chat" do t3code (`docs/user/activity-log.md`).
//! - **Tudo**: o grupo "Trabalhou por… · N passos" aparece sempre;
//! - **Só falhas** (Hide successful): o grupo some quando o turno deu certo e fica quando falhou;
//! - **Nada** (Hide all): nenhum grupo; enquanto o agente trabalha aparece só "Pensando…";
//! - **Zen**: como Nada e, além disso, só a última resposta de cada pedido fica na tela.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolCalls {
    #[default]
    All,
    FailuresOnly,
    None,
    Zen,
}

impl ToolCalls {
    pub const ALL: [ToolCalls; 4] = [ToolCalls::All, ToolCalls::FailuresOnly, ToolCalls::None, ToolCalls::Zen];

    pub fn label(self) -> &'static str {
        match self {
            ToolCalls::All => "Mostrar tudo",
            ToolCalls::FailuresOnly => "Só as que falharam",
            ToolCalls::None => "Ocultar todas",
            ToolCalls::Zen => "Zen (só o pedido e a resposta final)",
        }
    }

    /// O grupo de passos aparece? `live` = o turno ainda roda; `ok` = resultado do turno (`None` enquanto roda).
    pub fn shows_group(self, steps: usize, live: bool, ok: Option<bool>) -> bool {
        match self {
            ToolCalls::All => steps > 0 || live,
            ToolCalls::FailuresOnly => (steps > 0 && ok == Some(false)) || (live && steps > 0),
            ToolCalls::None | ToolCalls::Zen => false,
        }
    }

    /// T3 #40905 (`itemizedFailedRunIds`): o turno que parou só por limite de uso não abre os passos como
    /// falha; a pausa (e o aviso de retomar) não desfaz o agrupamento.
    pub fn resultado_para_grupo(ok: Option<bool>, so_limite_de_uso: bool) -> Option<bool> {
        if ok == Some(false) && so_limite_de_uso { Some(true) } else { ok }
    }

    /// Com tudo oculto e o agente trabalhando, a linha "Pensando…" ocupa o lugar do grupo.
    pub fn shows_thinking_label(self, live: bool) -> bool {
        live && matches!(self, ToolCalls::None | ToolCalls::Zen)
    }

    /// No Zen, uma resposta intermediária some: só a última de cada pedido (a seguinte é de quem pede ou não existe).
    pub fn hides_intermediate_reply(self, next_is_agent: bool) -> bool {
        self == ToolCalls::Zen && next_is_agent
    }
}

pub fn load(path: &std::path::Path) -> ToolCalls {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| serde_json::from_value(v.get("chamadas")?.clone()).ok())
        .unwrap_or_default()
}

pub fn save(path: &std::path::Path, mode: ToolCalls) -> std::io::Result<()> {
    std::fs::write(path, serde_json::json!({ "chamadas": mode }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_modo_decide_se_o_grupo_aparece() {
        assert!(ToolCalls::All.shows_group(3, false, Some(true)));
        assert!(!ToolCalls::All.shows_group(0, false, Some(true)));
        assert!(!ToolCalls::FailuresOnly.shows_group(3, false, Some(true)));
        assert!(ToolCalls::FailuresOnly.shows_group(3, false, Some(false)));
        assert!(ToolCalls::FailuresOnly.shows_group(2, true, None), "mostra enquanto roda");
        assert!(!ToolCalls::None.shows_group(9, true, Some(false)));
        assert!(!ToolCalls::Zen.shows_group(9, false, Some(false)));
    }

    #[test]
    fn pensando_e_zen() {
        assert!(ToolCalls::None.shows_thinking_label(true));
        assert!(!ToolCalls::None.shows_thinking_label(false));
        assert!(!ToolCalls::All.shows_thinking_label(true));
        assert!(ToolCalls::Zen.hides_intermediate_reply(true));
        assert!(!ToolCalls::Zen.hides_intermediate_reply(false));
        assert!(!ToolCalls::All.hides_intermediate_reply(true));
    }

    #[test]
    fn grava_e_le_o_modo_e_ignora_arquivo_quebrado() {
        let path = std::env::temp_dir().join(format!("rizoma-atividade-{}.json", std::process::id()));
        save(&path, ToolCalls::Zen).unwrap();
        assert_eq!(load(&path), ToolCalls::Zen);
        std::fs::write(&path, "{ quebrado").unwrap();
        assert_eq!(load(&path), ToolCalls::All);
        let _ = std::fs::remove_file(&path);
        assert_eq!(load(&path), ToolCalls::All);
    }
}
