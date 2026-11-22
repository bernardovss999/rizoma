//! Casa o atalho com a tecla física, sem tratar AltGr como Ctrl+Alt (`keybindingMatching.ts`).

const EVENT_CODES: &[(&str, &str)] = &[
    ("Backquote", "`"),
    ("Backslash", "\\"),
    ("BracketLeft", "["),
    ("BracketRight", "]"),
    ("Comma", ","),
    ("Digit0", "0"),
    ("Digit1", "1"),
    ("Digit2", "2"),
    ("Digit3", "3"),
    ("Digit4", "4"),
    ("Digit5", "5"),
    ("Digit6", "6"),
    ("Digit7", "7"),
    ("Digit8", "8"),
    ("Digit9", "9"),
    ("Equal", "="),
    ("Minus", "-"),
    ("Period", "."),
    ("Quote", "'"),
    ("Semicolon", ";"),
    ("Slash", "/"),
];

pub struct ShortcutEvent {
    pub key: String,
    pub code: Option<String>,
    pub meta: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub alt_graph: bool,
}

pub struct Shortcut {
    pub key: String,
    pub meta: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub mod_key: bool,
}

pub fn is_mac_platform(platform: &str) -> bool {
    let lower = platform.to_lowercase();
    lower.contains("mac") || lower.contains("iphone") || lower.contains("ipad") || lower.contains("ipod")
}

pub fn normalize_event_key(key: &str) -> String {
    let normalized = key.to_lowercase();
    if normalized == "esc" { "escape".into() } else { normalized }
}

pub fn shortcut_key_from_event(event: &ShortcutEvent) -> String {
    let layout = normalize_event_key(&event.key);
    if layout.len() == 1 && layout.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        return layout;
    }
    let zoom_plus = layout == "+" && !event.shift && !event.alt;
    if zoom_plus && !event.code.as_deref().is_some_and(|code| code.starts_with("Digit")) {
        return layout;
    }
    if let Some(code) = event.code.as_deref() {
        if let Some((_, key)) = EVENT_CODES.iter().find(|(name, _)| *name == code) {
            return (*key).to_owned();
        }
    }
    layout
}

pub fn matches_shortcut(event: &ShortcutEvent, shortcut: &Shortcut, platform: &str) -> bool {
    let single_alnum = event.key.len() == 1 && event.key.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
    if !is_mac_platform(platform) && event.alt_graph && !single_alnum {
        return false;
    }
    let mac = is_mac_platform(platform);
    let expected_meta = shortcut.meta || (shortcut.mod_key && mac);
    let expected_ctrl = shortcut.ctrl || (shortcut.mod_key && !mac);
    if event.meta != expected_meta || event.ctrl != expected_ctrl || event.shift != shortcut.shift || event.alt != shortcut.alt {
        return false;
    }
    let layout = normalize_event_key(&event.key);
    let mut keys = vec![layout.clone()];
    if let Some(code) = event.code.as_deref() {
        if let Some(letter) = code.strip_prefix("Key") {
            let one_letter = letter.len() == 1 && letter.chars().all(|c| c.is_ascii_uppercase());
            let layout_is_letter = layout.len() == 1 && layout.chars().all(|c| c.is_ascii_lowercase());
            if one_letter && !layout_is_letter {
                keys.push(letter.to_lowercase());
            }
        }
    }
    keys.push(shortcut_key_from_event(event));
    keys.iter().any(|key| key == &shortcut.key)
}
