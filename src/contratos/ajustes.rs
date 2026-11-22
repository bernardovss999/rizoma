//! Ajustes do servidor e do cliente. Espelha os comportamentos testados de
//! `packages/contracts/src/settings.ts`.
//!
//! Instalação antiga continua com a limpeza desligada. Tema não entra no patch do cliente.
//! Chave de override que um servidor mais novo gravou volta quando o cliente edita a ficha.
//! Host Expo fica fora da lista SSH, para um leitor antigo não recusar o arquivo.

use serde_json::{Map, Value};

use super::segredo::{environment_to_memory, environment_to_wire};

const DISABLED_DRIVERS: &[&str] = &[
    "cursor", "grok", "fx", "kiro", "muse", "pi", "opencode", "antigravity",
];
const KEEP_WHEN: &[&str] = &["any-local-files", "uncommitted-changes", "tracked-changes"];
const IDLE: &[&str] = &["onReturn", "beforeCacheExpires", "off"];
const THREAD_ENV: &[&str] = &["local", "worktree"];
const MACHINES: &[&str] = &[
    "server", "cloud", "linux", "desktop", "laptop", "mac-mini", "mac-studio",
];
const WRITING_MODES: &[&str] = &["repo_conventions", "conventional_commits", "custom"];
const THEME_KEYS: &[&str] = &[
    "defaultTheme",
    "defaultThemeSetAt",
    "defaultAppearance",
    "defaultAppearanceSetAt",
];

pub const PROJECT_SCOPED_SERVER_SETTING_KEYS: &[&str] = &[
    "worktreeCleanup",
    "defaultModelSelection",
    "defaultRuntimeMode",
    "defaultThreadEnvMode",
    "newWorktreesStartFromOrigin",
    "worktreeSubmodules",
    "defaultAutoPull",
    "defaultProjectScripts",
    "enableAgentBrowserAccess",
    "enableAgentDeviceAccess",
    "textGenerationModelSelection",
    "threadTitleInstructions",
    "sourceControlWriterModelSelection",
    "reviewGuideModelSelection",
    "reviewGuideInstructions",
    "sourceControlWritingStyle",
    "removeAgentCreditsOnMerge",
    "branchNamingMode",
    "branchNamePrefix",
    "branchNameInstructions",
    "pullRequestMergeMethod",
    "sidebarAutoSettleOnMerge",
    "sidebarAutoSettleAfterDays",
    "sidebarAutoSettleKeepPullRequests",
    "continueThreadsAfterServerUpdate",
    "responseStreamingMode",
    "speechProjectCustomWords",
];

fn object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>, String> {
    value.as_object().ok_or_else(|| format!("{label} não é objeto"))
}

fn slug_ok(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && value.chars().count() <= 64
        && value.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn host_id_ok(value: &str) -> bool {
    let value = value.trim();
    value != "local" && value.chars().count() <= 128 && slug_ok(value)
}

fn days(value: &Value, min: i64) -> Result<Value, String> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let number = value.as_i64().ok_or("prazo de limpeza inválido")?;
    if number < min || number > 3650 {
        return Err("prazo de limpeza fora da faixa".into());
    }
    Ok(Value::Number(number.into()))
}

fn keep_when(value: &Value) -> Result<String, String> {
    let text = value.as_str().ok_or("worktreeKeepWhen inválido")?;
    if KEEP_WHEN.contains(&text) {
        Ok(text.to_owned())
    } else {
        Err("worktreeKeepWhen desconhecido".into())
    }
}

fn storage_defaults() -> Value {
    serde_json::json!({
        "worktreeAfterDays": null,
        "worktreeSettledAfterDays": null,
        "worktreeOnMerge": false,
        "worktreeOnDelete": false,
        "worktreeUnchanged": false,
        "worktreeKeepWhen": "uncommitted-changes",
        "browserArtifactsAfterDays": null,
        "logsAfterDays": null
    })
}

fn bool_field(object: &Map<String, Value>, key: &str) -> Result<bool, String> {
    object.get(key).and_then(Value::as_bool).ok_or_else(|| format!("{key} ausente"))
}

fn decode_rules(value: &Value, partial: bool) -> Result<Value, String> {
    let rules = object(value, "regras")?;
    if partial {
        let mut out = Map::new();
        if let Some(flag) = rules.get("worktreeKeepWhen") {
            out.insert("worktreeKeepWhen".into(), Value::String(keep_when(flag)?));
        }
        if let Some(day) = rules.get("worktreeAfterDays") {
            out.insert("worktreeAfterDays".into(), days(day, 1)?);
        }
        if let Some(day) = rules.get("worktreeSettledAfterDays") {
            out.insert("worktreeSettledAfterDays".into(), days(day, 0)?);
        }
        for key in ["worktreeOnMerge", "worktreeOnDelete", "worktreeUnchanged"] {
            if let Some(flag) = rules.get(key) {
                out.insert(key.into(), Value::Bool(flag.as_bool().ok_or(format!("{key} inválido"))?));
            }
        }
        return Ok(Value::Object(out));
    }
    let mut out = Map::new();
    out.insert(
        "worktreeKeepWhen".into(),
        Value::String(match rules.get("worktreeKeepWhen") {
            Some(value) => keep_when(value)?,
            None => "uncommitted-changes".into(),
        }),
    );
    out.insert(
        "worktreeAfterDays".into(),
        days(rules.get("worktreeAfterDays").ok_or("worktreeAfterDays ausente")?, 1)?,
    );
    out.insert(
        "worktreeSettledAfterDays".into(),
        days(rules.get("worktreeSettledAfterDays").unwrap_or(&Value::Null), 0)?,
    );
    for key in ["worktreeOnMerge", "worktreeOnDelete", "worktreeUnchanged"] {
        out.insert(key.into(), Value::Bool(bool_field(rules, key)?));
    }
    Ok(Value::Object(out))
}

fn decode_worktree_cleanup(value: &Value, partial: bool) -> Result<Value, String> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let object = object(value, "worktreeCleanup")?;
    match object.get("mode").and_then(Value::as_str) {
        Some("off") => Ok(serde_json::json!({ "mode": "off" })),
        Some("custom") => {
            let rules = object.get("rules").ok_or("rules ausente")?;
            Ok(serde_json::json!({ "mode": "custom", "rules": decode_rules(rules, partial)? }))
        }
        _ => Err("modo de limpeza inválido".into()),
    }
}

fn decode_storage_patch(value: &Value) -> Result<Value, String> {
    let rules = object(value, "storageCleanup")?;
    decode_rules(&Value::Object(rules.clone()), true)
}

fn writing_style_from_legacy(text: &str) -> Value {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        serde_json::json!({
            "mode": "repo_conventions",
            "customInstructions": "",
            "followChangeRequestTemplates": true
        })
    } else {
        serde_json::json!({
            "mode": "custom",
            "customInstructions": trimmed,
            "followChangeRequestTemplates": true
        })
    }
}

fn decode_writing_style(value: &Value, allow_legacy: bool) -> Result<Value, String> {
    if let Some(text) = value.as_str() {
        if allow_legacy {
            return Ok(writing_style_from_legacy(text));
        }
        return Err("estilo de escrita legado não entra no patch".into());
    }
    let object = object(value, "sourceControlWritingStyle")?;
    let mode = object.get("mode").and_then(Value::as_str).unwrap_or("repo_conventions");
    if !WRITING_MODES.contains(&mode) {
        return Err("modo de escrita inválido".into());
    }
    let instructions = object.get("customInstructions").and_then(Value::as_str).unwrap_or("").trim();
    let follow = object.get("followChangeRequestTemplates").and_then(Value::as_bool).unwrap_or(true);
    Ok(serde_json::json!({
        "mode": mode,
        "customInstructions": instructions,
        "followChangeRequestTemplates": follow
    }))
}

fn ssh_target_ok(value: &str) -> bool {
    let value = value.trim();
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if !first.is_whitespace() && first != '-' => {
            value.chars().all(|c| !c.is_whitespace())
        }
        _ => false,
    }
}

fn decode_ssh_host(value: &Value) -> Result<Value, String> {
    let host = object(value, "host")?;
    if let Some(kind) = host.get("kind").and_then(Value::as_str) {
        if kind != "ssh" {
            return Err("deviceHosts só aceita SSH".into());
        }
    }
    let id = host.get("id").and_then(Value::as_str).unwrap_or("").trim();
    if !host_id_ok(id) {
        return Err("id de host inválido".into());
    }
    let label = host.get("label").and_then(Value::as_str).unwrap_or("").trim();
    if label.is_empty() {
        return Err("rótulo de host ausente".into());
    }
    let target = host.get("target").and_then(Value::as_str).unwrap_or("").trim();
    if !ssh_target_ok(target) {
        return Err("alvo SSH inválido".into());
    }
    let mut out = serde_json::json!({
        "kind": "ssh",
        "id": id,
        "label": label,
        "target": target
    });
    if let Some(port) = host.get("port") {
        let port = port.as_u64().ok_or("porta inválida")?;
        if !(1..=65535).contains(&port) {
            return Err("porta inválida".into());
        }
        out["port"] = Value::Number(port.into());
    }
    if let Some(identity) = host.get("identityFile").and_then(Value::as_str) {
        if !identity.trim().is_empty() {
            out["identityFile"] = Value::String(identity.trim().to_owned());
        }
    }
    Ok(out)
}

fn decode_eas_host(value: &Value) -> Result<Value, String> {
    let host = object(value, "host Expo")?;
    if host.get("kind").and_then(Value::as_str) != Some("eas") {
        return Err("host Expo sem kind".into());
    }
    let id = host.get("id").and_then(Value::as_str).unwrap_or("").trim();
    if !host_id_ok(id) {
        return Err("id de host Expo inválido".into());
    }
    let mut kept = value.clone();
    kept["id"] = Value::String(id.to_owned());
    kept["kind"] = Value::String("eas".into());
    Ok(kept)
}

fn unique_ids(hosts: &[Value]) -> Result<(), String> {
    let mut seen = Vec::new();
    for host in hosts {
        let id = host.get("id").and_then(Value::as_str).unwrap_or("");
        if seen.iter().any(|existing: &String| existing == id) {
            return Err("id de host repetido".into());
        }
        seen.push(id.to_owned());
    }
    Ok(())
}

fn filter_model(value: &Value) -> Option<Value> {
    let object = value.as_object()?;
    let selector = |item: &Value| -> Option<Value> {
        let entry = item.as_object()?;
        let model = entry.get("model")?.as_str()?.trim();
        if model.is_empty() {
            return None;
        }
        let mut out = Map::new();
        if let Some(provider) = entry.get("provider").and_then(Value::as_str) {
            let provider = provider.trim();
            if provider.is_empty() {
                return None;
            }
            out.insert("provider".into(), Value::String(provider.to_owned()));
        }
        out.insert("model".into(), Value::String(model.to_owned()));
        Some(Value::Object(out))
    };
    let mut out = Map::new();
    for key in ["include", "exclude"] {
        if let Some(list) = object.get(key) {
            let items = list.as_array()?;
            let decoded: Option<Vec<Value>> = items.iter().map(selector).collect();
            out.insert(key.into(), Value::Array(decoded?));
        }
    }
    Some(Value::Object(out))
}

fn price_ok(value: &Value) -> bool {
    let Some(price) = value.as_object() else { return false };
    let finite = |key: &str| {
        price.get(key).and_then(Value::as_f64).is_some_and(|number| number.is_finite() && number >= 0.0)
    };
    finite("inputCostPerMillionTokens") && finite("outputCostPerMillionTokens")
}

fn secret_label_ok(value: &str, max: Option<usize>) -> bool {
    let value = value.trim();
    !value.is_empty() && max.is_none_or(|max| value.chars().count() <= max)
}

fn decode_secret_providers(value: &Value, write: bool) -> Result<Value, String> {
    let map = object(value, "secretProviders")?;
    let mut out = Map::new();
    for (id, entry) in map {
        if !slug_ok(id) {
            return Err("id de cofre inválido".into());
        }
        if entry.is_null() {
            if !write {
                return Err("snapshot não apaga cofre com null".into());
            }
            out.insert(id.clone(), Value::Null);
            continue;
        }
        let config = object(entry, "cofre")?;
        let kind = config.get("kind").and_then(Value::as_str).unwrap_or("");
        let label = config.get("label").and_then(Value::as_str).unwrap_or("");
        if !slug_ok(kind) || !secret_label_ok(label, write.then_some(64)) {
            return Err("cofre inválido".into());
        }
        out.insert(id.clone(), entry.clone());
    }
    Ok(Value::Object(out))
}

fn decode_instances(value: &Value) -> Result<Value, String> {
    let map = object(value, "providerInstances")?;
    let mut out = Map::new();
    for (id, instance) in map {
        let mut kept = instance.clone();
        if let Some(environment) = instance.get("environment").and_then(Value::as_array) {
            let memory = environment_to_memory(environment)?;
            kept["environment"] = Value::Array(memory);
        }
        out.insert(id.clone(), kept);
    }
    Ok(Value::Object(out))
}

fn decode_project_entry(value: &Value, snapshot: bool) -> Result<Value, String> {
    let entry = object(value, "override")?;
    let mut out = Map::new();
    for (key, field) in entry {
        if key == "worktreeCleanup" {
            out.insert(key.clone(), decode_worktree_cleanup(field, !snapshot)?);
        } else if key == "sourceControlWritingStyle" {
            out.insert(key.clone(), decode_writing_style(field, snapshot)?);
        } else {
            out.insert(key.clone(), field.clone());
        }
    }
    Ok(Value::Object(out))
}

fn decode_project_overrides(value: &Value, snapshot: bool) -> Result<Value, String> {
    let map = object(value, "projectSettingsOverrides")?;
    let mut out = Map::new();
    for (id, entry) in map {
        out.insert(id.clone(), decode_project_entry(entry, snapshot)?);
    }
    Ok(Value::Object(out))
}

fn insert_some(out: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(value) = value {
        out.insert(key.to_owned(), value);
    }
}

pub fn decode_server_settings(value: &Value) -> Result<Value, String> {
    let input = object(value, "ajustes")?;
    let mut out = Map::new();
    let cleanup = match input.get("worktreeCleanup") {
        Some(value) => decode_worktree_cleanup(value, false)?,
        None => Value::Null,
    };
    out.insert("worktreeCleanup".into(), cleanup);
    let storage = if let Some(value) = input.get("storageCleanup") {
        let mut defaults = storage_defaults();
        let patch = decode_storage_patch(value)?;
        if let (Some(base), Some(patch)) = (defaults.as_object_mut(), patch.as_object()) {
            for (key, field) in patch {
                base.insert(key.clone(), field.clone());
            }
        }
        defaults
    } else {
        storage_defaults()
    };
    out.insert("storageCleanup".into(), storage);
    let tags = input.get("hiddenThreadTags").and_then(Value::as_array).map(|items| {
        Value::Array(items.iter().filter(|item| item.is_string()).cloned().collect())
    });
    out.insert("hiddenThreadTags".into(), tags.unwrap_or_else(|| Value::Array(Vec::new())));
    out.insert(
        "hideTaggedThreads".into(),
        Value::Bool(input.get("hideTaggedThreads").and_then(Value::as_bool).unwrap_or(false)),
    );
    let icon = input.get("environmentIcon").and_then(Value::as_str).filter(|kind| MACHINES.contains(kind));
    out.insert("environmentIcon".into(), icon.map(|kind| Value::String(kind.to_owned())).unwrap_or(Value::Null));
    let env_mode = input
        .get("defaultThreadEnvMode")
        .and_then(Value::as_str)
        .filter(|mode| THREAD_ENV.contains(mode));
    out.insert(
        "defaultThreadEnvMode".into(),
        env_mode.map(|mode| Value::String(mode.to_owned())).unwrap_or(Value::Null),
    );
    out.insert(
        "favorites".into(),
        input.get("favorites").cloned().unwrap_or(Value::Null),
    );
    out.insert(
        "providerModelPreferences".into(),
        input.get("providerModelPreferences").cloned().unwrap_or(Value::Null),
    );
    if let Some(compact) = input.get("compactIdleThreads") {
        out.insert("compactIdleThreads".into(), compact.clone());
    } else {
        out.insert("compactIdleThreads".into(), Value::Bool(false));
    }
    if let Some(mode) = input.get("idleCompaction") {
        out.insert("idleCompaction".into(), mode.clone());
    }
    out.insert(
        "speechProjectCustomWords".into(),
        input.get("speechProjectCustomWords").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
    );
    if let Some(dir) = input.get("worktreesDirectory").and_then(Value::as_str) {
        out.insert("worktreesDirectory".into(), Value::String(dir.to_owned()));
    }
    if let Some(providers) = input.get("secretProviders") {
        out.insert("secretProviders".into(), decode_secret_providers(providers, false)?);
    }
    if let Some(instances) = input.get("providerInstances") {
        out.insert("providerInstances".into(), decode_instances(instances)?);
    } else {
        out.insert("providerInstances".into(), Value::Object(Map::new()));
    }
    if let Some(overrides) = input.get("projectSettingsOverrides") {
        out.insert("projectSettingsOverrides".into(), decode_project_overrides(overrides, true)?);
    } else {
        out.insert("projectSettingsOverrides".into(), Value::Object(Map::new()));
    }
    if let Some(style) = input.get("sourceControlWritingStyle") {
        out.insert("sourceControlWritingStyle".into(), decode_writing_style(style, true)?);
    }
    if let Some(filter) = input.get("usageModelFilter") {
        if let Some(decoded) = filter_model(filter) {
            out.insert("usageModelFilter".into(), decoded);
        }
    }
    if let Some(aliases) = input.get("usageModelAliases") {
        out.insert("usageModelAliases".into(), aliases.clone());
    }
    if let Some(hosts) = input.get("deviceHosts") {
        let list = hosts.as_array().ok_or("deviceHosts não é lista")?;
        let decoded: Result<Vec<Value>, String> = list.iter().map(decode_ssh_host).collect();
        let decoded = decoded?;
        unique_ids(&decoded)?;
        out.insert("deviceHosts".into(), Value::Array(decoded));
    } else {
        out.insert("deviceHosts".into(), Value::Array(Vec::new()));
    }
    if let Some(hosts) = input.get("easDeviceHosts") {
        let list = hosts.as_array().ok_or("easDeviceHosts não é lista")?;
        let decoded: Result<Vec<Value>, String> = list.iter().map(decode_eas_host).collect();
        let decoded = decoded?;
        unique_ids(&decoded)?;
        out.insert("easDeviceHosts".into(), Value::Array(decoded));
    } else {
        out.insert("easDeviceHosts".into(), Value::Array(Vec::new()));
    }
    Ok(Value::Object(out))
}

pub fn encode_server_settings(settings: &Value) -> Result<Value, String> {
    let mut out = settings.clone();
    if out.get("defaultThreadEnvMode").is_some_and(Value::is_null) {
        if let Some(object) = out.as_object_mut() {
            object.remove("defaultThreadEnvMode");
        }
    }
    if let Some(instances) = out.get("providerInstances").and_then(Value::as_object).cloned() {
        let mut encoded = Map::new();
        for (id, instance) in instances {
            let mut kept = instance;
            if let Some(environment) = kept.get("environment").and_then(Value::as_array) {
                kept["environment"] = Value::Array(environment_to_wire(environment)?);
            }
            encoded.insert(id, kept);
        }
        out["providerInstances"] = Value::Object(encoded);
    }
    Ok(out)
}

pub fn decode_server_settings_patch(value: &Value) -> Result<Value, String> {
    let input = object(value, "patch")?;
    let mut out = Map::new();
    if let Some(flag) = input.get("newWorktreesStartFromOrigin") {
        out.insert(
            "newWorktreesStartFromOrigin".into(),
            Value::Bool(flag.as_bool().ok_or("newWorktreesStartFromOrigin inválido")?),
        );
    }
    insert_some(
        &mut out,
        "worktreeCleanup",
        input.get("worktreeCleanup").map(|value| decode_worktree_cleanup(value, true)).transpose()?,
    );
    insert_some(
        &mut out,
        "storageCleanup",
        input.get("storageCleanup").map(decode_storage_patch).transpose()?,
    );
    insert_some(
        &mut out,
        "secretProviders",
        input.get("secretProviders").map(|value| decode_secret_providers(value, true)).transpose()?,
    );
    if let Some(mode) = input.get("defaultThreadEnvMode") {
        if mode.is_null() {
            out.insert("defaultThreadEnvMode".into(), Value::Null);
        } else {
            let mode = mode.as_str().ok_or("defaultThreadEnvMode inválido")?;
            if !THREAD_ENV.contains(&mode) {
                return Err("defaultThreadEnvMode inválido".into());
            }
            out.insert("defaultThreadEnvMode".into(), Value::String(mode.to_owned()));
        }
    }
    insert_some(
        &mut out,
        "sourceControlWritingStyle",
        input.get("sourceControlWritingStyle").map(|value| decode_writing_style(value, false)).transpose()?,
    );
    if let Some(prices) = input.get("usagePriceOverrides") {
        let map = object(prices, "preços")?;
        for (id, price) in map {
            if id.trim().is_empty() || !price_ok(price) {
                return Err("preço de modelo inválido".into());
            }
        }
        out.insert("usagePriceOverrides".into(), prices.clone());
    }
    for key in ["favorites", "providerModelPreferences"] {
        if let Some(field) = input.get(key) {
            out.insert(key.into(), field.clone());
        }
    }
    insert_some(
        &mut out,
        "projectSettingsOverrides",
        input
            .get("projectSettingsOverrides")
            .map(|value| decode_project_overrides(value, false))
            .transpose()?,
    );
    Ok(Value::Object(out))
}

pub fn encode_server_settings_patch(patch: &Value) -> Result<Value, String> {
    decode_server_settings_patch(patch)
}

pub fn decode_client_server_settings_patch(value: &Value) -> Result<Value, String> {
    let input = object(value, "patch")?;
    let mut stripped = Map::new();
    for (key, field) in input {
        if !THEME_KEYS.contains(&key.as_str()) {
            stripped.insert(key.clone(), field.clone());
        }
    }
    decode_server_settings_patch(&Value::Object(stripped))
}

fn confirm_quit(value: Option<&Value>) -> Result<String, String> {
    match value {
        None => Ok("hold".into()),
        Some(Value::Bool(true)) => Ok("hold".into()),
        Some(Value::Bool(false)) => Ok("direct".into()),
        Some(Value::String(mode)) if matches!(mode.as_str(), "direct" | "hold" | "double-click") => {
            Ok(mode.clone())
        }
        _ => Err("confirmQuit inválido".into()),
    }
}

pub fn decode_client_settings(value: &Value) -> Result<Value, String> {
    let input = object(value, "ajustes do cliente")?;
    if let Some(word) = input.get("speechCorrectionWord").and_then(Value::as_str) {
        if word.chars().count() > 50 {
            return Err("deixa de correção passa de 50 caracteres".into());
        }
    }
    Ok(serde_json::json!({
        "confirmTerminalClose": input.get("confirmTerminalClose").and_then(Value::as_bool).unwrap_or(true),
        "notificationMode": input.get("notificationMode").and_then(Value::as_str).unwrap_or("off"),
        "inAppNotificationsEnabled": input.get("inAppNotificationsEnabled").and_then(Value::as_bool).unwrap_or(false),
        "confirmQuit": confirm_quit(input.get("confirmQuit"))?,
        "speechSilenceFiltering": input.get("speechSilenceFiltering").and_then(Value::as_bool).unwrap_or(true),
        "speechStreaming": input.get("speechStreaming").and_then(Value::as_bool).unwrap_or(true),
        "speechCorrectionWord": input.get("speechCorrectionWord").and_then(Value::as_str).unwrap_or("")
    }))
}

pub fn encode_client_settings(settings: &Value) -> Value {
    settings.clone()
}

pub fn decode_client_settings_patch(value: &Value) -> Result<Value, String> {
    let input = object(value, "patch do cliente")?;
    if let Some(word) = input.get("speechCorrectionWord").and_then(Value::as_str) {
        if word.chars().count() > 50 {
            return Err("deixa de correção passa de 50 caracteres".into());
        }
    }
    let known = [
        "notificationMode",
        "inAppNotificationsEnabled",
        "confirmTerminalClose",
        "speechSilenceFiltering",
        "speechStreaming",
        "speechCorrectionWord",
        "confirmQuit",
    ];
    let mut out = Map::new();
    for key in known {
        if let Some(field) = input.get(key) {
            if key == "confirmQuit" {
                out.insert(key.into(), Value::String(confirm_quit(Some(field))?));
            } else {
                out.insert(key.into(), field.clone());
            }
        }
    }
    Ok(Value::Object(out))
}

pub fn decode_claude_settings(value: &Value) -> Result<Value, String> {
    let input = object(value, "ajustes do Claude")?;
    let models = input.get("customModels").and_then(Value::as_array).cloned().unwrap_or_default();
    for model in &models {
        if model.is_string() {
            continue;
        }
        let entry = object(model, "modelo")?;
        if entry.get("slug").and_then(Value::as_str).is_none_or(|slug| slug.trim().is_empty()) {
            return Err("slug de modelo ausente".into());
        }
    }
    Ok(serde_json::json!({ "customModels": models }))
}

pub fn global_idle_compaction(settings: &Value) -> &'static str {
    if let Some(mode) = settings.get("idleCompaction").and_then(Value::as_str) {
        if let Some(known) = IDLE.iter().copied().find(|item| *item == mode) {
            return known;
        }
    }
    match settings.get("compactIdleThreads") {
        Some(Value::String(mode)) => IDLE.iter().copied().find(|item| *item == mode).unwrap_or("onReturn"),
        Some(Value::Bool(true)) => "beforeCacheExpires",
        _ => "onReturn",
    }
}

pub fn with_idle_compaction(settings: &Value, mode: &str) -> Value {
    let mut out = settings.clone();
    out["idleCompaction"] = Value::String(mode.to_owned());
    out["compactIdleThreads"] = Value::Bool(mode == "beforeCacheExpires");
    out
}

pub fn idle_compaction_patch(settings: &Value, mode: &str) -> Value {
    if settings.get("idleCompaction").is_some() {
        return serde_json::json!({ "idleCompaction": mode });
    }
    if settings.get("compactIdleThreads").is_some_and(Value::is_string) {
        return serde_json::json!({ "compactIdleThreads": mode });
    }
    serde_json::json!({ "compactIdleThreads": mode == "beforeCacheExpires" })
}

pub fn resolve_idle_compaction(settings: &Value, instance_id: &str) -> String {
    let override_mode = settings
        .get("providerInstances")
        .and_then(|instances| instances.get(instance_id))
        .and_then(|instance| instance.get("config"))
        .and_then(|config| config.get("idleCompaction"))
        .and_then(Value::as_str)
        .filter(|mode| IDLE.contains(mode));
    override_mode.map(str::to_owned).unwrap_or_else(|| global_idle_compaction(settings).to_owned())
}

pub fn resolve_provider_instance_enabled(instance: &Value) -> bool {
    let driver = instance.get("driver").and_then(Value::as_str).unwrap_or("");
    let enabled = instance.get("enabled").and_then(Value::as_bool);
    let config_enabled = instance
        .get("config")
        .and_then(|config| config.get("enabled"))
        .and_then(Value::as_bool);
    if enabled == Some(false) || config_enabled == Some(false) {
        return false;
    }
    enabled.or(config_enabled).unwrap_or(!DISABLED_DRIVERS.contains(&driver))
}

pub fn resolve_project_provider_instance_enabled(
    settings: &Value,
    project_id: &str,
    instance_id: &str,
) -> bool {
    if let Some(flag) = settings
        .get("projectSettingsOverrides")
        .and_then(|overrides| overrides.get(project_id))
        .and_then(|entry| entry.get("providerInstances"))
        .and_then(|instances| instances.get(instance_id))
        .and_then(|instance| instance.get("enabled"))
        .and_then(Value::as_bool)
    {
        return flag;
    }
    if let Some(instance) = settings.get("providerInstances").and_then(|instances| instances.get(instance_id)) {
        return resolve_provider_instance_enabled(instance);
    }
    matches!(instance_id, "codex" | "claudeAgent")
}

pub fn required_scopes_for_project_mutation(mutation: &Value) -> Vec<&'static str> {
    let kind = mutation.get("type").and_then(Value::as_str).unwrap_or("");
    if kind == "project.delete" || mutation.get("scripts").is_none() {
        vec!["orchestration:operate"]
    } else {
        vec!["orchestration:operate", "settings:write"]
    }
}

pub fn default_server_settings() -> Result<Value, String> {
    decode_server_settings(&serde_json::json!({}))
}

/// Leitor anterior aos hosts Expo enxerga só `id` e `target` dos SSH.
pub fn older_device_hosts(settings: &Value) -> Value {
    let hosts: Vec<Value> = settings
        .get("deviceHosts")
        .and_then(Value::as_array)
        .map(|hosts| {
            hosts
                .iter()
                .filter_map(|host| {
                    Some(serde_json::json!({
                        "id": host.get("id")?.as_str()?,
                        "target": host.get("target")?.as_str()?
                    }))
                })
                .collect()
        })
        .unwrap_or_default();
    serde_json::json!({ "deviceHosts": hosts })
}
