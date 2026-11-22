// A busca do projeto guarda o tamanho da consulta, não o texto, e o espaço do caminho relativo fica.
use crate::contratos::projeto::{decode_legacy_project_error, project_relative_path, read_file_error, search_contents_error, search_entries_error};
use serde_json::json;

#[test]
fn busca_de_projeto_nao_vaza_o_segredo() {
    let secret = "authorization: Bearer secret-token";
    let search = search_entries_error("/workspace", secret.len() as u64, Some("sensitive platform detail"));
    assert_eq!(search.message, "Failed to search workspace entries in '/workspace'.");
    assert!(!search.message.contains("Bearer"));
    assert!(!search.message.contains("sensitive"));
    assert_eq!(search.query_length, Some(secret.len() as u64));

    let contents = search_contents_error("/workspace", secret.len() as u64, Some("sensitive platform detail"));
    assert_eq!(contents.message, "Failed to search workspace contents in '/workspace'.");
    assert!(!contents.message.contains(secret));

    let read = read_file_error("/workspace", "src/index.ts", Some("sensitive platform detail"));
    assert_eq!(read.message, "Failed to read workspace file 'src/index.ts' in '/workspace'.");
    assert_eq!(read.relative_path.as_deref(), Some("src/index.ts"));

    for path in [" ", " report.txt", "report.txt\t"] {
        assert_eq!(project_relative_path(path).unwrap(), path);
    }
    assert!(project_relative_path("").is_err());

    let legacy = decode_legacy_project_error(&json!({"_tag": "ProjectSearchEntriesError", "message": "Legacy project search failure.", "query": "legacy sensitive query"})).unwrap();
    assert_eq!(legacy.message, "Legacy project search failure.");
    assert_eq!(legacy.cwd, None);
    assert_eq!(legacy.query_length, None);
}
