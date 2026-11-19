//! Padrões do compositor que valem no Rizoma inteiro e sobrevivem ao fechar e abrir (`padroes.json`).
//!
//! Pedido do Bernardo (19/11): escolheu uma vez, vale em todo lugar. Sem nada salvo, o Rizoma começa em
//! **Criar**, **Acesso total** e esforço **Médio**, com um modelo de verdade (nunca "Padrão do CLI").
//! A última escolha de modo, acesso, esforço, conta e modelo (por CLI) vira o padrão das próximas conversas.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const MODES: [&str; 3] = ["talk", "plan", "create"];
pub const ACCESS: [&str; 4] = ["read", "edit", "approve", "full"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Padroes {
    /// `talk`, `plan` ou `create`.
    pub mode: String,
    /// `read`, `edit`, `approve` ou `full`.
    pub access: String,
    /// `low`, `medium`, `high`…
    pub effort: String,
    /// Id da conta do Claude (vazio = a Padrão).
    pub account: String,
    /// Modelo escolhido por CLI ("Claude Code" → "opus").
    pub models: BTreeMap<String, String>,
    /// Aparência: `light` (padrão), `dark` ou `system`.
    pub theme: String,
    /// Preços personalizados por modelo, em US$ por milhão de tokens: `[entrada, saída]`.
    pub prices: BTreeMap<String, [f64; 2]>,
    /// Modelos que o seletor não lista (o escolhido na conversa continua aparecendo).
    pub hidden_models: Vec<String>,
    /// Avisos do Windows (terminou, pede aprovação, falhou).
    pub notify: crate::avisos::Avisos,
    /// Executável escolhido à mão por CLI ("Claude Code" -> caminho); vazio = o que o Rizoma achou.
    pub exe_paths: BTreeMap<String, String>,
    /// Destino das conversas novas (rótulo do CLI ou do bot); vazio = o primeiro CLI instalado.
    pub default_target: String,
}

impl Default for Padroes {
    fn default() -> Self {
        Self { mode: "create".into(), access: "full".into(), effort: "medium".into(), account: String::new(), models: BTreeMap::new(), theme: "light".into(), prices: BTreeMap::new(), hidden_models: Vec::new(), notify: Default::default(), exe_paths: BTreeMap::new(), default_target: String::new() }
    }
}

impl Padroes {
    /// Troca valores desconhecidos (arquivo antigo ou editado à mão) pelo padrão.
    pub fn normalized(mut self) -> Self {
        let base = Self::default();
        if !MODES.contains(&self.mode.as_str()) {
            self.mode = base.mode;
        }
        if !ACCESS.contains(&self.access.as_str()) {
            self.access = base.access;
        }
        if self.effort.trim().is_empty() {
            self.effort = base.effort;
        }
        self.models.retain(|cli, model| !cli.trim().is_empty() && !model.trim().is_empty());
        self.theme = crate::tema::normalizar(&self.theme).to_owned();
        self.prices.retain(|model, p| !model.trim().is_empty() && p.iter().all(|v| v.is_finite() && *v >= 0.0));
        self.hidden_models.retain(|m| !m.trim().is_empty());
        self.hidden_models.sort();
        self.hidden_models.dedup();
        self.exe_paths.retain(|cli, path| !cli.trim().is_empty() && !path.trim().is_empty());
        self.default_target = self.default_target.trim().to_owned();
        self
    }
}

pub fn load(path: &Path) -> Padroes {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Padroes>(&raw).ok())
        .unwrap_or_default()
        .normalized()
}

/// Grava inteiro num arquivo ao lado e troca de nome, para nunca deixar o JSON pela metade.
pub fn save(path: &Path, padroes: &Padroes) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(padroes).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

/// O seletor esconde o modelo? Nunca esconde o que a conversa já usa.
pub fn is_hidden(hidden: &[String], id: &str, selected: &str) -> bool {
    id != selected && hidden.iter().any(|h| h == id)
}

/// O modelo concreto de uma conversa nova: o último escolhido neste CLI, senão o padrão que o CLI declara,
/// senão o primeiro da lista. `None` só quando o CLI não lista modelo nenhum.
pub fn model_for(saved: Option<&str>, cli_default: Option<&str>, available: &[String]) -> Option<String> {
    let known = |id: &str| available.iter().any(|m| m == id);
    saved
        .filter(|id| !id.is_empty() && (available.is_empty() || known(id)))
        .or(cli_default.filter(|id| !id.is_empty()))
        .map(str::to_owned)
        .or_else(|| available.first().cloned())
}

/// O esforço que vale para o modelo: o pedido se ele aceita; senão Médio; senão o primeiro; vazio se não há ajuste.
pub fn effort_for(wanted: &str, available: &[String]) -> String {
    if available.is_empty() {
        return String::new();
    }
    if available.iter().any(|e| e == wanted) {
        return wanted.to_owned();
    }
    available.iter().find(|e| *e == "medium").or_else(|| available.first()).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_arquivo_comeca_em_criar_acesso_total_e_medio() {
        let dir = std::env::temp_dir().join(format!("rizoma-padroes-{}", std::process::id()));
        let p = load(&dir.join("padroes.json"));
        assert_eq!((p.mode.as_str(), p.access.as_str(), p.effort.as_str()), ("create", "full", "medium"));
    }

    #[test]
    fn salvar_uma_vez_vale_depois_de_reabrir() {
        let dir = std::env::temp_dir().join(format!("rizoma-padroes-reabrir-{}", std::process::id()));
        let path = dir.join("padroes.json");
        let mut p = Padroes::default();
        p.mode = "plan".into();
        p.access = "edit".into();
        p.effort = "high".into();
        p.models.insert("Claude Code".into(), "sonnet".into());
        save(&path, &p).unwrap();
        assert_eq!(load(&path), p);
        assert!(!path.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn valores_estranhos_voltam_ao_padrao() {
        let p: Padroes = serde_json::from_str(r#"{"mode":"xyz","access":"","effort":"","models":{"":"a","Codex CLI":""}}"#).unwrap();
        let p = p.normalized();
        assert_eq!((p.mode.as_str(), p.access.as_str(), p.effort.as_str()), ("create", "full", "medium"));
        assert!(p.models.is_empty());
    }

    #[test]
    fn modelo_da_thread_nova_e_sempre_um_modelo_de_verdade() {
        let list = vec!["opus".to_string(), "sonnet".to_string()];
        assert_eq!(model_for(Some("sonnet"), Some("opus"), &list).as_deref(), Some("sonnet"));
        assert_eq!(model_for(Some("sumiu"), Some("opus"), &list).as_deref(), Some("opus"));
        assert_eq!(model_for(None, None, &list).as_deref(), Some("opus"));
        assert_eq!(model_for(None, None, &[]), None);
    }

    #[test]
    fn esforco_medio_quando_o_modelo_aceita() {
        let e = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(effort_for("medium", &e(&["low", "medium", "high"])), "medium");
        assert_eq!(effort_for("xhigh", &e(&["low", "medium", "high"])), "medium");
        assert_eq!(effort_for("medium", &e(&["low", "high"])), "low");
        assert_eq!(effort_for("medium", &[]), "");
    }
}
