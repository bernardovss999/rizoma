//! URLs relativas de ativo e de upload do T3 (`packages/contracts/src/assets.ts`).
//! Só o caminho da própria rota passa. `data:`, arquivo local e outro host ficam de fora.
//! A pasta da worktree nova é nula no pedido: o app escolhe (`rpc.ts`).

use serde_json::Value;

fn token(segment: &str) -> bool {
    !segment.is_empty() && segment.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-')
}

fn is_dot_token(text: &str) -> bool {
    text == "." || text.eq_ignore_ascii_case("%2e")
}

/// O nome inteiro é um ou dois de `.` / `%2e`. Três seguidos ainda passam, como no T3.
fn filename_is_dots(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut parts = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'.' {
            parts.push(".");
            index += 1;
            continue;
        }
        if index + 3 <= bytes.len() && bytes[index] == b'%' && bytes[index + 1] == b'2' && (bytes[index + 2] == b'e' || bytes[index + 2] == b'E') {
            parts.push("%2e");
            index += 3;
            continue;
        }
        return false;
    }
    matches!(parts.len(), 1 | 2) && parts.iter().all(|part| is_dot_token(part) || *part == ".")
}

pub fn asset_relative_url_ok(url: &str) -> bool {
    if url.len() > 4096 {
        return false;
    }
    let Some(rest) = url.strip_prefix("/api/assets/") else {
        return false;
    };
    let Some((id, name)) = rest.split_once('/') else {
        return false;
    };
    if id == "." || id == ".." || !token(id) || name.is_empty() || filename_is_dots(name) {
        return false;
    }
    name.chars().all(|ch| ch != '/' && ch != '\\' && ch != '?' && ch != '#' && !ch.is_whitespace())
}

pub fn upload_relative_url_ok(url: &str) -> bool {
    if url.len() > 4096 {
        return false;
    }
    let Some(id) = url.strip_prefix("/api/attachments/upload/") else {
        return false;
    };
    id != "." && id != ".." && token(id) && !id.contains('/')
}

/// `path: null` deixa a pasta com o app. Qualquer caminho vindo de fora é recusado.
pub fn server_chooses_worktree_folder(path: &Value) -> bool {
    path.is_null()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn so_a_rota_propria_passa_e_a_pasta_da_worktree_e_nula() {
        assert!(asset_relative_url_ok("/api/assets/token.sig/my%20file.png"));
        assert!(upload_relative_url_ok("/api/attachments/upload/token.sig"));
        for url in ["data:text/plain,hello", "file:///tmp/document", "https://other.example/document", "//other.example/document", "/api/assets/token/../../../other"] {
            assert!(!asset_relative_url_ok(url), "{url}");
            assert!(!upload_relative_url_ok(url), "{url}");
        }
        assert!(server_chooses_worktree_folder(&Value::Null));
        assert!(!server_chooses_worktree_folder(&json!("/repo/.git/hooks")));
    }
}
