//! Citação de arquivo do Codex vira link Markdown (`codexFileCitations.ts`).

pub struct CodexFileCitation {
    pub path: String,
    pub href: String,
    pub label: String,
    pub line_range_start: Option<u64>,
}

fn positive_integer(value: Option<&str>) -> Option<u64> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    let parsed: u64 = value.parse().ok()?;
    if parsed > 0 && parsed <= (1u64 << 53) - 1 { Some(parsed) } else { None }
}

fn citation_label(path: &str) -> String {
    let normalized = path.replace('\\', "/").trim_end_matches('/').to_owned();
    match normalized.rfind('/') {
        Some(index) => {
            let name = &normalized[index + 1..];
            if name.is_empty() { normalized } else { name.to_owned() }
        }
        None => {
            if normalized.is_empty() { "File".to_owned() } else { normalized }
        }
    }
}

fn name_char(c: char, allow_at: bool) -> bool {
    c.is_alphanumeric() || "._$+()[]-".contains(c) || (allow_at && c == '@')
}

fn name_token(text: &str, allow_at: bool) -> Option<usize> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if !name_char(first, allow_at) {
        return None;
    }
    let mut bytes = first.len_utf8();
    for c in chars {
        if name_char(c, allow_at) {
            bytes += c.len_utf8();
        } else {
            break;
        }
    }
    Some(bytes)
}

fn spaced_names(text: &str, allow_at: bool) -> Option<usize> {
    let mut used = name_token(text, allow_at)?;
    loop {
        let rest = &text[used..];
        let Some(stripped) = rest.strip_prefix(' ') else { return Some(used) };
        let Some(more) = name_token(stripped, allow_at) else { return Some(used) };
        used += 1 + more;
    }
}

fn looks_like_relative_file(destination: &str) -> bool {
    if destination.starts_with("./") || destination.starts_with("../") || destination.starts_with("~/") {
        return true;
    }
    let mut rest = destination;
    let mut folders = 0;
    while let Some(used) = spaced_names(rest, true) {
        let after = &rest[used..];
        if after.starts_with('/') {
            folders += 1;
            rest = &after[1..];
            continue;
        }
        return folders > 0 && (after.is_empty() || position_suffix(after));
    }
    false
}

fn position_suffix(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(':') else { return false };
    let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return false;
    }
    let after = &rest[digits..];
    after.is_empty() || after.strip_prefix(':').is_some_and(|value| value.chars().all(|c| c.is_ascii_digit()) && !value.is_empty())
        || after.strip_prefix('-').is_some_and(|value| value.chars().all(|c| c.is_ascii_digit()) && !value.is_empty())
}

fn bare_file_name(destination: &str) -> bool {
    let Some(dot) = destination.rfind('.') else { return false };
    if destination[..dot].contains('/') || destination[dot..].contains('/') {
        return false;
    }
    let stem = &destination[..dot];
    let ext = &destination[dot + 1..];
    !stem.is_empty()
        && !ext.is_empty()
        && stem.chars().all(|c| name_char(c, false) || c == ' ')
        && ext.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

fn recognized_destination(destination: &str, original: &str) -> bool {
    let scheme = original.split_once(':').is_some_and(|(head, _)| {
        !head.is_empty() && head.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && head.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    });
    original.starts_with(['/', '\\']) || scheme || looks_like_relative_file(destination) || bare_file_name(destination)
}

fn markdown_destination_path(path: &str) -> String {
    let mut destination = String::new();
    for c in path.chars() {
        match c {
            '%' => destination.push_str("%25"),
            '#' => destination.push_str("%23"),
            '?' => destination.push_str("%3F"),
            _ => destination.push(c),
        }
    }
    if recognized_destination(&destination, path) { destination } else { format!("./{destination}") }
}

pub fn resolve_codex_file_citation(path: Option<&str>, line_range_start: Option<&str>) -> Option<CodexFileCitation> {
    let path = path?.trim();
    if path.is_empty() {
        return None;
    }
    let line = positive_integer(line_range_start);
    let destination = markdown_destination_path(path);
    let href = match line {
        Some(line) => format!("{destination}#L{line}"),
        None => destination,
    };
    Some(CodexFileCitation { path: path.to_owned(), href, label: citation_label(path), line_range_start: line })
}

fn escape_label(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if "\\[]*_`<&".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn escape_destination(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '\\' => out.push_str("%5C"),
            '&' => out.push_str("%26"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            _ => out.push(c),
        }
    }
    out
}

pub fn codex_file_citation_markdown(citation: &CodexFileCitation) -> String {
    format!("[{}](<{}>)", escape_label(&citation.label), escape_destination(&citation.href))
}
