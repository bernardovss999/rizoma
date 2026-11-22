//! Pedido de segredo e variável de ambiente do provedor.
//! Espelha `secretRequest.ts`, `secretReference.ts` e `providerInstance.ts`.

use serde_json::{json, Value};

/// Página http(s) que um cartão de segredo pode abrir. Qualquer outro esquema volta vazio.
pub fn secret_request_page_host(value: &str) -> Option<String> {
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let hostport = rest[..host_end].rsplit_once('@').map(|(_, host)| host).unwrap_or(&rest[..host_end]);
    if hostport.is_empty() {
        return None;
    }
    let host = if let Some(inside) = hostport.strip_prefix('[') {
        inside.split_once(']')?.0
    } else {
        hostport.split(':').next().unwrap_or("")
    };
    if host.is_empty() { None } else { Some(host.to_owned()) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretReference {
    pub provider: String,
    pub reference: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnvValue {
    Text(String),
    Secret(SecretReference),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderEnvironmentVariable {
    pub name: String,
    pub value: EnvValue,
    pub sensitive: bool,
}

fn slug_ok(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && value.chars().count() <= 64
        && value.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn reference_ok(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && value.chars().count() <= 1024
        && !value.chars().any(|c| c == '\n' || c == '\r')
}

fn env_name_ok(value: &str) -> bool {
    let value = value.trim();
    let mut chars = value.chars();
    let Some(first) = chars.next() else { return false };
    value.chars().count() <= 128
        && (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn secret_from(value: &Value) -> Option<SecretReference> {
    let provider = value.get("provider")?.as_str()?;
    let reference = value.get("reference")?.as_str()?;
    if !slug_ok(provider) || !reference_ok(reference) {
        return None;
    }
    Some(SecretReference {
        provider: provider.trim().to_owned(),
        reference: reference.trim().to_owned(),
    })
}

/// Uma referência gravada é sempre sensível, mesmo com `sensitive: false` ou ausente.
pub fn decode_provider_environment_variable(value: &Value) -> Result<ProviderEnvironmentVariable, String> {
    let name = value.get("name").and_then(Value::as_str).ok_or("nome ausente")?;
    if !env_name_ok(name) {
        return Err("nome de variável inválido".into());
    }
    if let Some(secret) = value.get("secret") {
        let secret = secret_from(secret).ok_or("referência de segredo inválida")?;
        return Ok(ProviderEnvironmentVariable {
            name: name.trim().to_owned(),
            value: EnvValue::Secret(secret),
            sensitive: true,
        });
    }
    let text = match value.get("value") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(_) => return Err("valor de variável inválido".into()),
    };
    let sensitive = match value.get("sensitive") {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Null) | None => false,
        Some(_) => return Err("sensitive inválido".into()),
    };
    Ok(ProviderEnvironmentVariable {
        name: name.trim().to_owned(),
        value: EnvValue::Text(text),
        sensitive,
    })
}

/// Forma que o app lê: a referência ocupa `value` e a variável fica sensível.
pub fn environment_to_memory(list: &[Value]) -> Result<Vec<Value>, String> {
    list.iter()
        .map(|item| {
            let decoded = decode_provider_environment_variable(item)?;
            let value = match decoded.value {
                EnvValue::Text(text) => Value::String(text),
                EnvValue::Secret(secret) => json!({
                    "provider": secret.provider,
                    "reference": secret.reference,
                }),
            };
            Ok(json!({
                "name": decoded.name,
                "value": value,
                "sensitive": decoded.sensitive,
            }))
        })
        .collect()
}

/// Forma antiga do fio: `value` continua string e a referência vai em `secret`.
pub fn environment_to_wire(list: &[Value]) -> Result<Vec<Value>, String> {
    list.iter()
        .map(|item| {
            let name = item.get("name").and_then(Value::as_str).ok_or("nome ausente")?;
            let sensitive = item.get("sensitive").and_then(Value::as_bool).unwrap_or(false);
            if let Some(secret) = item.get("value").filter(|value| value.get("provider").is_some()) {
                let secret = secret_from(secret).ok_or("referência de segredo inválida")?;
                return Ok(json!({
                    "name": name,
                    "value": "",
                    "sensitive": true,
                    "secret": { "provider": secret.provider, "reference": secret.reference },
                }));
            }
            let text = item.get("value").and_then(Value::as_str).unwrap_or("");
            Ok(json!({ "name": name, "value": text, "sensitive": sensitive }))
        })
        .collect()
}

/// Cliente antigo lê só `name`, `value` e `sensitive` e ignora `secret`.
pub fn environment_string_only(list: &[Value]) -> Result<Vec<Value>, String> {
    list.iter()
        .map(|item| {
            let name = item.get("name").and_then(Value::as_str).ok_or("nome ausente")?;
            let value = item.get("value").and_then(Value::as_str).unwrap_or("");
            let sensitive = item.get("sensitive").and_then(Value::as_bool).unwrap_or(false);
            Ok(json!({ "name": name, "value": value, "sensitive": sensitive }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pagina_de_segredo_so_abre_http_com_host() {
        assert_eq!(
            secret_request_page_host("https://accounts.google.com/o/oauth2/auth?x=1").as_deref(),
            Some("accounts.google.com")
        );
        assert!(secret_request_page_host("javascript:alert(1)").is_none());
        assert!(secret_request_page_host("https://?state=x").is_none());
        assert!(secret_request_page_host("not a url").is_none());
    }

    #[test]
    fn referencia_gravada_fica_sensivel_mesmo_com_a_bandeira_falsa() {
        let secret = json!({"provider": "onepassword", "reference": "op://Private/item/field"});
        let decoded = decode_provider_environment_variable(&json!({
            "name": "API_KEY",
            "secret": secret,
        })).unwrap();
        assert!(decoded.sensitive);
        assert!(matches!(decoded.value, EnvValue::Secret(_)));
        let forced = decode_provider_environment_variable(&json!({
            "name": "API_KEY",
            "sensitive": false,
            "secret": secret,
        })).unwrap();
        assert!(forced.sensitive);
    }
}
