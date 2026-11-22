//! Modelos e níveis de esforço de cada provedor, lidos das fontes locais de verdade, para o seletor do compositor:
//! - Codex: `~/.codex/models_cache.json` (modelos visíveis, esforços aceitos e o padrão de cada um) e o `model` /
//!   `model_reasoning_effort` de `~/.codex/config.toml`;
//! - Claude Code: o `claude --help` (os apelidos de `--model` e a lista de `--effort`) e o `model` de
//!   `~/.claude/settings.json`;
//! - OpenCode: `opencode-cli models` (um `provedor/modelo` por linha; o CLI não tem flag de esforço);
//! - Hermes: o bloco `model:` de `%LOCALAPPDATA%\hermes\config.yaml` (padrão, provedor e apelidos) e a lista de
//!   `--reasoning` do `hermes chat --help`.
//! Quando uma fonte falta, fica uma lista curta de reserva (`source` diz de onde veio).
//! Também o desenho do esforço em barras (`effort_glyph`, `effort_bar_heights`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `apps/web/src/components/chat/EffortGlyph.tsx` e `EffortGlyph.test.ts` (`resolveEffortGlyph`,
//!   `effortBarHeights`; casos dos testes abaixo);
//! - `apps/web/src/components/chat/ComposerModelEffort.tsx` e `ProviderModelPicker.tsx` (modelo e esforço escolhidos
//!   juntos, por provedor, com o padrão marcado);
//! - `apps/server/src/codexModelOptions.ts` e `claudeModelOptions.ts` (de onde cada provedor tira as opções).

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::Value;

use crate::{local::hidden, sessions::Provider};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelOption {
    /// O valor de `Request::model`.
    pub id: String,
    pub label: String,
    /// Esforços que este modelo aceita (vazio = o provedor não tem esforço por modelo; veja `Catalog::efforts`).
    pub efforts: Vec<String>,
    pub default_effort: Option<String>,
    /// Só Hermes: o valor de `Request::model_provider` para este modelo.
    pub model_provider: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    pub provider: Provider,
    pub models: Vec<ModelOption>,
    /// O modelo que o CLI usa sem `--model` (configuração do usuário), se ela diz.
    pub default_model: Option<String>,
    pub default_effort: Option<String>,
    /// Esforços aceitos pelo provedor (vazio = sem flag de esforço, como no OpenCode).
    pub efforts: Vec<String>,
    /// De onde veio a lista (arquivo ou comando), ou "reserva".
    pub source: String,
}

impl Catalog {
    /// Os esforços do modelo escolhido (os do modelo, ou os do provedor).
    pub fn efforts_for(&self, model: Option<&str>) -> &[String] {
        let id = model.or(self.default_model.as_deref());
        match self.models.iter().find(|m| Some(m.id.as_str()) == id) {
            Some(m) if !m.efforts.is_empty() => &m.efforts,
            _ => &self.efforts,
        }
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Apelido curto do Claude Code para o nome com versão, quando o id não traz a versão.
/// São os nomes de exibição do Claude Code 2.1.283 neste computador (`claude.exe`) e, no Fable,
/// o modelo extra da conta (`claude-fable-5-2`). Um id com versão própria ganha de esta tabela.
const APELIDO_VERSAO: &[(&str, &str)] = &[
    ("fable", "Fable 5.2"),
    ("opus", "Opus 5.5"),
    ("sonnet", "Sonnet 5"),
    ("haiku", "Haiku 4.5"),
];

/// `claude-opus-5-5` vira `Opus 5.5`. `claude-fable-5-2[1m]` vira `Fable 5.2 · 1M`.
/// Um rótulo que já tem versão (ou a descrição `Fable 5.2 — …`) é respeitado.
pub fn versioned_label(id: &str, label: &str) -> String {
    let suffix = if id.contains("[1m]") { " · 1M" } else { "" };
    let clean = id.split('[').next().unwrap_or(id).trim();
    if let Some(head) = description_name(label) {
        return format!("{head}{suffix}");
    }
    if let Some(pretty) = pretty_id(clean) {
        return format!("{pretty}{suffix}");
    }
    if let Some((_, name)) = APELIDO_VERSAO.iter().find(|(alias, _)| clean.eq_ignore_ascii_case(alias)) {
        return format!("{name}{suffix}");
    }
    if label.chars().any(|c| c.is_ascii_digit()) && !label.is_empty() {
        return label.to_owned();
    }
    let base = if label.is_empty() { capitalize(clean) } else { label.to_owned() };
    format!("{base}{suffix}")
}

fn description_name(label: &str) -> Option<String> {
    let head = label.split(['—', '–', '·']).next()?.trim();
    let head = head.split(" - ").next()?.trim();
    if head.chars().any(|c| c.is_ascii_digit()) && head.split_whitespace().count() >= 2 && head.len() < 40 {
        Some(head.to_owned())
    } else {
        None
    }
}

/// `claude-opus-5-5` ou `anthropic/claude-sonnet-5` viram `Opus 5.5` e `Sonnet 5`.
fn pretty_id(id: &str) -> Option<String> {
    let tail = id.rsplit('/').next().unwrap_or(id);
    let tail = tail.strip_prefix("claude-").unwrap_or(tail);
    let (family, rest) = tail.split_once('-')?;
    if !family.chars().all(|c| c.is_ascii_alphabetic()) || family.len() < 3 {
        return None;
    }
    let nums: Vec<&str> = rest.split(['-', '.']).filter(|p| !p.is_empty()).collect();
    if nums.is_empty() || !nums.iter().all(|part| part.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let version = if nums.len() == 1 {
        nums[0].to_owned()
    } else {
        format!("{}.{}", nums[0], nums[1])
    };
    Some(format!("{} {version}", capitalize(family)))
}

/// Nome do esforço em português.
pub fn effort_label(effort: &str) -> String {
    match effort {
        "none" | "off" => "Nenhum".into(),
        "minimal" => "Mínimo".into(),
        "low" => "Baixo".into(),
        "medium" => "Médio".into(),
        "high" => "Alto".into(),
        "xhigh" => "Muito alto".into(),
        "max" => "Máximo".into(),
        "ultra" => "Ultra".into(),
        other => capitalize(other),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Leitura do --help
// ---------------------------------------------------------------------------------------------------------------------

/// O texto de uma opção no `--help`: a linha da flag e as de continuação, juntas.
pub fn help_block(help: &str, flag: &str) -> Option<String> {
    let lines: Vec<&str> = help.lines().collect();
    let start = lines.iter().position(|l| {
        let t = l.trim_start();
        t.starts_with('-') && t.split([' ', ',']).any(|w| w == flag)
    })?;
    let mut out = vec![lines[start].trim()];
    for l in &lines[start + 1..] {
        let t = l.trim_start();
        if t.is_empty() || t.starts_with('-') || !l.starts_with("  ") {
            break;
        }
        out.push(t);
    }
    Some(out.join(" "))
}

/// As escolhas listadas numa opção: `(low, medium, high)`, `choices: "a", "b"` ou `: none, low, or high.`
pub fn choices_in(block: &str) -> Vec<String> {
    let split = |inner: &str| -> Vec<String> {
        let inner = inner.trim().strip_prefix("choices:").unwrap_or(inner);
        inner
            .split(',')
            .flat_map(|p| p.split(" or "))
            .map(|p| p.trim().trim_matches(['"', '\'']).trim())
            .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .map(str::to_string)
            .collect()
    };
    let parens = match (block.find('('), block.rfind(')')) {
        (Some(a), Some(b)) if a < b => split(&block[a + 1..b]),
        _ => Vec::new(),
    };
    if parens.len() >= 2 {
        return parens;
    }
    // `…: none, minimal, low, or ultra. Overrides…` (o `(` de depois é outra frase)
    let colon = block.find(':').map(|a| {
        let rest = &block[a + 1..];
        split(rest.split('.').next().unwrap_or(rest))
    });
    colon.filter(|c| c.len() >= 2).unwrap_or_default()
}

/// Os nomes entre aspas simples de um texto (`'fable', 'opus'`); o apóstrofo de "model's" não conta.
fn quoted_names(block: &str) -> Vec<String> {
    block
        .split('\'')
        .skip(1)
        .step_by(2)
        .filter(|s| s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)))
        .map(str::to_string)
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------------
// Cada provedor
// ---------------------------------------------------------------------------------------------------------------------

const CLAUDE_RESERVA_MODELOS: [&str; 3] = ["fable", "opus", "sonnet"];
const CLAUDE_RESERVA_ESFORCOS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const HERMES_RESERVA_ESFORCOS: [&str; 8] = ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"];
const CODEX_RESERVA_ESFORCOS: [&str; 4] = ["low", "medium", "high", "xhigh"];

/// Codex: `models_cache.json` (só os visíveis, na ordem de prioridade) e `config.toml`.
pub fn codex_from_cache(cache_json: &str, config_toml: Option<&str>) -> Option<Catalog> {
    let v: Value = serde_json::from_str(cache_json).ok()?;
    let list = v.get("models").and_then(Value::as_array).or_else(|| v.as_array())?;
    let mut models: Vec<(i64, ModelOption)> = list
        .iter()
        .filter(|m| m.get("visibility").and_then(Value::as_str).is_none_or(|vis| vis == "list"))
        .filter_map(|m| {
            let id = m.get("slug").and_then(Value::as_str)?.to_string();
            let raw = m.get("display_name").and_then(Value::as_str).unwrap_or(&id);
            let label = versioned_label(&id, raw);
            let efforts = m
                .get("supported_reasoning_levels")
                .and_then(Value::as_array)
                .map(|l| l.iter().filter_map(|e| e.get("effort").and_then(Value::as_str).map(str::to_string)).collect())
                .unwrap_or_default();
            let default_effort = m.get("default_reasoning_level").and_then(Value::as_str).map(str::to_string);
            let priority = m.get("priority").and_then(Value::as_i64).unwrap_or(i64::MAX);
            Some((priority, ModelOption { id, label, efforts, default_effort, model_provider: None }))
        })
        .collect();
    if models.is_empty() {
        return None;
    }
    models.sort_by_key(|(p, _)| *p);
    let (default_model, default_effort) = config_toml.map(codex_config_defaults).unwrap_or_default();
    Some(Catalog {
        provider: Provider::Codex,
        models: models.into_iter().map(|(_, m)| m).collect(),
        default_model,
        default_effort,
        efforts: strings(&CODEX_RESERVA_ESFORCOS),
        source: "~/.codex/models_cache.json".into(),
    })
}

/// `model` e `model_reasoning_effort` do topo do `config.toml` (antes da primeira seção).
fn codex_config_defaults(toml: &str) -> (Option<String>, Option<String>) {
    let mut model = None;
    let mut effort = None;
    for line in toml.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            break;
        }
        let Some((key, value)) = t.split_once('=') else { continue };
        let value = value.trim().trim_matches('"').to_string();
        match key.trim() {
            "model" => model = Some(value),
            "model_reasoning_effort" => effort = Some(value),
            _ => {}
        }
    }
    (model, effort)
}

/// Acrescenta o modelo extra gravado em `~/.claude.json` (`additionalModelOptionsCache`) e usa a
/// descrição com versão (`Fable 5.2 — …`) no apelido da mesma família.
pub fn apply_account_models(catalog: &mut Catalog, claude_json: &str) {
    let Ok(value) = serde_json::from_str::<Value>(claude_json) else {
        return;
    };
    let Some(extra) = value.get("additionalModelOptionsCache") else {
        return;
    };
    let mut rows = Vec::new();
    if let Some(list) = extra.as_array() {
        rows.extend(list.iter());
    } else {
        rows.push(extra);
    }
    for row in rows {
        let Some(id) = row.get("value").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            continue;
        };
        let description = row.get("description").and_then(Value::as_str).unwrap_or("");
        let label = versioned_label(id, description);
        // O apelido (`fable`) fica com o nome que o próprio CLI dá a ele: o modelo extra da conta pode ser outra
        // versão (o cache já trocou de `claude-fable-5-2[1m]` para `claude-fable-5-1[1m]` sozinho em 18/11/2026).
        if !catalog.models.iter().any(|m| m.id == id) {
            catalog.models.insert(
                0,
                ModelOption { id: id.to_owned(), label, efforts: Vec::new(), default_effort: None, model_provider: None },
            );
        }
    }
}

/// Modelos que a conta aceita pelo id completo, mas que o `--help` do CLI ainda não lista como apelido. O Sonnet 5.5
/// (`claude-sonnet-5-5`) responde pelo Claude Code 2.1.283 deste computador: o CLI só avisa `unrecognized_model` no
/// stderr e a API atende (conferido em 18/11/2026, `modelUsage` com `claude-sonnet-5-5` e janela de 200 mil).
const CLAUDE_EXTRAS: &[&str] = &["claude-sonnet-5-5"];

/// Acrescenta os extras logo depois do apelido da mesma família (ou no fim), sem repetir.
fn add_claude_extras(models: &mut Vec<ModelOption>) {
    for id in CLAUDE_EXTRAS {
        if models.iter().any(|m| m.id == *id) {
            continue;
        }
        let option = ModelOption { id: id.to_string(), label: versioned_label(id, ""), efforts: Vec::new(), default_effort: None, model_provider: None };
        let family = id.split('-').nth(1).unwrap_or("");
        match models.iter().position(|m| m.id.eq_ignore_ascii_case(family)) {
            Some(at) => models.insert(at, option),
            None => models.push(option),
        }
    }
}

/// Claude Code: apelidos de `--model` e esforços de `--effort` do `claude --help`; o padrão do `settings.json`.
pub fn claude_from_help(help: &str, settings_json: Option<&str>) -> Catalog {
    let aliases: Vec<String> = help_block(help, "--model")
        .map(|b| quoted_names(&b).into_iter().filter(|n| !n.chars().any(|c| c.is_ascii_digit())).collect())
        .unwrap_or_default();
    let efforts = help_block(help, "--effort").map(|b| choices_in(&b)).unwrap_or_default();
    let from_help = !aliases.is_empty() && !efforts.is_empty();
    let aliases = if aliases.is_empty() { strings(&CLAUDE_RESERVA_MODELOS) } else { aliases };
    let efforts = if efforts.is_empty() { strings(&CLAUDE_RESERVA_ESFORCOS) } else { efforts };
    let settings: Option<Value> = settings_json.and_then(|s| serde_json::from_str(s).ok());
    let setting = |k: &str| settings.as_ref().and_then(|v| v.get(k)).and_then(Value::as_str).map(str::to_string);
    let mut models: Vec<ModelOption> = aliases
        .into_iter()
        .map(|id| {
            let label = versioned_label(&id, "");
            ModelOption { label, id, efforts: Vec::new(), default_effort: None, model_provider: None }
        })
        .collect();
    add_claude_extras(&mut models);
    Catalog {
        provider: Provider::ClaudeCode,
        models,
        default_model: setting("model"),
        default_effort: setting("effortLevel"),
        efforts,
        source: if from_help { "claude --help".into() } else { "reserva".into() },
    }
}

/// OpenCode: a saída de `opencode-cli models`.
pub fn opencode_from_list(stdout: &str) -> Catalog {
    let models: Vec<ModelOption> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.contains('/') && !l.contains(' '))
        .map(|id| ModelOption {
            label: pretty_id(id).unwrap_or_else(|| id.split_once('/').map(|(_, model)| model).unwrap_or(id).to_string()),
            id: id.to_string(),
            efforts: Vec::new(),
            default_effort: None,
            model_provider: None,
        })
        .collect();
    Catalog {
        provider: Provider::OpenCode,
        source: if models.is_empty() { "reserva".into() } else { "opencode-cli models".into() },
        models,
        default_model: None,
        default_effort: None,
        efforts: Vec::new(),
    }
}

/// Hermes: o bloco `model:` do `config.yaml` e os níveis de `--reasoning` do `hermes chat --help`.
pub fn hermes_from(config_yaml: Option<&str>, chat_help: Option<&str>) -> Catalog {
    let mut default_model = None;
    let mut default_provider = None;
    let mut aliases: Vec<(String, String)> = Vec::new();
    if let Some(yaml) = config_yaml {
        let mut in_model = false;
        let mut in_aliases = false;
        for line in yaml.lines() {
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let indent = line.len() - line.trim_start().len();
            let t = line.trim();
            if indent == 0 {
                in_model = t == "model:";
                in_aliases = false;
                continue;
            }
            if !in_model {
                continue;
            }
            let Some((key, value)) = t.split_once(':') else { continue };
            let value = value.trim().trim_matches(['"', '\'']).to_string();
            if indent <= 2 {
                in_aliases = key == "aliases";
                match key {
                    "default" if !value.is_empty() => default_model = Some(value),
                    "provider" if !value.is_empty() => default_provider = Some(value),
                    _ => {}
                }
            } else if in_aliases && !value.is_empty() {
                aliases.push((key.to_string(), value));
            }
        }
    }
    let efforts = chat_help.and_then(|h| help_block(h, "--reasoning")).map(|b| choices_in(&b)).unwrap_or_default();
    let efforts = if efforts.is_empty() { strings(&HERMES_RESERVA_ESFORCOS) } else { efforts };
    let mut models = Vec::new();
    if let Some(id) = &default_model {
        models.push(ModelOption {
            label: versioned_label(id, id),
            id: id.clone(),
            efforts: Vec::new(),
            default_effort: None,
            model_provider: default_provider.clone(),
        });
    }
    for (alias, target) in aliases {
        let pretty = versioned_label(&target, &target);
        let label = if pretty == target { format!("{alias} ({target})") } else { format!("{pretty} ({target})") };
        models.push(ModelOption { label, id: alias, efforts: Vec::new(), default_effort: None, model_provider: None });
    }
    Catalog {
        provider: Provider::Hermes,
        source: if config_yaml.is_some() { "hermes config.yaml".into() } else { "reserva".into() },
        models,
        default_model,
        default_effort: None,
        efforts,
    }
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default()
}

fn run_text(exe: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new(exe);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).env("NO_COLOR", "1");
    let out = hidden(&mut command).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Lê o catálogo do provedor nas fontes locais. Claude, OpenCode e Hermes rodam o CLI (um a dois segundos): chame
/// fora da thread da tela e guarde o resultado.
pub fn load(provider: Provider, exe: &Path) -> Catalog {
    match provider {
        Provider::Codex => {
            let base = std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".codex"));
            let cache = std::fs::read_to_string(base.join("models_cache.json")).ok();
            let config = std::fs::read_to_string(base.join("config.toml")).ok();
            cache.as_deref().and_then(|c| codex_from_cache(c, config.as_deref())).unwrap_or_else(|| {
                let (default_model, default_effort) = config.as_deref().map(codex_config_defaults).unwrap_or_default();
                Catalog {
                    provider,
                    models: default_model
                        .iter()
                        .map(|id| ModelOption { id: id.clone(), label: id.clone(), efforts: Vec::new(), default_effort: None, model_provider: None })
                        .collect(),
                    default_model,
                    default_effort,
                    efforts: strings(&CODEX_RESERVA_ESFORCOS),
                    source: "reserva".into(),
                }
            })
        }
        Provider::ClaudeCode => {
            let help = run_text(exe, &["--help"]).unwrap_or_default();
            let settings = std::fs::read_to_string(home().join(".claude").join("settings.json")).ok();
            let mut catalog = claude_from_help(&help, settings.as_deref());
            if let Some(raw) = std::fs::read_to_string(home().join(".claude.json")).ok() {
                apply_account_models(&mut catalog, &raw);
            }
            catalog
        }
        Provider::OpenCode => opencode_from_list(&run_text(exe, &["models"]).unwrap_or_default()),
        Provider::Hermes => {
            let config = std::env::var_os("LOCALAPPDATA")
                .map(|d| PathBuf::from(d).join("hermes").join("config.yaml"))
                .and_then(|p| std::fs::read_to_string(p).ok());
            let help = run_text(exe, &["chat", "--help"]);
            hermes_from(config.as_deref(), help.as_deref())
        }
        Provider::Grok => catalogo_grok(exe),
    }
}

fn catalogo_grok(exe: &Path) -> Catalog {
    let lido = crate::grok::catalogo(exe);
    let efforts = lido
        .modelos
        .iter()
        .find(|m| Some(m.id.as_str()) == lido.padrao.as_deref())
        .map(|m| m.esforcos.clone())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| strings(&["low", "medium", "high"]));
    Catalog {
        provider: Provider::Grok,
        models: lido
            .modelos
            .iter()
            .map(|m| ModelOption {
                id: m.id.clone(),
                label: if m.nome.is_empty() { m.id.clone() } else { m.nome.clone() },
                efforts: m.esforcos.clone(),
                default_effort: m.esforco_padrao.clone(),
                model_provider: None,
            })
            .collect(),
        default_model: lido.padrao,
        default_effort: lido.esforco_padrao,
        efforts,
        source: lido.fonte,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Esforço em barras (EffortGlyph)
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffortGlyph {
    /// Barras desenhadas.
    pub count: usize,
    /// Barras cheias.
    pub filled: usize,
    /// Nível que é nome e não barra (Máximo, Ultra…): a tela escreve o nome.
    pub special: Option<String>,
    pub label: String,
}

/// Níveis que viram nome em vez de barra: `max` e os que mudam o modo de trabalhar (`ultracode` no t3code; `ultra`,
/// que no Codex delega tarefas, entra pelo mesmo motivo).
const NAMED_LEVELS: [&str; 3] = ["ultracode", "max", "ultra"];
const OFF_LEVELS: [&str; 2] = ["off", "none"];
const MAX_BARS: usize = 7;

/// `resolveEffortGlyph` do t3code: uma barra por nível comum, cheias até o atual; o nível desligado fica sem barra
/// cheia. `None` quando a escala é curta ou longa demais, ou o nível é desconhecido (a tela escreve a palavra).
pub fn effort_glyph(levels: &[String], current: Option<&str>, prompt_injected: &[&str]) -> Option<EffortGlyph> {
    let special = |id: &str| NAMED_LEVELS.contains(&id) || prompt_injected.contains(&id);
    let label_of = |id: &str| effort_label(id);
    let ordinary: Vec<&String> = levels.iter().filter(|l| !special(l)).collect();
    let current = current?;
    if ordinary.len() < 2 || ordinary.len() > MAX_BARS {
        return None;
    }
    let starts_off = OFF_LEVELS.contains(&ordinary[0].as_str());
    let count = if starts_off { ordinary.len() - 1 } else { ordinary.len() };
    if special(current) {
        let label = label_of(current);
        return Some(EffortGlyph { count, filled: count, special: Some(label.clone()), label });
    }
    let index = ordinary.iter().position(|l| l.as_str() == current)?;
    Some(EffortGlyph { count, filled: if starts_off { index } else { index + 1 }, special: None, label: label_of(current) })
}

/// Alturas das barras, subindo em passos inteiros de pixel da metade até `max_bar` (`effortBarHeights`).
pub fn effort_bar_heights(count: usize, max_bar: u32) -> Vec<u32> {
    let step = ((max_bar as f64 / 2.0 / (count.saturating_sub(1).max(1)) as f64).round() as u32).max(1);
    (0..count).map(|i| max_bar.saturating_sub((count - 1 - i) as u32 * step)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Recorte real do `claude --help` (Claude Code 2.1.283).
    const CLAUDE_HELP: &str = "Options:
  --effort <level>                      Effort level for the current session
                                        (low, medium, high, xhigh, max)
  --environment <environment_id>        Create a new cloud session that runs on
  --model <model>                       Model for the current session. Provide
                                        an alias for the latest model (e.g.
                                        'fable', 'opus', or 'sonnet') or a
                                        model's full name (e.g.
                                        'claude-fable-5').
  -n, --name <name>                     Set a display name for this session
  --permission-mode <mode>              Permission mode to use for the session
                                        (choices: \"acceptEdits\", \"auto\",
                                        \"bypassPermissions\", \"manual\",
                                        \"dontAsk\", \"plan\")
";

    // Recorte real do `hermes chat --help` (Hermes Agent 0.22.4).
    const HERMES_HELP: &str = "options:
  -m, --model MODEL     Model to use (e.g., anthropic/claude-sonnet-4)
  --reasoning LEVEL     Reasoning effort for this session: none, minimal, low,
                        medium, high, xhigh, max, or ultra. Overrides
                        agent.reasoning_effort for this run only (same levels
                        as the /reasoning slash command).
  -s, --skills SKILLS   Preload one or more skills for the session (repeat
";

    // Forma real do `config.yaml` do Hermes (bloco `model:`), com nomes trocados.
    const HERMES_YAML: &str = "agent:
  reasoning_effort: medium
model:
  default: gpt-6-luna
  provider: openai-codex
  aliases:
    gemma4: ollama-local/gemma4:26b
    sonnet: openrouter/anthropic/claude-sonnet-5
providers:
  local:
    provider: local
";

    // Forma real de `~/.codex/models_cache.json` (campos usados), com 3 modelos.
    const CODEX_CACHE: &str = r#"{"fetched_at":"2026-11-18T00:00:00Z","models":[
      {"slug":"gpt-6-luna","display_name":"GPT-6-Luna","default_reasoning_level":"medium","visibility":"list","priority":8,
       "supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"},{"effort":"xhigh"},{"effort":"max"}]},
      {"slug":"gpt-reserve","display_name":"GPT-Reserve","visibility":"hide","priority":2,"supported_reasoning_levels":[]},
      {"slug":"gpt-6.1-sol","display_name":"GPT-6.1-Sol","default_reasoning_level":"low","visibility":"list","priority":1,
       "supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"},{"effort":"xhigh"},{"effort":"max"},{"effort":"ultra"}]}
    ]}"#;

    #[test]
    fn codex_le_modelos_visiveis_por_prioridade_e_o_padrao_do_config() {
        let c = codex_from_cache(CODEX_CACHE, Some("model = \"gpt-6-luna\"\nmodel_reasoning_effort = \"high\"\n\n[projects.'x']\nmodel = \"outro\"\n")).unwrap();
        assert_eq!(c.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["gpt-6.1-sol", "gpt-6-luna"]);
        assert_eq!(c.models[0].label, "GPT-6.1-Sol");
        assert_eq!(c.models[0].default_effort.as_deref(), Some("low"));
        assert_eq!(c.models[0].efforts.last().map(String::as_str), Some("ultra"));
        assert_eq!(c.default_model.as_deref(), Some("gpt-6-luna"));
        assert_eq!(c.default_effort.as_deref(), Some("high"));
        assert_eq!(c.efforts_for(None), c.models[1].efforts.as_slice(), "sem escolha, os esforços do modelo padrão");
        assert_eq!(c.efforts_for(Some("gpt-6.1-sol")).len(), 6);
        assert!(codex_from_cache("{}", None).is_none());
        assert!(codex_from_cache("não é json", None).is_none());
    }

    #[test]
    fn claude_le_apelidos_e_esforcos_do_help() {
        let c = claude_from_help(CLAUDE_HELP, Some(r#"{"model":"opus","effortLevel":"high"}"#));
        // v0.0.7: o Sonnet 5.5 entra pelo id completo, antes do apelido `sonnet` (Sonnet 5).
        assert_eq!(c.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["fable", "opus", "claude-sonnet-5-5", "sonnet"]);
        assert_eq!(c.models[0].label, "Fable 5.2");
        assert_eq!(c.models[1].label, "Opus 5.5");
        assert_eq!(c.models[2].label, "Sonnet 5.5");
        assert_eq!(c.models[3].label, "Sonnet 5");
        assert_eq!(c.efforts, strings(&["low", "medium", "high", "xhigh", "max"]));
        assert_eq!((c.default_model.as_deref(), c.default_effort.as_deref()), (Some("opus"), Some("high")));
        assert_eq!(c.source, "claude --help");
        let reserva = claude_from_help("", None);
        assert_eq!(reserva.source, "reserva");
        assert_eq!(reserva.models.len(), 4, "a reserva também tem o Sonnet 5.5");
        assert!(reserva.models.iter().any(|m| m.id == "claude-sonnet-5-5" && m.label == "Sonnet 5.5"));
        assert_eq!(choices_in(&help_block(CLAUDE_HELP, "--permission-mode").unwrap()), strings(&["acceptEdits", "auto", "bypassPermissions", "manual", "dontAsk", "plan"]));
    }

    #[test]
    fn opencode_le_a_lista_do_cli_e_nao_tem_esforco() {
        let c = opencode_from_list("opencode/big-pickle\nopencode/deepseek-v4.1-flash-free\n\nINFO aviso qualquer\n");
        assert_eq!(c.models.iter().map(|m| (m.id.as_str(), m.label.as_str())).collect::<Vec<_>>(), vec![("opencode/big-pickle", "big-pickle"), ("opencode/deepseek-v4.1-flash-free", "deepseek-v4.1-flash-free")]);
        assert!(c.efforts.is_empty());
        assert_eq!(opencode_from_list("").source, "reserva");
    }

    #[test]
    fn hermes_le_padrao_provedor_apelidos_e_niveis_de_raciocinio() {
        let c = hermes_from(Some(HERMES_YAML), Some(HERMES_HELP));
        assert_eq!(c.default_model.as_deref(), Some("gpt-6-luna"));
        assert_eq!(c.models[0].model_provider.as_deref(), Some("openai-codex"));
        assert_eq!(c.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["gpt-6-luna", "gemma4", "sonnet"]);
        assert_eq!(c.models[1].label, "gemma4 (ollama-local/gemma4:26b)");
        assert_eq!(c.efforts, strings(&HERMES_RESERVA_ESFORCOS));
        let sem_nada = hermes_from(None, None);
        assert!(sem_nada.models.is_empty());
        assert_eq!(sem_nada.efforts.len(), 8);
    }

    fn claude_niveis() -> Vec<String> {
        strings(&["low", "medium", "high", "xhigh", "max", "ultracode", "ultrathink"])
    }

    // EffortGlyph.test.ts: "fills bars up to the current level and leaves max and workflow levels off the scale"
    #[test]
    fn barras_cheias_ate_o_nivel_atual_sem_max_e_niveis_de_fluxo() {
        assert_eq!(
            effort_glyph(&claude_niveis(), Some("xhigh"), &["ultrathink"]),
            Some(EffortGlyph { count: 4, filled: 4, special: None, label: "Muito alto".into() })
        );
    }

    // EffortGlyph.test.ts: "names max instead of drawing it" e "names Ultracode and Ultrathink…"
    #[test]
    fn max_e_niveis_de_fluxo_viram_nome() {
        assert_eq!(effort_glyph(&claude_niveis(), Some("max"), &["ultrathink"]).unwrap().special.as_deref(), Some("Máximo"));
        assert_eq!(effort_glyph(&claude_niveis(), Some("ultracode"), &["ultrathink"]).unwrap().special.as_deref(), Some("Ultracode"));
        assert_eq!(effort_glyph(&claude_niveis(), Some("ultrathink"), &["ultrathink"]).unwrap().special.as_deref(), Some("Ultrathink"));
    }

    // EffortGlyph.test.ts: "draws the lowest level as one bar, and an off level as none"
    #[test]
    fn nivel_mais_baixo_e_uma_barra_e_desligado_nenhuma() {
        assert_eq!(effort_glyph(&claude_niveis(), Some("low"), &["ultrathink"]).map(|g| (g.count, g.filled)), Some((4, 1)));
        assert_eq!(effort_glyph(&claude_niveis(), Some("medium"), &["ultrathink"]).map(|g| (g.count, g.filled)), Some((4, 2)));
        assert_eq!(
            effort_glyph(&strings(&["off", "low", "high"]), Some("off"), &[]),
            Some(EffortGlyph { count: 2, filled: 0, special: None, label: "Nenhum".into() })
        );
    }

    // EffortGlyph.test.ts: "falls back to the word when the value is unknown or the scale is too short or long"
    #[test]
    fn sem_barras_quando_o_nivel_e_desconhecido_ou_a_escala_nao_cabe() {
        assert_eq!(effort_glyph(&claude_niveis(), Some("unknown"), &[]), None);
        assert_eq!(effort_glyph(&strings(&["high"]), Some("high"), &[]), None);
        let oito: Vec<String> = (0..8).map(|i| format!("level{i}")).collect();
        assert_eq!(effort_glyph(&oito, Some("level0"), &[]), None);
        assert_eq!(effort_glyph(&claude_niveis(), None, &[]), None);
    }

    // EffortGlyph.test.ts: "rises by one whole-pixel step and ends at full height"
    #[test]
    fn barras_sobem_em_passos_inteiros_ate_a_altura_cheia() {
        for count in 3..=7 {
            let alturas = effort_bar_heights(count, 12);
            assert_eq!(alturas.len(), count);
            assert_eq!(*alturas.last().unwrap(), 12);
            let passos: std::collections::HashSet<i64> = alturas.windows(2).map(|w| w[1] as i64 - w[0] as i64).collect();
            assert_eq!(passos.len(), 1, "{alturas:?}");
            assert!(*passos.iter().next().unwrap() > 0);
        }
    }

    #[test]
    fn nomes_com_versao_em_todos_os_formatos() {
        assert_eq!(versioned_label("claude-opus-5-5", "opus"), "Opus 5.5");
        assert_eq!(versioned_label("claude-fable-5-2[1m]", "Fable"), "Fable 5.2 · 1M");
        assert_eq!(versioned_label("claude-sonnet-5", ""), "Sonnet 5");
        assert_eq!(versioned_label("claude-haiku-4-5", "Haiku"), "Haiku 4.5");
        assert_eq!(versioned_label("opus", ""), "Opus 5.5");
        assert_eq!(versioned_label("gpt-6.1-sol", "GPT-6.1-Sol"), "GPT-6.1-Sol");
        let mut outra = claude_from_help(CLAUDE_HELP, None);
        apply_account_models(&mut outra, r#"{"additionalModelOptionsCache":[{"value":"claude-fable-5-1[1m]","label":"Fable","description":"Fable 5.1 · Most capable"}]}"#);
        assert_eq!(outra.models.iter().find(|m| m.id == "fable").map(|m| m.label.as_str()), Some("Fable 5.2"), "o apelido não herda a versão do extra");
        assert_eq!(outra.models[0].label, "Fable 5.1 · 1M");
        let mut catalog = claude_from_help(CLAUDE_HELP, None);
        apply_account_models(
            &mut catalog,
            r#"{"additionalModelOptionsCache":{"value":"claude-fable-5-2[1m]","label":"Fable","description":"Fable 5.2 — Most capable"}}"#,
        );
        assert_eq!(catalog.models[0].id, "claude-fable-5-2[1m]");
        assert_eq!(catalog.models[0].label, "Fable 5.2 · 1M");
        // Regressão v0.0.7: o apelido repetia "Fable 5.2 · 1M" e o seletor mostrava dois itens iguais.
        assert_eq!(catalog.models.iter().find(|m| m.id == "fable").map(|m| m.label.as_str()), Some("Fable 5.2"));
        let labels: Vec<&str> = catalog.models.iter().map(|m| m.label.as_str()).collect();
        let unique: std::collections::HashSet<&&str> = labels.iter().collect();
        assert_eq!(unique.len(), labels.len(), "rótulos repetidos no seletor: {labels:?}");
    }

    #[test]
    fn nomes_dos_esforcos_em_portugues() {
        assert_eq!(effort_label("xhigh"), "Muito alto");
        assert_eq!(effort_label("minimal"), "Mínimo");
        assert_eq!(effort_label("turbo"), "Turbo");
    }

    #[test]
    #[ignore = "lê as fontes locais deste computador (roda os CLIs)"]
    fn catalogos_reais_deste_computador() {
        let var = |n: &str| PathBuf::from(std::env::var_os(n).unwrap_or_default());
        let codex = std::fs::read_dir(var("LOCALAPPDATA").join("OpenAI/Codex/bin"))
            .ok()
            .and_then(|d| d.filter_map(|e| Some(e.ok()?.path().join("codex.exe"))).find(|p| p.is_file()))
            .unwrap_or_default();
        for (p, exe) in [
            (Provider::Codex, codex),
            (Provider::ClaudeCode, var("APPDATA").join("npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe")),
            (Provider::OpenCode, var("LOCALAPPDATA").join("Programs/@opencodedesktop/resources/opencode-cli.exe")),
            (Provider::Hermes, var("LOCALAPPDATA").join("hermes/bin/hermes.exe")),
        ] {
            let c = load(p, &exe);
            eprintln!(
                "[{p:?}] fonte={} modelos={} ({}) padrão={:?}/{:?} esforços={:?}",
                c.source,
                c.models.len(),
                c.models.iter().take(4).map(|m| m.id.as_str()).collect::<Vec<_>>().join(", "),
                c.default_model,
                c.default_effort,
                c.efforts
            );
            assert_ne!(c.source, "reserva", "{p:?} caiu na reserva");
        }
    }
}
