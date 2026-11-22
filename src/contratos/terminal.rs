//! Escrita e ambiente do terminal do T3 (`packages/contracts/src/terminal.ts`).
//! O corte é em unidades UTF-16 e nunca parte um par de substitutos. Chave de env inválida sai.

use serde_json::{Map, Value};

pub const DEFAULT_TERMINAL_ID: &str = "term-1";
pub const TERMINAL_WRITE_MAX_LENGTH: usize = 65_536;
const ENV_KEY_MAX: usize = 128;
const ENV_VALUE_MAX: usize = 8_192;
const ENV_MAX_ENTRIES: usize = 128;

pub fn terminal_env_message(provider_instance_id: &str) -> String {
    format!("Could not prepare the terminal environment for provider instance: {provider_instance_id}")
}

fn env_key_ok(key: &str) -> bool {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if key.len() > ENV_KEY_MAX || !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Chave fora do padrão some. Valor longo demais, ou mais de 128 chaves válidas, falha.
pub fn decode_terminal_env(value: &Value) -> Result<Map<String, Value>, String> {
    let object = value.as_object().ok_or("env")?;
    let mut kept = Map::new();
    for (key, raw) in object {
        if !env_key_ok(key) {
            continue;
        }
        let Some(text) = raw.as_str() else {
            return Err("env".into());
        };
        if text.encode_utf16().count() > ENV_VALUE_MAX {
            return Err("env".into());
        }
        kept.insert(key.clone(), Value::String(text.to_owned()));
    }
    if kept.len() > ENV_MAX_ENTRIES {
        return Err("env".into());
    }
    Ok(kept)
}

/// Parte a escrita no limite do contrato, em unidades UTF-16, sem cortar um emoji no meio.
pub fn chunk_terminal_write(data: &str) -> Vec<String> {
    let units: Vec<u16> = data.encode_utf16().collect();
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < units.len() {
        let mut end = (start + TERMINAL_WRITE_MAX_LENGTH).min(units.len());
        if end < units.len() && (0xD800..=0xDBFF).contains(&units[end - 1]) {
            end -= 1;
        }
        if end == start {
            end = (start + 1).min(units.len());
        }
        chunks.push(String::from_utf16_lossy(&units[start..end]));
        start = end;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn chave_invalida_sai_e_emoji_nao_parte() {
        let message = terminal_env_message("codex_work");
        assert_eq!(message, "Could not prepare the terminal environment for provider instance: codex_work");
        assert!(!message.contains("secret backend unavailable"));

        let env = decode_terminal_env(&json!({"bad-key": "1", "GOOD_KEY": "2"})).unwrap();
        assert_eq!(env.get("GOOD_KEY").and_then(Value::as_str), Some("2"));
        assert!(!env.contains_key("bad-key"));

        let big = "y".repeat(TERMINAL_WRITE_MAX_LENGTH * 2 + 5);
        let chunks = chunk_terminal_write(&big);
        assert_eq!(chunks.iter().map(String::len).collect::<Vec<_>>(), vec![TERMINAL_WRITE_MAX_LENGTH, TERMINAL_WRITE_MAX_LENGTH, 5]);
        assert_eq!(chunks.concat().len(), big.len());

        let data = format!("{}😀tail", "z".repeat(TERMINAL_WRITE_MAX_LENGTH - 1));
        let chunks = chunk_terminal_write(&data);
        assert_eq!(chunks[0].encode_utf16().count(), TERMINAL_WRITE_MAX_LENGTH - 1);
        assert_eq!(chunks[1], "😀tail");
        assert_eq!(chunks.concat(), data);
    }
}
