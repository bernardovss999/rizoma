//! Origem de imagem no markdown (`packages/client-runtime/src/markdownImages.ts`
//! e o classificador que ele reexporta de `packages/shared/src/markdownLinks.ts`).
//! Caminho de rede só carrega se estiver dentro do projeto: no Windows isso
//! dispara credencial NTLM no host nomeado.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownImageSource {
    Direct { uri: String },
    WorkspaceFile { path: String, relative: bool },
    Blocked,
}

pub fn markdown_image_source_fragment(source: &str) -> String {
    let normalized = normalize_markdown_link_destination(source);
    let hash_at = normalized.find('#');
    match hash_at {
        Some(index) => normalized[index..].to_owned(),
        None => String::new(),
    }
}

pub fn classify_markdown_image_source(value: Option<&str>, workspace_root: Option<&str>) -> MarkdownImageSource {
    let Some(value) = value else {
        return MarkdownImageSource::Blocked;
    };
    let source = normalize_markdown_link_destination(value);
    if source.is_empty() || source.starts_with('#') || source.starts_with('?') {
        return MarkdownImageSource::Blocked;
    }
    if is_direct_image_source(&source) {
        return MarkdownImageSource::Direct { uri: source };
    }
    let Some(path) = markdown_destination_host_path(&source) else {
        return MarkdownImageSource::Blocked;
    };
    if source.to_ascii_lowercase().starts_with("file:") {
        return host_file_source(&path, workspace_root);
    }
    if path.is_empty() {
        return MarkdownImageSource::Blocked;
    }
    if path.starts_with('/') || is_windows_absolute_path(&path) {
        return host_file_source(&path, workspace_root);
    }
    if is_uri_scheme(&path) || path.starts_with("~/") || path.starts_with("~\\") {
        return MarkdownImageSource::Blocked;
    }
    let Some(root) = workspace_root.filter(|root| !root.is_empty()) else {
        return MarkdownImageSource::Blocked;
    };
    MarkdownImageSource::WorkspaceFile {
        path: join_workspace_path(root, &path),
        relative: true,
    }
}

fn normalize_markdown_link_destination(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.starts_with('<') && trimmed.ends_with('>') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub(crate) fn markdown_destination_host_path(source: &str) -> Option<String> {
    if source.to_ascii_lowercase().starts_with("file:") {
        let target = parse_file_url_href(source)?;
        return Some(strip_slash_prefixed_windows_drive(&safe_decode(&target.path)));
    }
    let path = split_path_before_query_and_hash(source);
    Some(strip_slash_prefixed_windows_drive(&safe_decode(&path)))
}

fn split_path_before_query_and_hash(value: &str) -> String {
    let before_hash = value.split('#').next().unwrap_or(value);
    before_hash.split('?').next().unwrap_or(before_hash).to_owned()
}

fn host_file_source(path: &str, workspace_root: Option<&str>) -> MarkdownImageSource {
    if is_network_path(path) && workspace_relative_file_path(path, workspace_root).is_none() {
        MarkdownImageSource::Blocked
    } else {
        MarkdownImageSource::WorkspaceFile { path: path.to_owned(), relative: false }
    }
}

fn join_workspace_path(workspace_root: &str, relative_path: &str) -> String {
    let separator = if is_windows_absolute_path(workspace_root) { '\\' } else { '/' };
    let root = workspace_root.trim_end_matches(['\\', '/']);
    let path = relative_path.replace(['\\', '/'], &separator.to_string());
    let path = path.trim_start_matches(['\\', '/']);
    format!("{root}{separator}{path}")
}

fn is_direct_image_source(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    lower.starts_with("https:") || lower.starts_with("http:") || lower.starts_with("data:") || lower.starts_with("blob:") || source.starts_with("//")
}

fn is_uri_scheme(path: &str) -> bool {
    let mut chars = path.chars();
    let Some(first) = chars.next() else { return false };
    if !first.is_ascii_alphabetic() { return false }
    let mut saw_colon = false;
    for ch in chars {
        if ch == ':' { saw_colon = true; break; }
        if !(ch.is_ascii_alphanumeric() || ch == '+' || ch == '.' || ch == '-') { return false; }
    }
    saw_colon
}

fn is_windows_drive_path(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(letter) = chars.next() else { return false };
    if !letter.is_ascii_alphabetic() || chars.next() != Some(':') { return false }
    matches!(chars.next(), None | Some('/' | '\\'))
}

fn is_network_path(value: &str) -> bool {
    let mut chars = value.chars();
    matches!((chars.next(), chars.next()), (Some('\\' | '/'), Some('\\' | '/')))
}

fn is_windows_absolute_path(value: &str) -> bool {
    value.starts_with("\\\\") || is_windows_drive_path(value)
}

fn strip_slash_prefixed_windows_drive(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() >= 4 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' && (bytes[3] == b'/' || bytes[3] == b'\\') {
        path[1..].to_owned()
    } else {
        path.to_owned()
    }
}

fn workspace_relative_file_path(path: &str, workspace_root: Option<&str>) -> Option<String> {
    let workspace_root = workspace_root.filter(|root| !root.is_empty())?;
    let case_insensitive = is_windows_absolute_path(&strip_slash_prefixed_windows_drive(workspace_root))
        || (is_network_path(workspace_root) && path.starts_with("\\\\"));
    let normalized_path = if case_insensitive {
        strip_slash_prefixed_windows_drive(&path.replace('\\', "/"))
    } else {
        path.to_owned()
    };
    let normalized_root = {
        let root = if case_insensitive {
            strip_slash_prefixed_windows_drive(&workspace_root.replace('\\', "/"))
        } else {
            workspace_root.to_owned()
        };
        root.trim_end_matches('/').to_owned()
    };
    let path_for_compare = if case_insensitive { normalized_path.to_ascii_lowercase() } else { normalized_path.clone() };
    let root_for_compare = if case_insensitive { normalized_root.to_ascii_lowercase() } else { normalized_root.clone() };
    if path_for_compare.trim_end_matches('/') == root_for_compare { return Some(".".into()); }
    let prefix = format!("{root_for_compare}/");
    if !path_for_compare.starts_with(&prefix) { return None; }
    let relative = normalized_path[normalized_root.len() + 1..].to_owned();
    let mut depth: i32 = 0;
    for segment in relative.split('/') {
        if segment == ".." { depth -= 1; }
        else if !segment.is_empty() && segment != "." { depth += 1; }
        if depth < 0 { return None; }
    }
    Some(relative)
}

/// `file:` no formato que `new URL` entrega ao T3. `%` incompleto no host não parseia.
fn parse_file_url_href(href: &str) -> Option<FileUrl> {
    if href.len() != href.trim().len() { return None; }
    let bytes = href.as_bytes();
    if bytes.len() < 5 || !href[..4].eq_ignore_ascii_case("file") || bytes[4] != b':' { return None; }
    let after = &href[5..];
    let (before_hash, hash) = match after.find('#') {
        Some(index) => (&after[..index], &after[index..]),
        None => (after, ""),
    };
    let before_query = before_hash.split('?').next().unwrap_or(before_hash);
    let (host, pathname) = if let Some(authority) = before_query.strip_prefix("//") {
        match authority.find('/') {
            Some(index) => (&authority[..index], &authority[index..]),
            None => (authority, "/"),
        }
    } else if before_query.starts_with('/') {
        ("", before_query)
    } else {
        ("", before_query)
    };
    let host = percent_decode(host).ok()?;
    let host_lower = host.to_ascii_lowercase();
    let path = if host_lower.is_empty() || host_lower == "localhost" {
        pathname.to_owned()
    } else {
        format!("\\\\{host_lower}{}", pathname.replace('/', "\\"))
    };
    let _ = hash;
    if path.is_empty() { return None; }
    Some(FileUrl { path: strip_slash_prefixed_windows_drive(&path) })
}

struct FileUrl {
    path: String,
}

fn safe_decode(value: &str) -> String {
    percent_decode(value).unwrap_or_else(|_| value.to_owned())
}

fn percent_decode(input: &str) -> Result<String, ()> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() { return Err(()); }
            let high = hex_digit(bytes[index + 1]).ok_or(())?;
            let low = hex_digit(bytes[index + 2]).ok_or(())?;
            out.push((high << 4) | low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).map_err(|_| ())
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragmento_fica_depois_da_ancora() {
        assert_eq!(markdown_image_source_fragment(" <shot.png#fig> "), "#fig");
        assert_eq!(markdown_image_source_fragment("shot.png?x=1"), "");
    }
}
