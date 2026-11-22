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
/// v0.1.3: o escuro passou a ser o padrão.
pub const TEMA_VERSAO: u32 = 1;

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
    /// Aparência: `dark` (padrão desde a v0.1.3), `light` ou `system`.
    pub theme: String,
    /// Versão da migração do tema. Arquivo sem o campo (gravado antes da v0.1.3) tem o `light` do padrão antigo:
    /// `normalized` troca uma vez para escuro e marca 1; o que a pessoa escolher depois disso vale.
    #[serde(default)]
    pub theme_version: u32,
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
    /// Modelo de voz escolhido nas Configurações (id do catálogo de `t3::voz_modelos`); vazio = o melhor já baixado.
    pub voice_model: String,
    /// Idioma do ditado (`pt`, `en`, `es`…); vazio = o Whisper detecta.
    pub voice_language: String,
    /// v0.1.4: os servidores MCP do usuário entram em cada turno do Claude (também nas contas extras). Desligar é o
    /// modo enxuto. Arquivo antigo sem o campo fica ligado.
    pub mcp: bool,
    /// v0.1.5: a abertura animada ao abrir o app (Configurações › Aparência). Arquivo antigo sem o campo fica ligado.
    pub abertura: bool,
    /// v0.1.6: Configurações › Aparência › "Reduzir movimento": tudo vai direto ao estado final (`desktop/movimento`).
    /// Arquivo antigo sem o campo fica desligado (com movimento).
    pub reduzir_movimento: bool,
}

impl Default for Padroes {
    fn default() -> Self {
        Self { mode: "create".into(), access: "full".into(), effort: "medium".into(), account: String::new(), models: BTreeMap::new(), theme: crate::tema::PADRAO.into(), theme_version: TEMA_VERSAO, prices: BTreeMap::new(), hidden_models: Vec::new(), notify: Default::default(), exe_paths: BTreeMap::new(), default_target: String::new(), voice_model: String::new(), voice_language: "pt".into(), mcp: true, abertura: true, reduzir_movimento: false }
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
        if self.theme_version < TEMA_VERSAO {
            // Migração única: o `light` de um arquivo antigo era o padrão de então, não uma escolha.
            if self.theme == "light" {
                self.theme = crate::tema::PADRAO.to_owned();
            }
            self.theme_version = TEMA_VERSAO;
        }
        self.voice_language = self.voice_language.trim().to_owned();
        self.voice_model = self.voice_model.trim().to_owned();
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

/// Ao trocar de agente, o modelo atual só permanece se esse CLI o lista. Senão cai no último modelo
/// deste CLI, no padrão que ele declara, ou no primeiro da lista.
pub fn modelo_ao_trocar_de_agente(atual: &str, saved: Option<&str>, cli_default: Option<&str>, available: &[String]) -> Option<String> {
    if !atual.is_empty() && available.iter().any(|id| id == atual) {
        return Some(atual.to_owned());
    }
    model_for(saved, cli_default, available)
}

/// O modelo concreto de uma conversa nova: o último escolhido neste CLI, senão o padrão que o CLI declara,
/// senão o primeiro da lista. `None` só quando o CLI não lista modelo nenhum.
pub fn model_for(saved: Option<&str>, cli_default: Option<&str>, available: &[String]) -> Option<String> {
    let known = |id: &str| !id.is_empty() && available.iter().any(|m| m == id);
    // Lista vazia não devolve o id salvo: ele pode ser de outro CLI (GPT 6.2 gravado na chave do Claude
    // enquanto o catálogo ainda não chegou) e o seletor mostrava esse nome.
    saved.filter(|id| known(id)).or(cli_default.filter(|id| known(id))).map(str::to_owned).or_else(|| available.first().cloned())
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
        // Bug: trocar de Codex (GPT 6.2) para Claude deixava o GPT 6.2 no seletor.
        let claude = ["claude-opus-5-5".into(), "claude-sonnet-5-5".into()];
        assert_eq!(
            modelo_ao_trocar_de_agente("gpt-6.2", None, Some("claude-sonnet-5-5"), &claude).as_deref(),
            Some("claude-sonnet-5-5")
        );
        assert_eq!(
            modelo_ao_trocar_de_agente("claude-opus-5-5", None, Some("claude-sonnet-5-5"), &claude).as_deref(),
            Some("claude-opus-5-5")
        );
        // Catálogo vazio, ou GPT gravado na chave deste CLI: não devolver GPT 6.2.
        assert_eq!(modelo_ao_trocar_de_agente("", Some("gpt-6.2"), Some("gpt-6.2"), &[]), None);
        assert_eq!(
            modelo_ao_trocar_de_agente("", Some("gpt-6.2"), Some("gpt-6.2"), &claude).as_deref(),
            Some("claude-opus-5-5")
        );
    }

    #[test]
    fn esforco_medio_quando_o_modelo_aceita() {
        let e = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(effort_for("medium", &e(&["low", "medium", "high"])), "medium");
        assert_eq!(effort_for("xhigh", &e(&["low", "medium", "high"])), "medium");
        assert_eq!(effort_for("medium", &e(&["low", "high"])), "low");
        assert_eq!(effort_for("medium", &[]), "");
    }

    // v0.1.3: escuro passou a ser o padrão (mudança de propósito); quem tinha o claro do padrão antigo migra uma vez.
    #[test]
    fn instalacao_nova_e_valor_invalido_comecam_no_escuro() {
        let dir = std::env::temp_dir().join(format!("rizoma-padroes-tema-novo-{}", std::process::id()));
        assert_eq!(load(&dir.join("padroes.json")).theme, "dark");
        let p: Padroes = serde_json::from_str(r#"{"theme":"roxo","theme_version":1}"#).unwrap();
        assert_eq!(p.normalized().theme, "dark");
        let p: Padroes = serde_json::from_str(r#"{"mode":"plan"}"#).unwrap();
        assert_eq!(p.normalized().theme, "dark", "arquivo sem tema");
    }

    #[test]
    fn claro_gravado_pelo_padrao_antigo_migra_uma_vez_e_a_escolha_depois_vale() {
        let dir = std::env::temp_dir().join(format!("rizoma-padroes-migra-{}", std::process::id()));
        let path = dir.join("padroes.json");
        std::fs::create_dir_all(&dir).unwrap();
        // Arquivo da v0.1.2: sem `theme_version`, com o `light` que era o padrão.
        std::fs::write(&path, r#"{"mode":"plan","theme":"light"}"#).unwrap();
        let p = load(&path);
        assert_eq!((p.theme.as_str(), p.theme_version, p.mode.as_str()), ("dark", TEMA_VERSAO, "plan"));
        // A pessoa escolhe Claro depois da migração: grava com a versão nova e continua claro ao reabrir.
        let mut p = p;
        p.theme = "light".into();
        save(&path, &p).unwrap();
        assert_eq!(load(&path).theme, "light", "a escolha feita depois da migração é respeitada");
        // Quem tinha escolhido Sistema na versão antiga continua com o que escolheu.
        std::fs::write(&path, r#"{"theme":"system"}"#).unwrap();
        assert_eq!(load(&path).theme, "system");
        let _ = std::fs::remove_dir_all(dir);
    }

    // Pedido do Bernardo (v0.1.4): os MCP do Claude entram sozinhos; antes o padrão era o modo enxuto (sem MCP).
    #[test]
    fn mcp_do_usuario_vem_ligado_por_padrao() {
        assert!(Padroes::default().mcp);
        let antigo: Padroes = serde_json::from_str(r#"{"mode":"plan"}"#).unwrap();
        assert!(antigo.normalized().mcp, "arquivo gravado antes da v0.1.4 liga os MCP");
        let escolhido: Padroes = serde_json::from_str(r#"{"mcp":false}"#).unwrap();
        assert!(!escolhido.normalized().mcp, "quem desligar depois continua desligado");
    }

    #[test]
    fn idioma_do_ditado_comeca_em_portugues() {
        let p = Padroes::default();
        assert_eq!((p.voice_language.as_str(), p.voice_model.as_str()), ("pt", ""));
        let p: Padroes = serde_json::from_str(r#"{"voice_model":" small ","voice_language":""}"#).unwrap();
        let p = p.normalized();
        assert_eq!((p.voice_model.as_str(), p.voice_language.as_str()), ("small", ""), "vazio = detectar o idioma");
    }
}
