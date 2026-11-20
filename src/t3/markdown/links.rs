//! Links do Markdown: para onde cada `href` vai (navegador ou editor, com linha e coluna) e como as pastas do
//! projeto resolvem caminhos relativos, de Windows, UNC e `file://`.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/markdown-links.ts).

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    Browser(String),
    Editor { path: PathBuf, line: Option<u32>, column: Option<u32> },
}

pub(super) fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

pub(super) fn parse_fragment(fragment: &str) -> Option<(u32, Option<u32>)> {
    let value = fragment.strip_prefix('L')?;
    let (line, column) = value.split_once('C').map_or((value, None), |(l, c)| (l, Some(c)));
    let line = line.split('-').next()?.parse().ok()?;
    let column = column.map(str::parse).transpose().ok()?;
    Some((line, column))
}

pub(super) fn split_location(value: &str) -> (String, Option<u32>, Option<u32>) {
    let (path, fragment) = value.split_once('#').unwrap_or((value, ""));
    if let Some((line, column)) = parse_fragment(fragment) {
        return (path.to_string(), Some(line), column);
    }
    let Some((base, tail)) = path.rsplit_once(':') else { return (path.to_string(), None, None) };
    let Some(line_or_column) = tail.split('-').next().and_then(|n| n.parse::<u32>().ok()) else {
        return (path.to_string(), None, None);
    };
    if let Some((base, line)) = base.rsplit_once(':') {
        if let Ok(line) = line.parse::<u32>() {
            return (base.to_string(), Some(line), Some(line_or_column));
        }
    }
    (base.to_string(), Some(line_or_column), None)
}

pub(super) fn unc_share(value: &str) -> Option<String> {
    let normalized = value.replace('/', "\\");
    let rest = normalized.strip_prefix("\\\\")?;
    let mut parts = rest.split('\\').filter(|part| !part.is_empty());
    Some(format!("\\\\{}\\{}", parts.next()?, parts.next()?))
}

pub(super) fn same_unc_share(path: &str, cwd: &str) -> bool {
    match (unc_share(path), unc_share(cwd)) {
        (Some(path), Some(cwd)) => path.eq_ignore_ascii_case(&cwd),
        _ => false,
    }
}

pub(super) fn editor_target(raw_path: &str, fragment: &str, cwd: &str) -> Option<LinkTarget> {
    let decoded = percent_decode(raw_path)?;
    let (mut path, mut line, mut column) = split_location(&decoded);
    if let Some((fragment_line, fragment_column)) = parse_fragment(fragment) {
        line = Some(fragment_line);
        column = fragment_column;
    }
    if path.is_empty() || path.contains('@') {
        return None;
    }
    if path.starts_with('/') && path.as_bytes().get(2) == Some(&b':') {
        path.remove(0); // URI `file:///C:/...` na semântica de caminhos do Windows
    }
    if (path.starts_with("\\\\") || path.starts_with("//")) && !same_unc_share(&path, cwd) {
        return None;
    }
    let candidate = PathBuf::from(path.replace('/', std::path::MAIN_SEPARATOR_STR));
    let joined = if candidate.is_absolute() || unc_share(&path).is_some() {
        candidate
    } else {
        Path::new(cwd).join(candidate)
    };
    Some(LinkTarget::Editor { path: joined, line, column })
}

/// Converte links Markdown em destinos seguros. Links externos só abrem no navegador; arquivos locais podem incluir
/// posição (`:linha[:coluna]` ou `#LlinhaCcoluna`) e esquemas conhecidos de editor.
pub fn resolve_link_target(href: &str, cwd: &str) -> Option<LinkTarget> {
    let href = href.trim().trim_start_matches('<').trim_end_matches('>');
    if href.starts_with("//") && !href.starts_with("///") {
        let host = href[2..].split('/').next().unwrap_or("");
        if host.contains('.') || host.eq_ignore_ascii_case("localhost") {
            return Some(LinkTarget::Browser(format!("https:{href}")));
        }
        return editor_target(href, "", cwd);
    }
    let lower = href.to_ascii_lowercase();
    for scheme in ["http://", "https://", "mailto:"] {
        if lower.starts_with(scheme) {
            return Some(LinkTarget::Browser(href.to_string()));
        }
    }
    for scheme in ["cursor://file/", "vscode://file/", "vscode-insiders://file/"] {
        if lower.starts_with(scheme) {
            let path = &href[scheme.len()..];
            if path.starts_with('/') && !path.starts_with("/C:") && !path.starts_with("/c:") {
                return None;
            }
            return editor_target(path, "", cwd);
        }
    }
    if lower.starts_with("file://") {
        let rest = &href[7..];
        let (host, path) = if rest.starts_with('/') {
            ("", rest)
        } else {
            let slash = rest.find('/')?;
            (&rest[..slash], &rest[slash..])
        };
        let raw_path = if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
            path
        } else {
            if host.contains('@') { return None; }
            // Arquivos remotos só são locais quando pertencem ao mesmo compartilhamento UNC do projeto.
            return editor_target(&format!("//{host}{path}"), "", cwd);
        };
        return editor_target(raw_path, "", cwd);
    }
    if href.starts_with('#') {
        return None;
    }
    if let Some((head, tail)) = href.split_once(':') {
        let is_drive = head.len() == 1 && tail.starts_with(['/', '\\']);
        let is_scheme = !head.contains(['/', '\\']) && !head.contains('.') && head.chars().all(|c| c.is_ascii_alphabetic());
        if is_scheme && !is_drive {
            return None;
        }
    }
    let drive_path = href.as_bytes().get(1) == Some(&b':')
        && href.as_bytes().get(2).is_some_and(|c| *c == b'/' || *c == b'\\');
    if href.starts_with('/') && !href.starts_with("//") && !drive_path && !Path::new(href).is_absolute() {
        return None; // rota de uma aplicação web, sem caminho de disco completo
    }
    let first = href.split(['/', '\\']).next().unwrap_or("");
    if !href.starts_with(['.', '/', '\\', '~']) && (first.contains('.') || href.contains('@')) {
        return None;
    }
    editor_target(href, "", cwd)
}
