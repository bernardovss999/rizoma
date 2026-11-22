//! Configuração por projeto (as "project settings" do t3code, `docs/user/project-settings.md`): instruções fixas para
//! o agente, comando de verificação, destino, modelo, esforço, conta do Claude, MCP, pasta de trabalho e o endereço da
//! prévia do site. Fica em `projetos-config.json`, na pasta do Rizoma. As conversas novas do projeto já nascem com
//! isso; as instruções valem em todo turno das conversas do projeto.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

pub(crate) type Titles = BTreeMap<String, String>;

pub(crate) fn load_titles(path: &Path) -> Result<Titles, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Titles::new()),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn save_titles(path: &Path, titles: &Titles) -> Result<(), String> {
    let staging = path.with_extension("tmp");
    let bytes = serde_json::to_vec_pretty(titles).map_err(|error| error.to_string())?;
    fs::write(&staging, bytes).map_err(|error| error.to_string())?;
    fs::rename(&staging, path).map_err(|error| error.to_string())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub instructions: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verify_command: Vec<String>,
    /// Rótulo do CLI (`Claude Code`, `Codex CLI`…).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub effort: String,
    /// Conta do Claude (`contas.rs`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<bool>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cwd: String,
    /// Endereço da prévia do site (ex.: `http://localhost:3000`); vazio usa o `index.html` da pasta.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preview_url: String,
}

impl Config {
    pub fn is_empty(&self) -> bool {
        *self == Config::default()
    }
}

pub type Configs = BTreeMap<String, Config>;

pub fn load(path: &Path) -> Configs {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, configs: &Configs) -> Result<(), String> {
    let kept: Configs = configs.iter().filter(|(_, c)| !c.is_empty()).map(|(k, c)| (k.clone(), c.clone())).collect();
    let staging = path.with_extension("tmp");
    fs::write(&staging, serde_json::to_vec_pretty(&kept).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&staging, path).map_err(|e| e.to_string())
}

/// Junta a instrução do agente do Rizoma com a do projeto (as duas valem; a do projeto vem por último).
pub fn merge_instructions(agent: &str, project: &str) -> String {
    match (agent.trim(), project.trim()) {
        ("", "") => String::new(),
        (a, "") => a.to_owned(),
        ("", p) => format!("Instruções do projeto:\n{p}"),
        (a, p) => format!("{a}\n\nInstruções do projeto:\n{p}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_dos_projetos_sao_gravados_pelo_id() {
        let dir = std::env::temp_dir().join(format!("rizoma-nomes-{}-{}", std::process::id(), crate::threads::now_ms()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("projetos-nomes.json");
        let mut titles = load_titles(&path).unwrap();
        assert!(titles.is_empty());
        titles.insert("rizoma".into(), "Estúdio".into());
        save_titles(&path, &titles).unwrap();
        titles.insert("rizoma".into(), "Estúdio novo".into());
        titles.insert("outro".into(), "Outro projeto".into());
        save_titles(&path, &titles).unwrap();
        let reloaded = load_titles(&path).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(reloaded, titles);
    }

    #[test]
    fn grava_e_le_so_os_projetos_com_algo_configurado() {
        let dir = std::env::temp_dir().join(format!("rizoma-projetos-{}-{}", std::process::id(), crate::threads::now_ms()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("projetos-config.json");
        let mut configs = Configs::new();
        configs.insert("padaria".into(), Config { instructions: "Use Tailwind.".into(), verify_command: vec!["npm".into(), "test".into()], mcp: Some(false), ..Default::default() });
        configs.insert("vazio".into(), Config::default());
        save(&path, &configs).unwrap();
        let back = load(&path);
        assert_eq!(back.len(), 1, "projeto sem configuração não é gravado");
        assert_eq!(back["padaria"].verify_command, vec!["npm", "test"]);
        assert_eq!(back["padaria"].mcp, Some(false));
        assert!(load(&dir.join("nao-existe.json")).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn instrucoes_do_agente_e_do_projeto_valem_juntas() {
        assert_eq!(merge_instructions("", ""), "");
        assert_eq!(merge_instructions("Seja breve.", " "), "Seja breve.");
        assert_eq!(merge_instructions("", "Use Tailwind."), "Instruções do projeto:\nUse Tailwind.");
        assert_eq!(merge_instructions("Seja breve.", "Use Tailwind."), "Seja breve.\n\nInstruções do projeto:\nUse Tailwind.");
    }
}
