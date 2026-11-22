//! Diretivas Markdown do Codex (`codexMarkdownDirectives.ts`): `:codex-file-citation`,
//! `:codex-followup` e `::artifact-template`. Varredura por linha, sem parser remark:
//! contêineres de citação/lista não são entendidos e os deslocamentos são em bytes.

use crate::contratos::citacao_arquivo::{codex_file_citation_markdown, resolve_codex_file_citation};
use crate::contratos::modelos_artefato::{
    codex_artifact_template_presentation_label, resolve_codex_artifact_template, CodexArtifactTemplate,
};

const FILE_CITATION: &str = "codex-file-citation";
const FOLLOW_UP: &str = "codex-followup";
const ARTIFACT_TEMPLATE: &str = "artifact-template";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactTemplateSegment {
    Markdown { markdown: String, source_offset: usize },
    ArtifactTemplate { source_offset: usize, template: CodexArtifactTemplate },
}

enum Kind {
    Markdown(String),
    Template(CodexArtifactTemplate),
    Label(usize, usize),
}

struct Match {
    start: usize,
    end: usize,
    kind: Kind,
}

type Attrs = Vec<(String, Option<String>)>;

fn name_ends(c: Option<char>) -> bool {
    match c {
        None => true,
        Some(c) => c.is_whitespace() || (!c.is_alphanumeric() && c != '-' && c != '_'),
    }
}

fn decode_refs(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        let decoded = tail.find(';').filter(|&n| n <= 10).and_then(|n| {
            let name = &tail[..n];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name
                    .strip_prefix("#x")
                    .or_else(|| name.strip_prefix("#X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            ch.map(|c| (c, n))
        });
        match decoded {
            Some((c, n)) => {
                out.push(c);
                rest = &tail[n + 1..];
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

fn parse_attrs(body: &str) -> Option<Attrs> {
    let chars: Vec<char> = body.chars().collect();
    let mut attrs = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && !"=\"'<>`".contains(chars[i]) {
            i += 1;
        }
        if i == start {
            return None;
        }
        let key: String = chars[start..i].iter().collect();
        let mut value = None;
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let quote = chars[i];
                let vs = i + 1;
                let ve = chars[vs..].iter().position(|&c| c == quote)? + vs;
                value = Some(decode_refs(&chars[vs..ve].iter().collect::<String>()));
                i = ve + 1;
            } else {
                let vs = i;
                while i < chars.len() && !chars[i].is_whitespace() && !"\"'=<>`".contains(chars[i]) {
                    i += 1;
                }
                if i == vs {
                    return None;
                }
                value = Some(decode_refs(&chars[vs..i].iter().collect::<String>()));
            }
        }
        if key.starts_with('.') || key.starts_with('#') {
            continue;
        }
        attrs.push((key, value));
    }
    Some(attrs)
}

fn attr<'a>(attrs: &'a Attrs, key: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == key).and_then(|(_, v)| v.as_deref())
}

fn closing_bracket(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

struct Parsed {
    end: usize,
    label: Option<(usize, usize)>,
    attrs: Attrs,
}

fn parse_tail(text: &str, from: usize, allow_label: bool) -> Option<Parsed> {
    let mut i = from;
    let mut label = None;
    if allow_label && text[i..].starts_with('[') {
        let close = closing_bracket(text, i)?;
        label = Some((i + 1, close));
        i = close + 1;
    }
    let mut attrs = Vec::new();
    if text[i..].starts_with('{') {
        let close = i + text[i..].find('}')?;
        attrs = parse_attrs(&text[i + 1..close])?;
        i = close + 1;
    }
    Some(Parsed { end: i, label, attrs })
}

fn scan_inline(line: &str, base: usize, out: &mut Vec<Match>) {
    let mut links: Vec<(usize, usize)> = Vec::new();
    let mut j = 0;
    while j < line.len() {
        let c = line[j..].chars().next().unwrap();
        match c {
            '\\' => j += 1 + line.get(j + 1..).and_then(|s| s.chars().next()).map_or(0, char::len_utf8),
            '`' => {
                let n = line[j..].chars().take_while(|&c| c == '`').count();
                let mut k = j + n;
                let mut found = None;
                while k < line.len() {
                    if line[k..].starts_with('`') {
                        let m = line[k..].chars().take_while(|&c| c == '`').count();
                        if m == n {
                            found = Some(k + m);
                            break;
                        }
                        k += m;
                    } else {
                        k += line[k..].chars().next().unwrap().len_utf8();
                    }
                }
                j = found.unwrap_or(j + n);
            }
            '[' => {
                if let Some(close) = closing_bracket(line, j) {
                    if line[close + 1..].starts_with('(') || line[close + 1..].starts_with('[') {
                        links.push((j, close));
                    }
                }
                j += 1;
            }
            ':' => {
                let prev = line[..j].chars().next_back();
                let next_colon = line[j + 1..].starts_with(':');
                if next_colon || prev.is_some_and(|p| p.is_alphanumeric() || p == ':') {
                    j += 1;
                    continue;
                }
                let name = [FILE_CITATION, FOLLOW_UP].into_iter().find(|n| {
                    line[j + 1..].starts_with(n) && name_ends(line[j + 1 + n.len()..].chars().next())
                });
                let Some(name) = name else {
                    j += 1;
                    continue;
                };
                let tail = j + 1 + name.len();
                let Some(parsed) = parse_tail(line, tail, name == FOLLOW_UP) else {
                    j += 1;
                    continue;
                };
                let inside_link = links.iter().any(|&(a, b)| j > a && j < b);
                let kind = if name == FILE_CITATION {
                    if inside_link {
                        None
                    } else {
                        resolve_codex_file_citation(attr(&parsed.attrs, "path"), attr(&parsed.attrs, "line_range_start"))
                            .map(|c| Kind::Markdown(codex_file_citation_markdown(&c)))
                    }
                } else {
                    let prompt_ok = attr(&parsed.attrs, "prompt").is_some_and(|p| !p.trim().is_empty());
                    match parsed.label {
                        Some((a, b)) if prompt_ok && !line[a..b].trim().is_empty() => Some(Kind::Label(base + a, base + b)),
                        _ => None,
                    }
                };
                match kind {
                    Some(kind) => {
                        out.push(Match { start: base + j, end: base + parsed.end, kind });
                        j = parsed.end;
                    }
                    None => j += 1,
                }
            }
            _ => j += c.len_utf8(),
        }
    }
}

fn scan_leaf(line: &str, base: usize) -> Option<Match> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let after = rest.strip_prefix("::")?.strip_prefix(ARTIFACT_TEMPLATE)?;
    if !name_ends(after.chars().next()) {
        return None;
    }
    let parsed = parse_tail(line, indent + 2 + ARTIFACT_TEMPLATE.len(), false)?;
    if !line[parsed.end..].trim().is_empty() {
        return None;
    }
    let pairs: Vec<(&str, Option<&str>)> = parsed.attrs.iter().map(|(k, v)| (k.as_str(), v.as_deref())).collect();
    let template = resolve_codex_artifact_template(&pairs)?;
    Some(Match { start: base + indent, end: base + parsed.end, kind: Kind::Template(template) })
}

fn collect(markdown: &str) -> Vec<Match> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut offset = 0;
    for raw in markdown.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let trimmed = line.trim_start_matches(' ');
        let run = |c: char| trimmed.chars().take_while(|&x| x == c).count();
        let fence_char = ['`', '~'].into_iter().find(|&c| run(c) >= 3);
        let indented = line.len() - trimmed.len() <= 3;
        match (fence, fence_char) {
            (Some((open, n)), Some(c)) if c == open && run(c) >= n && trimmed.trim_start_matches(c).trim().is_empty() => {
                fence = None;
            }
            (Some(_), _) => {}
            (None, Some(c)) if indented && !(c == '`' && trimmed[run(c)..].contains('`')) => fence = Some((c, run(c))),
            (None, _) => {
                if let Some(m) = scan_leaf(line, offset) {
                    out.push(m);
                } else {
                    scan_inline(line, offset, &mut out);
                }
            }
        }
        offset += raw.len();
    }
    out
}

fn render(markdown: &str, replacement: impl Fn(&Match) -> Option<String>) -> String {
    let mut matches = collect(markdown);
    matches.sort_by(|a, b| b.start.cmp(&a.start));
    let mut rendered = markdown.to_owned();
    for m in &matches {
        let text = match &m.kind {
            Kind::Label(a, b) => Some(markdown[*a..*b].to_owned()),
            _ => replacement(m),
        };
        if let Some(text) = text {
            rendered.replace_range(m.start..m.end, &text);
        }
    }
    rendered
}

pub fn render_codex_inline_directives_as_markdown(markdown: &str) -> String {
    if !markdown.contains(&format!(":{FILE_CITATION}")) && !markdown.contains(&format!(":{FOLLOW_UP}")) {
        return markdown.to_owned();
    }
    render(markdown, |m| match &m.kind {
        Kind::Markdown(text) => Some(text.clone()),
        _ => None,
    })
}

pub fn render_codex_directives_for_copy(markdown: &str) -> String {
    if !markdown.contains(&format!(":{FILE_CITATION}"))
        && !markdown.contains(&format!(":{FOLLOW_UP}"))
        && !markdown.contains(&format!("::{ARTIFACT_TEMPLATE}"))
    {
        return markdown.to_owned();
    }
    render(markdown, |m| match &m.kind {
        Kind::Markdown(text) => Some(text.clone()),
        Kind::Template(t) => Some(format!(
            "{} ({})",
            t.display_name,
            codex_artifact_template_presentation_label(&t.artifact_kind).unwrap_or("")
        )),
        Kind::Label(..) => None,
    })
}

pub fn split_codex_artifact_template_markdown(markdown: &str) -> Vec<ArtifactTemplateSegment> {
    let whole = || vec![ArtifactTemplateSegment::Markdown { markdown: markdown.to_owned(), source_offset: 0 }];
    if !markdown.contains(&format!("::{ARTIFACT_TEMPLATE}")) {
        return whole();
    }
    let mut templates: Vec<Match> = collect(markdown).into_iter().filter(|m| matches!(m.kind, Kind::Template(_))).collect();
    if templates.is_empty() {
        return whole();
    }
    templates.sort_by_key(|m| m.start);
    let mut segments = Vec::new();
    let mut cursor = 0;
    for m in templates {
        if m.start > cursor {
            segments.push(ArtifactTemplateSegment::Markdown {
                markdown: markdown[cursor..m.start].to_owned(),
                source_offset: cursor,
            });
        }
        if let Kind::Template(template) = m.kind {
            segments.push(ArtifactTemplateSegment::ArtifactTemplate { source_offset: m.start, template });
        }
        cursor = m.end;
    }
    if cursor < markdown.len() {
        segments.push(ArtifactTemplateSegment::Markdown { markdown: markdown[cursor..].to_owned(), source_offset: cursor });
    }
    segments
}
