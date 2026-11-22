// A causa da navegação de pasta não entra na mensagem; o erro antigo só com texto continua válido.
use serde_json::json;

use crate::contratos::filesystem::{decode_filesystem_browse_error, filesystem_browse_error};

#[test]
fn erro_de_pasta_nao_vaza_a_causa() {
    let error = filesystem_browse_error("./src/mai", Some("/workspace"), "read_directory_failed", Some("sensitive filesystem detail"));
    assert_eq!(error.message, "Failed to browse filesystem path './src/mai' from '/workspace'.");
    assert!(!error.message.contains("sensitive"));
    assert_eq!(error.cause.as_deref(), Some("sensitive filesystem detail"));

    let legacy = decode_filesystem_browse_error(&json!({"_tag": "FilesystemBrowseError", "message": "Legacy filesystem browse failure."})).unwrap();
    assert_eq!(legacy.message, "Legacy filesystem browse failure.");
    assert_eq!(legacy.partial_path, None);
    assert_eq!(legacy.failure, None);
    assert!(decode_filesystem_browse_error(&json!({"message": "x", "failure": "invented"})).is_err());
}
