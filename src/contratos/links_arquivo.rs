//! Links de arquivo do T3 (`packages/shared/src/fileLinks.ts`).
//! O índice do caminho é o do JavaScript (unidade UTF-16) quando o texto não é ASCII.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePathPosition {
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub end_line: Option<u32>,
}

pub fn parse_file_url_href(href: &str, local_hostname: Option<&str>) -> Option<(String, String)> {
    let href = href.trim();
    let hash_at = href.find('#');
    let (before, hash) = match hash_at {
        Some(index) => (&href[..index], &href[index..]),
        None => (href, ""),
    };
    let lower = before.to_ascii_lowercase();
    let rest = lower.strip_prefix("file:").map(|_| &before["file:".len()..])?;
    if !rest.starts_with("//") {
        return None;
    }
    let after = &rest[2..];
    let (host, path) = match after.find('/') {
        Some(index) => (&after[..index], &after[index..]),
        None => (after, ""),
    };
    if host.contains('%') || path.is_empty() {
        return None;
    }
    let host_key = host.to_lowercase();
    let local_key = local_hostname.map(|name| name.to_lowercase());
    let local = host_key.is_empty() || host_key == "localhost" || local_key.as_deref() == Some(host_key.as_str());
    let path = if local {
        path.to_owned()
    } else {
        format!("\\\\{host}{}", path.replace('/', "\\"))
    };
    Some((strip_slash_prefixed_windows_drive(&path), hash.to_owned()))
}

pub fn split_file_path_position(path: &str, hash: &str) -> FilePathPosition {
    if let Some(found) = suffix_match(path) {
        return position_from(path, found, true);
    }
    if let Some(found) = hash_match(hash) {
        return position_from(path, found, false);
    }
    FilePathPosition { path: path.to_owned(), line: None, column: None, end_line: None }
}

pub fn format_file_path_position(position: &FilePathPosition) -> String {
    let Some(line) = position.line.filter(|line| *line > 0) else {
        return position.path.clone();
    };
    match position.column.filter(|column| *column > 0) {
        Some(column) => format!("{}:{line}:{column}", position.path),
        None => format!("{}:{line}", position.path),
    }
}

pub fn resolve_path_link_target(raw_path: &str, cwd: &str) -> String {
    let position = split_file_path_position(raw_path, "");
    let path = position.path.as_str();
    let resolved = if path.starts_with("~/") || (is_windows_path_style(cwd) && path.starts_with("~\\")) {
        match infer_home(cwd) {
            Some(home) => {
                let separator = if is_windows_path_style(&home) { '\\' } else { '/' };
                join_path(&home, &path[2..], separator)
            }
            None => path.to_owned(),
        }
    } else if !is_absolute_path(path) {
        let separator = if is_windows_path_style(cwd) { '\\' } else { '/' };
        let next = strip_dot_slash(path);
        join_path(cwd, &next, separator)
    } else {
        path.to_owned()
    };
    format_file_path_position(&FilePathPosition { path: resolved, ..position })
}

pub fn parent_suffixes(paths: &[&str]) -> Vec<(String, String)> {
    parent_suffixes_counted(paths).0
}

pub fn parent_suffixes_counted(paths: &[&str]) -> (Vec<(String, String)>, usize) {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for file_path in paths {
        let normalized = file_path.replace('\\', "/");
        let segments: Vec<&str> = normalized.split('/').filter(|segment| !segment.is_empty()).collect();
        let Some(basename) = segments.last() else { continue };
        if let Some((_, group)) = groups.iter_mut().find(|(name, _)| name == basename) {
            if !group.contains(&normalized) {
                group.push(normalized);
            }
        } else {
            groups.push(((*basename).to_owned(), vec![normalized]));
        }
    }

    let mut joins = 0usize;
    let mut suffixes = Vec::new();
    for (_, unique_paths) in &groups {
        if unique_paths.len() < 2 {
            continue;
        }
        let parents: Vec<Vec<&str>> = unique_paths
            .iter()
            .map(|file_path| {
                let segments: Vec<&str> = file_path.split('/').filter(|segment| !segment.is_empty()).collect();
                segments[..segments.len().saturating_sub(1)].to_vec()
            })
            .collect();
        let mut suffix_counts: Vec<(String, usize)> = Vec::new();
        for segments in &parents {
            for depth in 1..=segments.len() {
                let suffix = segments[segments.len() - depth..].join("/");
                joins += 1;
                if let Some((_, count)) = suffix_counts.iter_mut().find(|(key, _)| key == &suffix) {
                    *count += 1;
                } else {
                    suffix_counts.push((suffix, 1));
                }
            }
        }
        for (file_path, segments) in unique_paths.iter().zip(parents) {
            if segments.is_empty() {
                continue;
            }
            let mut resolved_depth = segments.len();
            for depth in 1..=segments.len() {
                let candidate = segments[segments.len() - depth..].join("/");
                joins += 1;
                let count = suffix_counts.iter().find(|(key, _)| key == &candidate).map(|(_, count)| *count);
                if count == Some(1) {
                    resolved_depth = depth;
                    break;
                }
            }
            let suffix_depth = segments.len().min(resolved_depth.max(2));
            let suffix = segments[segments.len() - suffix_depth..].join("/");
            joins += 1;
            suffixes.push((file_path.clone(), suffix));
        }
    }
    (suffixes, joins)
}

pub fn file_link_label(file: &FilePathPosition, suffixes: &[(String, String)]) -> String {
    let key = file.path.replace('\\', "/");
    let suffix = suffixes.iter().find(|(path, _)| path == &key).map(|(_, suffix)| suffix.as_str());
    let line = file.line.filter(|line| *line > 0).map(|line| match file.end_line {
        Some(end) if end > line => format!("L{line}–{end}"),
        _ => match file.column.filter(|column| *column > 0) {
            Some(column) => format!("L{line}:C{column}"),
            None => format!("L{line}"),
        },
    });
    let mut parts = vec![file_basename(&file.path)];
    if let Some(suffix) = suffix {
        parts.push(suffix.to_owned());
    }
    if let Some(line) = line {
        parts.push(line);
    }
    // Nomes do macOS podem vir em NFD: o rótulo mostra a forma composta (T3 #39610).
    crate::contratos::navegacao_pastas::nfc(&parts.join(" · "))
}

fn position_from(path: &str, found: (usize, u32, Option<u32>, Option<u32>), strip: bool) -> FilePathPosition {
    let (mark, line, column, end_line) = found;
    let kept = if strip { path[..mark].to_owned() } else { path.to_owned() };
    FilePathPosition {
        path: kept,
        line: (line > 0).then_some(line),
        column: column.filter(|column| *column > 0),
        end_line: end_line.filter(|end| line > 0 && *end > line),
    }
}

fn suffix_match(path: &str) -> Option<(usize, u32, Option<u32>, Option<u32>)> {
    path.char_indices().find_map(|(index, char)| {
        if char != ':' {
            return None;
        }
        parse_suffix(&path[index..]).map(|parsed| (index, parsed.0, parsed.1, parsed.2))
    })
}

fn parse_suffix(tail: &str) -> Option<(u32, Option<u32>, Option<u32>)> {
    let rest = tail.strip_prefix(':')?;
    let (line, rest) = take_digits(rest)?;
    if rest.is_empty() {
        return Some((line, None, None));
    }
    if let Some(column_rest) = rest.strip_prefix(':') {
        let (column, leftover) = take_digits(column_rest)?;
        return leftover.is_empty().then_some((line, Some(column), None));
    }
    if let Some(end_rest) = rest.strip_prefix('-') {
        let (end, leftover) = take_digits(end_rest)?;
        return leftover.is_empty().then_some((line, None, Some(end)));
    }
    None
}

fn hash_match(hash: &str) -> Option<(usize, u32, Option<u32>, Option<u32>)> {
    let rest = hash.strip_prefix('#')?.strip_prefix(['L', 'l'])?;
    let (line, rest) = take_digits(rest)?;
    if rest.is_empty() {
        return Some((0, line, None, None));
    }
    if let Some(column_rest) = rest.strip_prefix(['C', 'c']) {
        let (column, leftover) = take_digits(column_rest)?;
        return leftover.is_empty().then_some((0, line, Some(column), None));
    }
    if let Some(end_rest) = rest.strip_prefix('-') {
        let end_rest = end_rest.strip_prefix(['L', 'l']).unwrap_or(end_rest);
        let (end, leftover) = take_digits(end_rest)?;
        return leftover.is_empty().then_some((0, line, None, Some(end)));
    }
    None
}

fn take_digits(value: &str) -> Option<(u32, &str)> {
    let count = value.chars().take_while(|char| char.is_ascii_digit()).count();
    if count == 0 {
        return None;
    }
    let (digits, rest) = value.split_at(count);
    Some((digits.parse().ok()?, rest))
}

fn strip_slash_prefixed_windows_drive(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() >= 4 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' && matches!(bytes[3], b'/' | b'\\') {
        return path[1..].to_owned();
    }
    path.to_owned()
}

fn is_windows_drive(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes.len() == 2 || matches!(bytes[2], b'/' | b'\\'))
}

fn is_unc(value: &str) -> bool {
    value.starts_with("\\\\")
}

fn is_windows_absolute(value: &str) -> bool {
    is_unc(value) || is_windows_drive(value)
}

fn is_windows_path_style(value: &str) -> bool {
    is_windows_absolute(value) || value.as_bytes().windows(3).any(|window| window[0].is_ascii_alphabetic() && window[1] == b':' && window[2] == b'\\')
}

fn is_absolute_path(value: &str) -> bool {
    value.starts_with('/') || is_windows_absolute(value)
}

fn join_path(base: &str, next: &str, separator: char) -> String {
    let clean = base.trim_end_matches(['\\', '/']);
    if separator == '\\' {
        format!("{clean}\\{}", next.replace('/', "\\"))
    } else {
        format!("{clean}/{}", next.trim_start_matches('/'))
    }
}

fn strip_dot_slash(path: &str) -> String {
    let mut rest = path;
    while let Some(next) = rest.strip_prefix("./") {
        rest = next;
    }
    rest.to_owned()
}

fn infer_home(cwd: &str) -> Option<String> {
    if let Some(name) = cwd.strip_prefix("/Users/").and_then(|rest| rest.split('/').next()) {
        if !name.is_empty() {
            return Some(format!("/Users/{name}"));
        }
    }
    if let Some(name) = cwd.strip_prefix("/home/").and_then(|rest| rest.split('/').next()) {
        if !name.is_empty() {
            return Some(format!("/home/{name}"));
        }
    }
    let lower = cwd.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'/' | b'\\') {
        let marker = if bytes[2] == b'\\' { "\\users\\" } else { "/users/" };
        if let Some(at) = lower.find(marker) {
            if at == 2 {
                let after = &cwd[at + marker.len()..];
                let name_len = after.find(['\\', '/']).unwrap_or(after.len());
                if name_len > 0 {
                    return Some(cwd[..at + marker.len() + name_len].to_owned());
                }
            }
        }
    }
    None
}

fn file_basename(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return path.to_owned();
    }
    let slash = trimmed.rfind(['/', '\\']).map(|index| index + 1).unwrap_or(0);
    trimmed[slash..].to_owned()
}
