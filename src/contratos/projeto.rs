//! Erros e caminhos de projeto do T3 (`packages/contracts/src/project.ts`).
//! A mensagem sai do contexto. A consulta em si não entra no erro, só o tamanho.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectError {
    pub message: String,
    pub cwd: Option<String>,
    pub relative_path: Option<String>,
    pub query_length: Option<u64>,
    pub failure: Option<String>,
    pub cause: Option<String>,
}

fn trimmed(value: &str) -> Option<String> {
    let text = value.trim();
    if text.is_empty() { None } else { Some(text.to_owned()) }
}

/// Caminho relativo do projeto: vazio falha, espaço nas pontas permanece.
pub fn project_relative_path(value: &str) -> Result<String, &'static str> {
    if value.is_empty() { Err("caminho vazio") } else { Ok(value.to_owned()) }
}

pub fn search_entries_message(cwd: &str) -> String {
    format!("Failed to search workspace entries in '{cwd}'.")
}

pub fn search_contents_message(cwd: &str) -> String {
    format!("Failed to search workspace contents in '{cwd}'.")
}

pub fn read_file_message(relative_path: &str, cwd: &str) -> String {
    format!("Failed to read workspace file '{relative_path}' in '{cwd}'.")
}

pub fn search_entries_error(cwd: &str, query_length: u64, cause: Option<&str>) -> ProjectError {
    ProjectError {
        message: search_entries_message(cwd),
        cwd: trimmed(cwd),
        relative_path: None,
        query_length: Some(query_length),
        failure: Some("search_index_search_failed".to_owned()),
        cause: cause.map(str::to_owned),
    }
}

pub fn search_contents_error(cwd: &str, query_length: u64, cause: Option<&str>) -> ProjectError {
    ProjectError {
        message: search_contents_message(cwd),
        cwd: trimmed(cwd),
        relative_path: None,
        query_length: Some(query_length),
        failure: Some("search_index_search_failed".to_owned()),
        cause: cause.map(str::to_owned),
    }
}

pub fn read_file_error(cwd: &str, relative_path: &str, cause: Option<&str>) -> ProjectError {
    ProjectError {
        message: read_file_message(relative_path, cwd),
        cwd: trimmed(cwd),
        relative_path: Some(relative_path.to_owned()),
        query_length: None,
        failure: Some("operation_failed".to_owned()),
        cause: cause.map(str::to_owned),
    }
}

/// Erro antigo só com `message`. O campo `query` não volta no valor decodificado.
pub fn decode_legacy_project_error(value: &Value) -> Result<ProjectError, String> {
    let message = value.get("message").and_then(Value::as_str).and_then(|text| trimmed(text)).ok_or("message")?;
    Ok(ProjectError {
        message,
        cwd: value.get("cwd").and_then(Value::as_str).and_then(trimmed),
        relative_path: value.get("relativePath").and_then(Value::as_str).filter(|text| !text.is_empty()).map(str::to_owned),
        query_length: value.get("queryLength").and_then(Value::as_u64),
        failure: value.get("failure").and_then(Value::as_str).map(str::to_owned),
        cause: value.get("cause").and_then(Value::as_str).map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mensagem_nao_carrega_segredo_e_espaco_do_caminho_fica() {
        let secret = "authorization: Bearer secret-token";
        let search = search_entries_error("/workspace", secret.len() as u64, Some("sensitive platform detail"));
        assert_eq!(search.message, "Failed to search workspace entries in '/workspace'.");
        assert!(!search.message.contains("Bearer"));
        assert!(!search.message.contains("sensitive"));
        assert_eq!(search.query_length, Some(secret.len() as u64));

        let read = read_file_error("/workspace", "src/index.ts", Some("sensitive platform detail"));
        assert_eq!(read.message, "Failed to read workspace file 'src/index.ts' in '/workspace'.");
        assert!(!read.message.contains("sensitive"));

        let contents = search_contents_error("/workspace", secret.len() as u64, Some("sensitive platform detail"));
        assert_eq!(contents.message, "Failed to search workspace contents in '/workspace'.");
        assert!(!contents.message.contains(secret));

        assert_eq!(project_relative_path(" report.txt").unwrap(), " report.txt");
        assert_eq!(project_relative_path("report.txt\t").unwrap(), "report.txt\t");
        assert!(project_relative_path("").is_err());

        let legacy = decode_legacy_project_error(&json!({"_tag": "ProjectSearchEntriesError", "message": "Legacy project search failure.", "query": "legacy sensitive query"})).unwrap();
        assert_eq!(legacy.message, "Legacy project search failure.");
        assert_eq!(legacy.cwd, None);
        assert_eq!(legacy.query_length, None);
        assert!(!format!("{legacy:?}").contains("legacy sensitive query"));
    }
}
