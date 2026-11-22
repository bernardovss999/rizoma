// URL de ativo ou upload fora da rota própria não passa; a worktree nova não aceita pasta vinda de fora.
use crate::contratos::ativos::{asset_relative_url_ok, server_chooses_worktree_folder, upload_relative_url_ok};
use serde_json::{json, Value};

#[test]
fn url_de_ativo_fora_da_rota() {
    assert!(asset_relative_url_ok("/api/assets/token.sig/my%20file.png"));
    assert!(upload_relative_url_ok("/api/attachments/upload/token.sig"));
    for url in ["data:text/plain,hello", "file:///tmp/document", "https://other.example/document", "//other.example/document", "/api/assets/token/../../../other"] {
        assert!(!asset_relative_url_ok(url), "{url}");
        assert!(!upload_relative_url_ok(url), "{url}");
    }
    assert!(server_chooses_worktree_folder(&Value::Null));
    assert!(!server_chooses_worktree_folder(&json!("/repo/.git/hooks")));
}
