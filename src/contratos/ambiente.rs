//! Instalação manual do servidor no descritor de ambiente (`packages/contracts/src/environment.ts`).
//! Tipo futuro ou ficha incompleta some. Caminho com espaço nas pontas fica, porque aparar apontaria outra pasta.

use serde_json::{json, Map, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInstallation {
    pub kind: String,
    pub prefix: Option<String>,
    pub launcher: Option<String>,
    pub base_dir: Option<String>,
}

fn non_empty(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;
    if text.is_empty() { None } else { Some(text.to_owned()) }
}

fn trimmed_non_empty(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim();
    if text.is_empty() { None } else { Some(text.to_owned()) }
}

/// `None` quando esta versão não reconhece a ficha. O espaço do caminho permanece.
pub fn decode_server_installation(value: &Value) -> Option<ServerInstallation> {
    let kind = value.get("kind").and_then(Value::as_str)?;
    match kind {
        "npx" | "pnpm-dlx" | "bunx" => Some(ServerInstallation { kind: kind.to_owned(), prefix: None, launcher: None, base_dir: None }),
        "npm-global" => {
            let prefix = trimmed_non_empty(value.get("prefix"))?;
            Some(ServerInstallation { kind: kind.to_owned(), prefix: Some(prefix), launcher: None, base_dir: None })
        }
        "t3-launcher" => {
            let launcher = non_empty(value.get("launcher"))?;
            let base_dir = non_empty(value.get("baseDir"))?;
            Some(ServerInstallation { kind: kind.to_owned(), prefix: None, launcher: Some(launcher), base_dir: Some(base_dir) })
        }
        _ => None,
    }
}

pub fn installation_json(installation: &ServerInstallation) -> Value {
    let mut map = Map::new();
    map.insert("kind".to_owned(), Value::String(installation.kind.clone()));
    if let Some(prefix) = &installation.prefix {
        map.insert("prefix".to_owned(), Value::String(prefix.clone()));
    }
    if let Some(launcher) = &installation.launcher {
        map.insert("launcher".to_owned(), Value::String(launcher.clone()));
    }
    if let Some(base_dir) = &installation.base_dir {
        map.insert("baseDir".to_owned(), Value::String(base_dir.clone()));
    }
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ficha_futura_some_e_espaco_do_launcher_fica() {
        assert!(decode_server_installation(&json!({"kind": "future-manager"})).is_none());
        assert!(decode_server_installation(&json!({"kind": "npm-global"})).is_none());
        assert!(decode_server_installation(&json!({"kind": "t3-launcher", "launcher": "t3"})).is_none());
        let spaced = decode_server_installation(&json!({"kind": "t3-launcher", "launcher": "/opt/bin/t3 ", "baseDir": " /data/t3 "})).unwrap();
        assert_eq!(spaced.launcher.as_deref(), Some("/opt/bin/t3 "));
        assert_eq!(spaced.base_dir.as_deref(), Some(" /data/t3 "));
        let npx = decode_server_installation(&json!({"kind": "npx"})).unwrap();
        assert_eq!(installation_json(&npx), json!({"kind": "npx"}));
    }
}
