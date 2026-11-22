//! Atalhos no formato do T3 (`packages/contracts/src/keybindings.ts`).
//! A lista resolvida descarta comando desconhecido ou entrada quebrada, para um cliente novo
//! não derrubar a configuração inteira.

use serde_json::Value;

pub const MAX_KEYBINDINGS: usize = 256;
const MAX_KEY_LEN: usize = 64;
const MAX_WHEN_LEN: usize = 256;
const MAX_SCRIPT_ID: usize = 24;

const COMMANDS: &[&str] = &[
    "workspace.focusNext",
    "workspace.focusPrevious",
    "sidebar.toggle",
    "navigation.back",
    "navigation.forward",
    "terminal.toggle",
    "terminal.split",
    "terminal.splitVertical",
    "terminal.new",
    "terminal.close",
    "rightPanel.toggle",
    "rightPanel.new",
    "threadPanel.toggle",
    "rightPanel.toggleMaximized",
    "rightPanel.close",
    "view.reopenClosed",
    "pullRequest.copyNumber",
    "diff.toggle",
    "preview.toggle",
    "preview.refresh",
    "preview.focusUrl",
    "preview.zoomIn",
    "preview.zoomOut",
    "preview.resetZoom",
    "preview.find",
    "commandPalette.toggle",
    "filePicker.toggle",
    "projectSearch.toggle",
    "usage.open",
    "theme.select",
    "appearance.cycle",
    "themeEditor.toggle",
    "composer.stash",
    "composer.sendAlternate",
    "composer.sendBackground",
    "composer.sendAndNewThread",
    "composer.dictation",
    "composer.host",
    "composer.cycleHost",
    "composer.effort",
    "composer.increaseEffort",
    "composer.decreaseEffort",
    "composer.mode",
    "composer.workspace",
    "composer.previousWorktree",
    "composer.branch",
    "chat.new",
    "chat.newLocal",
    "chat.newWithoutProject",
    "chat.find",
    "editor.openFavorite",
    "usage.cost",
    "usage.tokens",
    "usage.limits",
    "usage.period.day",
    "usage.period.week",
    "usage.period.month",
    "usage.period.quarter",
    "modelPicker.toggle",
    "modelPicker.previousProvider",
    "modelPicker.nextProvider",
    "modelPicker.jump.1",
    "modelPicker.jump.2",
    "modelPicker.jump.3",
    "modelPicker.jump.4",
    "modelPicker.jump.5",
    "modelPicker.jump.6",
    "modelPicker.jump.7",
    "modelPicker.jump.8",
    "modelPicker.jump.9",
    "thread.stop",
    "thread.steerQueuedMessage",
    "thread.editQueuedMessage",
    "thread.previous",
    "thread.next",
    "thread.copyReference",
    "thread.settle",
    "thread.pin",
    "thread.regenerateTitle",
    "thread.undo",
    "thread.jump.1",
    "thread.jump.2",
    "thread.jump.3",
    "thread.jump.4",
    "thread.jump.5",
    "thread.jump.6",
    "thread.jump.7",
    "thread.jump.8",
    "thread.jump.9",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub key: String,
    pub meta_key: bool,
    pub ctrl_key: bool,
    pub shift_key: bool,
    pub alt_key: bool,
    pub mod_key: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedRule {
    pub command: String,
    pub shortcut: Shortcut,
}

pub fn known_command(command: &str) -> bool {
    COMMANDS.contains(&command) || script_command(command)
}

fn script_command(command: &str) -> bool {
    let Some(rest) = command.strip_prefix("script.") else { return false };
    let Some(id) = rest.strip_suffix(".run") else { return false };
    !id.is_empty()
        && id.len() <= MAX_SCRIPT_ID
        && id.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Descarta regras que este build não conhece e entradas malformadas.
pub fn decode_resolved(value: &Value) -> Vec<ResolvedRule> {
    let Some(items) = value.as_array() else { return Vec::new() };
    items.iter().filter_map(decode_one).take(MAX_KEYBINDINGS).collect()
}

fn decode_one(value: &Value) -> Option<ResolvedRule> {
    let command = value.get("command")?.as_str()?.to_owned();
    if !known_command(&command) {
        return None;
    }
    let shortcut = value.get("shortcut")?;
    let key = shortcut.get("key")?.as_str()?;
    if key.is_empty() || key.chars().count() > MAX_KEY_LEN {
        return None;
    }
    let flag = |name: &str| shortcut.get(name).and_then(Value::as_bool).unwrap_or(false);
    if !["metaKey", "ctrlKey", "shiftKey", "altKey", "modKey"].iter().all(|name| shortcut.get(name).is_some_and(Value::is_boolean)) {
        return None;
    }
    if let Some(when) = value.get("whenAst")
        && !when.is_null()
        && !when_ok(when, 0)
    {
        return None;
    }
    Some(ResolvedRule {
        command,
        shortcut: Shortcut { key: key.to_owned(), meta_key: flag("metaKey"), ctrl_key: flag("ctrlKey"), shift_key: flag("shiftKey"), alt_key: flag("altKey"), mod_key: flag("modKey") },
    })
}

fn when_ok(value: &Value, depth: usize) -> bool {
    if depth > 64 {
        return false;
    }
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
    match kind {
        "identifier" => value.get("name").and_then(Value::as_str).is_some_and(|name| !name.is_empty() && name.chars().count() <= MAX_WHEN_LEN),
        "not" => value.get("node").is_some_and(|node| when_ok(node, depth + 1)),
        "and" | "or" => value.get("left").is_some_and(|n| when_ok(n, depth + 1)) && value.get("right").is_some_and(|n| when_ok(n, depth + 1)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shortcut(key: &str) -> Value {
        json!({"key": key, "metaKey": false, "ctrlKey": false, "shiftKey": false, "altKey": false, "modKey": true})
    }

    #[test]
    fn comando_futuro_e_entrada_quebrada_saem_da_lista() {
        let parsed = decode_resolved(&json!([
            {"command": "terminal.toggle", "shortcut": shortcut("p")},
            {"command": "someFuture.toggle", "shortcut": shortcut("p")},
            "garbage",
            null,
            {"command": "filePicker.toggle", "shortcut": shortcut("p")}
        ]));
        let commands: Vec<_> = parsed.iter().map(|rule| rule.command.as_str()).collect();
        assert_eq!(commands, ["terminal.toggle", "filePicker.toggle"]);
    }

    #[test]
    fn espaco_e_script_sobrevivem() {
        let parsed = decode_resolved(&json!([
            {"command": "composer.dictation", "shortcut": {"key": " ", "metaKey": true, "ctrlKey": false, "shiftKey": false, "altKey": false, "modKey": false}},
            {"command": "script.revisao-diaria.run", "shortcut": shortcut("r")}
        ]));
        assert_eq!(parsed[0].shortcut.key, " ");
        assert!(parsed[0].shortcut.meta_key);
        assert_eq!(parsed[1].command, "script.revisao-diaria.run");
        assert!(decode_resolved(&json!([{"command": "script.Nao.run", "shortcut": shortcut("r")}])).is_empty());
    }
}
