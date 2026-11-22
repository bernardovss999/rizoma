//! Ditado em nuvem.
//! Espelha o recorte testável de `packages/contracts/src/speech.ts`.
//! Chave não pode ser URL. Atalho de roteador não é modelo. Cada falha tem uma frase.

pub fn cloud_speech_label(provider: &str) -> Option<&'static str> {
    Some(match provider {
        "openai" => "OpenAI",
        "xai" => "Grok Voice Transcribe",
        "openrouter" => "OpenRouter",
        _ => return None,
    })
}

pub fn cloud_speech_provider_name(provider: &str) -> Option<&'static str> {
    Some(match provider {
        "openai" => "OpenAI",
        "xai" => "xAI",
        "openrouter" => "OpenRouter",
        _ => return None,
    })
}

pub fn cloud_speech_api_key_ok(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.len() > 4096 {
        return false;
    }
    if !value.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    let scheme = lower.split("://").next().unwrap_or("");
    if lower.contains("://") {
        let mut chars = scheme.chars();
        let Some(first) = chars.next() else { return false };
        if first.is_ascii_alphabetic() && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-')) {
            return false;
        }
    }
    true
}

pub fn cloud_speech_model_id_ok(value: &str) -> bool {
    let len = value.encode_utf16().count();
    if !(3..=160).contains(&len) || value.to_ascii_lowercase().starts_with("openrouter/") {
        return false;
    }
    let Some((author, model)) = value.split_once('/') else { return false };
    if author.is_empty() || model.is_empty() || value.matches('/').count() != 1 {
        return false;
    }
    slug_piece(author, true) && slug_piece(model, false)
}

fn slug_piece(value: &str, author: bool) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else { return false };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || (!author && ch == '_'))
}

pub fn cloud_speech_error_message(provider: &str, reason: &str) -> Option<String> {
    let name = cloud_speech_provider_name(provider)?;
    let message = match reason {
        "missing-key" => format!("Add your {name} API key in Settings → Voice."),
        "key-changed" => format!("The {name} key changed before your recording was sent. Try again."),
        "unreadable-key" => format!("Couldn’t read the {name} API key. Unlock the vault on the selected environment or update the key in Settings → Voice. No audio was sent to {name}."),
        "rejected-key" => format!("{name} rejected this API key. Check its permissions and billing in Settings → Voice."),
        "rate-limit" => format!("{name} reached a usage limit. Check the account's quota or try again later."),
        "model-unavailable" => format!("The chosen model isn’t available on {name}. Choose another model in Settings → Voice."),
        "unavailable" => format!("{name} couldn’t transcribe this recording. Try again later."),
        _ => return None,
    };
    Some(message)
}
