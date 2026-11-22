//! Funções puras do client-runtime do T3 que não desenham tela.
//!
//! Colar como texto, id de instância, base da worktree da agenda e o rótulo
//! do seletor de raciocínio. O fuso horário cobre UTC e `America/Los_Angeles`;
//! outro nome IANA fica sem rótulo até haver um banco de fusos no app.

use serde_json::Value;

pub const PASTED_TEXT_ATTACHMENT_THRESHOLD_BYTES: usize = 32 * 1024;

fn is_v_key(key: &str, code: Option<&str>) -> bool {
    let lower = key.to_lowercase();
    let latin = lower.chars().count() == 1 && lower.chars().all(|c| c.is_ascii_lowercase());
    if latin { lower == "v" } else { code == Some("KeyV") }
}

pub fn is_paste_as_text_shortcut(
    key: &str,
    code: Option<&str>,
    meta: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
    mac: bool,
) -> bool {
    is_v_key(key, code) && shift && !alt && if mac { meta && !ctrl } else { ctrl && !meta }
}

pub fn pasted_text_disposition(text: &str, can_attach: bool, bypass: bool, exceeds_limit: bool) -> &'static str {
    if bypass || !can_attach || text.is_empty() {
        return "inline";
    }
    if exceeds_limit
        || text.chars().count() >= PASTED_TEXT_ATTACHMENT_THRESHOLD_BYTES
        || text.len() >= PASTED_TEXT_ATTACHMENT_THRESHOLD_BYTES
    {
        "attachment"
    } else {
        "inline"
    }
}

pub fn next_pasted_text_file_name(existing: &[&str]) -> String {
    let names: Vec<String> = existing.iter().map(|name| name.to_lowercase()).collect();
    if !names.iter().any(|name| name == "pasted-text.txt") {
        return "pasted-text.txt".into();
    }
    let mut sequence = 2u32;
    loop {
        let candidate = format!("pasted-text-{sequence}.txt");
        if !names.iter().any(|name| name == &candidate) {
            return candidate;
        }
        sequence += 1;
    }
}

pub fn replace_text_selection(value: &str, start: usize, end: usize, text: &str) -> (String, usize) {
    let start = start.min(value.chars().count());
    let end = end.min(value.chars().count()).max(start);
    let mut out = String::new();
    out.push_str(&value.chars().take(start).collect::<String>());
    out.push_str(text);
    out.push_str(&value.chars().skip(end).collect::<String>());
    (out, start + text.chars().count())
}

pub fn would_text_paste_exceed_limit(
    value_len: usize,
    start: usize,
    end: usize,
    text_len: usize,
    max_len: usize,
) -> bool {
    let start = start.min(value_len);
    let end = end.min(value_len).max(start);
    value_len - (end - start) + text_len > max_len
}

pub fn derive_instance_id(driver: &str, label: &str) -> String {
    let mut slug = String::new();
    let mut pending = false;
    for ch in label.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            if pending && !slug.is_empty() {
                slug.push('_');
            }
            pending = false;
            slug.push(ch.to_ascii_lowercase());
        } else {
            pending = true;
        }
        if slug.chars().count() == 48 {
            break;
        }
    }
    let slug = slug.trim_matches('_');
    if slug.is_empty() { String::new() } else { format!("{driver}_{slug}") }
}

pub fn derive_available_instance_id(base: &str, existing: &[&str]) -> String {
    if base.is_empty() || !existing.contains(&base) {
        return base.to_owned();
    }
    let mut suffix = 2u32;
    loop {
        let suffix_text = format!("_{suffix}");
        let room = 64usize.saturating_sub(suffix_text.len());
        let head: String = base.chars().take(room).collect();
        let candidate = format!("{head}{suffix_text}");
        if !existing.contains(&candidate.as_str()) {
            return candidate;
        }
        suffix += 1;
    }
}

pub struct RefName {
    pub name: String,
    pub is_default: bool,
}

pub fn scheduled_task_worktree_base_ref(base_ref: &str, refs: &[RefName]) -> String {
    let picked = base_ref.trim();
    if !picked.is_empty() {
        return picked.to_owned();
    }
    if let Some(default_ref) = refs.iter().find(|item| item.is_default) {
        return default_ref.name.clone();
    }
    for name in ["main", "master"] {
        if let Some(found) = refs.iter().find(|item| item.name == name || item.name == format!("origin/{name}")) {
            return found.name.clone();
        }
    }
    "main".into()
}

fn pacific_dst(month: u32, day: u32) -> bool {
    // Segundo domingo de março até o primeiro domingo de novembro, no horário do teste.
    match month {
        4..=10 => true,
        3 => day >= 14,
        11 => day < 7,
        _ => false,
    }
}

pub fn schedule_time_zone_label(zone: Option<&str>, run_at: Option<&str>) -> Option<String> {
    let zone = zone?;
    if matches!(zone, "Etc/UTC" | "UTC" | "GMT") {
        return Some("UTC".into());
    }
    if zone != "America/Los_Angeles" {
        return None;
    }
    let Some(run_at) = run_at else {
        return Some("PT".into());
    };
    let date = run_at.get(..10)?;
    let month: u32 = date.get(5..7)?.parse().ok()?;
    let day: u32 = date.get(8..10)?.parse().ok()?;
    Some(if pacific_dst(month, day) { "PDT" } else { "PST" }.into())
}

fn option_label(descriptor: &Value, id: &str) -> Option<String> {
    descriptor.get("options")?.as_array()?.iter().find_map(|option| {
        (option.get("id").and_then(Value::as_str) == Some(id))
            .then(|| option.get("label").and_then(Value::as_str).unwrap_or(id).to_owned())
    })
}

pub fn descriptor_string_value(descriptor: &Value) -> Option<String> {
    if let Some(current) = descriptor.get("currentValue").and_then(Value::as_str) {
        if !current.is_empty() {
            return Some(current.to_owned());
        }
    }
    descriptor.get("options")?.as_array()?.iter().find_map(|option| {
        option.get("isDefault").and_then(Value::as_bool).unwrap_or(false).then(|| {
            option.get("id").and_then(Value::as_str).unwrap_or("").to_owned()
        })
    })
}

/// Rótulo do gatilho de traços. Sem valor e sem padrão, `thinking` mostra o nome do controle.
pub fn traits_trigger_label(descriptor: &Value) -> String {
    let id = descriptor.get("id").and_then(Value::as_str).unwrap_or("");
    if let Some(value) = descriptor_string_value(descriptor) {
        if let Some(label) = option_label(descriptor, &value) {
            return label;
        }
    }
    if id == "thinking" {
        descriptor.get("label").and_then(Value::as_str).unwrap_or("").to_owned()
    } else {
        String::new()
    }
}
