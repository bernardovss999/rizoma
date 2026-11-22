//! Erro de navegação de pasta do T3 (`packages/contracts/src/filesystem.ts`).
//! A mensagem estável sai do caminho; a causa fica no campo e não entra no texto.

use serde_json::Value;

const FAILURES: &[&str] = &["windows_path_unsupported", "current_project_required", "read_directory_failed"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesystemBrowseError {
    pub message: String,
    pub partial_path: Option<String>,
    pub cwd: Option<String>,
    pub failure: Option<String>,
    pub cause: Option<String>,
}

/// `cwd` ausente omite o trecho. `cwd` presente, mesmo vazio, entra na frase.
pub fn browse_message(partial_path: &str, cwd: Option<&str>) -> String {
    let from = match cwd {
        Some(cwd) => format!(" from '{cwd}'"),
        None => String::new(),
    };
    format!("Failed to browse filesystem path '{partial_path}'{from}.")
}

pub fn filesystem_browse_error(partial_path: &str, cwd: Option<&str>, failure: &str, cause: Option<&str>) -> FilesystemBrowseError {
    FilesystemBrowseError {
        message: browse_message(partial_path, cwd),
        partial_path: Some(partial_path.to_owned()),
        cwd: cwd.map(str::to_owned),
        failure: Some(failure.to_owned()),
        cause: cause.map(str::to_owned),
    }
}

fn trimmed_non_empty(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim();
    if text.is_empty() { None } else { Some(text.to_owned()) }
}

/// Cliente antigo manda só `_tag` e `message`. Falha desconhecida não passa.
pub fn decode_filesystem_browse_error(value: &Value) -> Result<FilesystemBrowseError, String> {
    let message = trimmed_non_empty(value.get("message")).ok_or("message")?;
    let failure = match value.get("failure") {
        None => None,
        Some(Value::String(text)) if FAILURES.contains(&text.as_str()) => Some(text.clone()),
        Some(_) => return Err("failure".into()),
    };
    Ok(FilesystemBrowseError {
        message,
        partial_path: trimmed_non_empty(value.get("partialPath")),
        cwd: trimmed_non_empty(value.get("cwd")),
        failure,
        cause: value.get("cause").and_then(Value::as_str).map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mensagem_estavel_nao_inclui_a_causa_e_legado_so_tem_texto() {
        let error = filesystem_browse_error("./src/mai", Some("/workspace"), "read_directory_failed", Some("sensitive filesystem detail"));
        assert_eq!(error.message, "Failed to browse filesystem path './src/mai' from '/workspace'.");
        assert!(!error.message.contains("sensitive filesystem detail"));
        assert_eq!(error.cause.as_deref(), Some("sensitive filesystem detail"));

        let legacy = decode_filesystem_browse_error(&json!({"_tag": "FilesystemBrowseError", "message": "Legacy filesystem browse failure."})).unwrap();
        assert_eq!(legacy.message, "Legacy filesystem browse failure.");
        assert_eq!(legacy.partial_path, None);
        assert_eq!(legacy.failure, None);
    }
}
