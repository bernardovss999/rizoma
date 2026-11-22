//! URL remota no formato SSH do Git.
//! Espelha `packages/shared/src/sourceControl.ts`.
//!
//! `host:caminho` sem usuário também é SSH. Uma letra antes dos dois-pontos é
//! unidade do Windows, e `::` é um remote helper.

pub fn userless_scp_remote_host(remote_url: &str) -> Option<String> {
    let trimmed = remote_url.trim();
    let bytes = trimmed.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if matches!(byte, b'@' | b':' | b'/' | b'\\' | b' ' | b'\t' | b'\n' | b'\r') {
            break;
        }
        index += 1;
    }
    if index < 2 || index >= bytes.len() || bytes[index] != b':' {
        return None;
    }
    if bytes.get(index + 1) == Some(&b':') {
        return None;
    }
    let host = trimmed[..index].to_owned();
    let mut rest = &trimmed[index + 1..];
    if let Some(stripped) = rest.strip_prefix('/') {
        rest = stripped;
    }
    let mut segments: Vec<&str> = rest.split('/').collect();
    if segments.last() == Some(&"") {
        segments.pop();
    }
    if segments.is_empty()
        || segments.iter().any(|segment| segment.is_empty() || segment.chars().any(char::is_whitespace))
    {
        return None;
    }
    Some(host)
}

pub fn is_ssh_remote_url(remote_url: &str) -> bool {
    let trimmed = remote_url.trim();
    scp_with_user(trimmed) || trimmed.to_ascii_lowercase().starts_with("ssh://") || userless_scp_remote_host(trimmed).is_some()
}

fn scp_with_user(trimmed: &str) -> bool {
    let bytes = trimmed.as_bytes();
    let mut index = 0;
    if index >= bytes.len() {
        return false;
    }
    while index < bytes.len() {
        let byte = bytes[index];
        if !(byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')) {
            break;
        }
        index += 1;
    }
    if index == 0 || bytes.get(index) != Some(&b'@') {
        return false;
    }
    index += 1;
    let host_start = index;
    while index < bytes.len() && bytes[index] != b':' && bytes[index] != b'/' {
        index += 1;
    }
    index > host_start && bytes.get(index) == Some(&b':')
}
