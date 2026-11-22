//! Imagens geradas no markdown (`packages/shared/src/generatedImageMarkdown.ts`).
//! Sem parser CommonMark: varredura por linha cobre cercas, código em linha, escape,
//! imagem em linha e por referência, comentário HTML e bloco `<pre|script|style|textarea>`.
//! Contêineres (citação, lista) não são entendidos: parcial.
use super::imagens_markdown::markdown_destination_host_path;
use std::collections::{HashMap, HashSet};

fn is_drive(v: &str) -> bool {
    let b = v.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || b[2] == b'/' || b[2] == b'\\')
}

fn is_unc(v: &str) -> bool {
    v.starts_with("\\\\")
}

fn trim_trailing_separators(value: &str) -> String {
    let b = value.as_bytes();
    let drive_root = b.len() == 3 && is_drive(value) && b[2] != b':';
    if value.is_empty() || value == "/" || value == "\\" || drive_root {
        return value.to_owned();
    }
    let trimmed = if value.starts_with('/') { value.trim_end_matches('/') } else { value.trim_end_matches(['\\', '/']) };
    if trimmed.is_empty() {
        return value.to_owned();
    }
    let t = trimmed.as_bytes();
    if t.len() == 2 && t[0].is_ascii_alphabetic() && t[1] == b':' {
        return format!("{trimmed}\\");
    }
    trimmed.to_owned()
}

pub fn normalize_project_path_for_comparison(value: &str) -> String {
    let normalized = trim_trailing_separators(value.trim());
    if is_drive(&normalized) || is_unc(&normalized) {
        normalized.replace('/', "\\").to_lowercase()
    } else {
        normalized
    }
}

pub fn image_embed(path: &str) -> String {
    let destination = if is_drive(path) {
        path.replace('\\', "/")
    } else if is_unc(path) {
        format!("file:{}", path.replace('\\', "/"))
    } else {
        path.to_owned()
    };
    let mut out = String::new();
    for ch in destination.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '?' => out.push_str("%3F"),
            '#' => out.push_str("%23"),
            '&' => out.push_str("%26"),
            '\\' => out.push_str("%5C"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            '<' | '>' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    format!("![](<{out}>)")
}

fn fence_open(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let ch = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let run = rest.chars().take_while(|c| *c == ch).count();
    (run >= 3).then(|| rest[..run].to_owned())
}

fn fence_closes(line: &str, open: &str) -> bool {
    let Some(run) = fence_open(line) else { return false };
    let same_char = run.chars().next() == open.chars().next();
    same_char && run.len() >= open.len() && line.trim_start_matches(' ')[run.len()..].trim_matches([' ', '\t']).is_empty()
}

fn html_block_tag(line: &str) -> Option<&'static str> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = line[indent..].to_ascii_lowercase();
    let after = rest.strip_prefix('<')?;
    for tag in ["script", "pre", "style", "textarea"] {
        if let Some(tail) = after.strip_prefix(tag) {
            if tail.is_empty() || tail.starts_with(|c: char| c.is_whitespace() || c == '>') {
                return Some(tag);
            }
        }
    }
    None
}

fn closes_html_tag(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["</script>", "</pre>", "</style>", "</textarea>"].iter().any(|t| lower.contains(t))
}

enum Open {
    None,
    Fence(String),
    Comment,
    Html(&'static str),
}

fn scan_blocks(text: &str, mut on_line: impl FnMut(&str, bool)) -> Open {
    let mut state = Open::None;
    for line in text.split('\n').map(|l| l.trim_end_matches('\r')) {
        match &state {
            Open::Fence(open) => {
                let closes = fence_closes(line, open);
                on_line(line, true);
                if closes {
                    state = Open::None;
                }
            }
            Open::Comment => {
                on_line(line, true);
                if line.contains("-->") {
                    state = Open::None;
                }
            }
            Open::Html(_) => {
                on_line(line, true);
                if closes_html_tag(line) {
                    state = Open::None;
                }
            }
            Open::None => {
                let indent = line.len() - line.trim_start_matches(' ').len();
                if let Some(run) = fence_open(line) {
                    state = Open::Fence(run);
                    on_line(line, true);
                } else if let Some(tag) = html_block_tag(line) {
                    on_line(line, true);
                    if !closes_html_tag(line) {
                        state = Open::Html(tag);
                    }
                } else if indent <= 3 && line[indent..].starts_with("<!--") {
                    on_line(line, true);
                    if !line.contains("-->") {
                        state = Open::Comment;
                    }
                } else {
                    on_line(line, false);
                }
            }
        }
    }
    state
}

fn unclosed_block_end(text: &str) -> Option<String> {
    match scan_blocks(text, |_, _| {}) {
        Open::Fence(run) => text.contains('\n').then_some(run),
        Open::Comment => Some("-->".into()),
        Open::Html(tag) => Some(format!("</{tag}>")),
        Open::None => None,
    }
}

fn drop_escapes(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(|n| n.is_ascii_punctuation()) {
            continue;
        }
        out.push(c);
    }
    out
}

fn normalize_label(label: &str) -> String {
    drop_escapes(label).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn unescape_destination(raw: &str) -> String {
    if is_drive(raw) || is_unc(raw) {
        raw.to_owned()
    } else {
        drop_escapes(raw)
    }
}

fn read_bracket(chars: &[char], open: usize) -> Option<(String, usize)> {
    let mut depth = 0;
    let mut i = open;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((chars[open + 1..i].iter().collect(), i));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn read_inline_destination(chars: &[char], open: usize) -> Option<(String, usize)> {
    let mut i = open + 1;
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    let mut dest = String::new();
    if chars.get(i) == Some(&'<') {
        i += 1;
        while i < chars.len() && chars[i] != '>' {
            if chars[i] == '\\' && i + 1 < chars.len() {
                dest.push('\\');
                i += 1;
            }
            dest.push(chars[i]);
            i += 1;
        }
        chars.get(i)?;
        i += 1;
    } else {
        let mut depth = 0;
        while i < chars.len() && !chars[i].is_whitespace() {
            match chars[i] {
                '(' => depth += 1,
                ')' if depth == 0 => break,
                ')' => depth -= 1,
                _ => {}
            }
            dest.push(chars[i]);
            i += 1;
        }
    }
    while i < chars.len() && chars[i] != ')' {
        i += 1;
    }
    (i < chars.len()).then_some((dest, i))
}

enum Found {
    Direct(String),
    Reference(String),
}

fn scan_line(line: &str, found: &mut Vec<Found>) {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '`' => {
                let run = chars[i..].iter().take_while(|c| **c == '`').count();
                let mut j = i + run;
                let mut closed = None;
                while j < chars.len() {
                    if chars[j] == '`' {
                        let r = chars[j..].iter().take_while(|c| **c == '`').count();
                        if r == run {
                            closed = Some(j + r - 1);
                            break;
                        }
                        j += r;
                    } else {
                        j += 1;
                    }
                }
                i = closed.unwrap_or(i + run - 1);
            }
            '!' if chars.get(i + 1) == Some(&'[') => {
                if let Some((alt, close)) = read_bracket(&chars, i + 1) {
                    match chars.get(close + 1) {
                        Some('(') => {
                            if let Some((dest, end)) = read_inline_destination(&chars, close + 1) {
                                found.push(Found::Direct(dest));
                                i = end;
                            }
                        }
                        Some('[') => {
                            if let Some((label, end)) = read_bracket(&chars, close + 1) {
                                found.push(Found::Reference(if label.is_empty() { alt } else { label }));
                                i = end;
                            }
                        }
                        _ => found.push(Found::Reference(alt)),
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
}

fn definition(line: &str) -> Option<(String, String)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let chars: Vec<char> = line[indent..].chars().collect();
    if chars.first() != Some(&'[') {
        return None;
    }
    let (label, close) = read_bracket(&chars, 0)?;
    if chars.get(close + 1) != Some(&':') {
        return None;
    }
    let rest: String = chars[close + 2..].iter().collect();
    let rest = rest.trim();
    let dest = if let Some(inner) = rest.strip_prefix('<') {
        let mut out = String::new();
        let mut it = inner.chars();
        while let Some(c) = it.next() {
            if c == '>' {
                break;
            }
            out.push(c);
            if c == '\\' {
                if let Some(n) = it.next() {
                    out.push(n);
                }
            }
        }
        out
    } else {
        rest.split_whitespace().next()?.to_owned()
    };
    Some((normalize_label(&label), dest))
}

pub fn chat_markdown_image_sources(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut defs: HashMap<String, String> = HashMap::new();
    scan_blocks(text, |line, in_block| {
        if in_block {
            return;
        }
        if let Some((label, dest)) = definition(line) {
            defs.entry(label).or_insert(dest);
        } else {
            scan_line(line, &mut found);
        }
    });
    found
        .into_iter()
        .filter_map(|f| match f {
            Found::Direct(d) => Some(d),
            Found::Reference(label) => defs.get(&normalize_label(&label)).cloned(),
        })
        .collect()
}

pub fn append_generated_image_embeds<S: AsRef<str>>(text: &str, saved_paths: &[S]) -> String {
    let shown: HashSet<String> = chat_markdown_image_sources(text)
        .iter()
        .filter_map(|source| markdown_destination_host_path(&unescape_destination(source)))
        .map(|path| normalize_project_path_for_comparison(&path))
        .collect();
    let mut missing: Vec<(String, String)> = Vec::new();
    for path in saved_paths {
        let path = path.as_ref();
        let key = normalize_project_path_for_comparison(path);
        if !shown.contains(&key) && !missing.iter().any(|(k, _)| *k == key) {
            missing.push((key, path.to_owned()));
        }
    }
    if missing.is_empty() {
        return text.to_owned();
    }
    let mut result = match unclosed_block_end(text) {
        Some(end) => format!("{text}{}{end}", if text.ends_with(['\r', '\n']) { "" } else { "\n" }),
        None => text.to_owned(),
    };
    for (_, path) in &missing {
        if !result.is_empty() {
            result.push_str("\n\n");
        }
        result.push_str(&image_embed(path));
    }
    result
}
