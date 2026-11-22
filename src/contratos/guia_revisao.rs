//! Guia de revisão de pull request. Espelha `pullRequestReviewGuide.ts`,
//! `pullRequestReviewGuideNormalize.ts` e `gitPatchPath.ts`.

use std::collections::{HashMap, HashSet};

const MAX_EXCERPT_LINES: u32 = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    New,
    Old,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Excerpt {
    pub path: String,
    pub side: Side,
    pub start: u32,
    pub end: u32,
    pub caption: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub path: String,
    pub line: u32,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attention {
    pub kind: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideFile {
    pub path: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub title: String,
    pub summary: String,
    pub attention: Option<Attention>,
    pub excerpts: Vec<Excerpt>,
    pub files: Vec<GuideFile>,
    pub notes: Vec<Note>,
    pub questions: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileHunks {
    pub new: Vec<LineRange>,
    pub old: Vec<LineRange>,
}

#[derive(Clone, Debug, Default)]
pub struct ReviewGuideChange {
    pub files: Vec<String>,
    /// Caminhos na ordem em que apareceram no patch.
    pub order: Vec<String>,
    pub hunks: HashMap<String, FileHunks>,
}

fn push_char(bytes: &mut Vec<u8>, c: char) {
    let mut buf = [0u8; 4];
    bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
}

fn unescape_body(body: &str) -> String {
    if !body.contains('\\') {
        return body.to_string();
    }
    let chars: Vec<char> = body.chars().collect();
    let mut bytes: Vec<u8> = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c != '\\' {
            push_char(&mut bytes, c);
            at += 1;
            continue;
        }
        let Some(&escaped) = chars.get(at + 1) else {
            bytes.push(0x5c);
            break;
        };
        let named = match escaped {
            '"' => Some(0x22u8),
            '\\' => Some(0x5c),
            'a' => Some(0x07),
            'b' => Some(0x08),
            'f' => Some(0x0c),
            'n' => Some(0x0a),
            'r' => Some(0x0d),
            't' => Some(0x09),
            'v' => Some(0x0b),
            _ => None,
        };
        if let Some(b) = named {
            bytes.push(b);
            at += 2;
            continue;
        }
        let octal: String = chars.iter().skip(at + 1).take(3).collect();
        if octal.chars().count() == 3 && octal.chars().all(|d| ('0'..='7').contains(&d)) {
            bytes.push((u32::from_str_radix(&octal, 8).unwrap_or(0) & 0xff) as u8);
            at += 4;
            continue;
        }
        push_char(&mut bytes, escaped);
        at += 2;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Desfaz o escape do git, com ou sem aspas.
pub fn unquote_git_patch_path(token: &str) -> String {
    if token.len() >= 2 && token.starts_with('"') && token.ends_with('"') {
        return unescape_body(&token[1..token.len() - 1]);
    }
    unescape_body(token)
}

/// Põe aspas e escapes como o git faz; o prefixo a/ ou b/ entra no token.
pub fn quote_git_patch_path(path: &str) -> String {
    let mut body = String::new();
    let mut quoting = false;
    for c in path.chars() {
        let esc = match c {
            '"' => Some("\\\""),
            '\\' => Some("\\\\"),
            '\u{7}' => Some("\\a"),
            '\u{8}' => Some("\\b"),
            '\t' => Some("\\t"),
            '\n' => Some("\\n"),
            '\u{b}' => Some("\\v"),
            '\u{c}' => Some("\\f"),
            '\r' => Some("\\r"),
            _ => None,
        };
        if let Some(e) = esc {
            body.push_str(e);
            quoting = true;
            continue;
        }
        let code = c as u32;
        if code < 0x20 || code == 0x7f {
            body.push_str(&format!("\\{:03o}", code));
            quoting = true;
            continue;
        }
        body.push(c);
    }
    if quoting { format!("\"{body}\"") } else { path.to_string() }
}

fn digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn range_spec(s: &str) -> Option<(u32, Option<u32>)> {
    match s.split_once(',') {
        Some((a, b)) => Some((digits(a)?, Some(digits(b)?))),
        None => Some((digits(s)?, None)),
    }
}

/// Cabeçalho `@@ -a[,b] +c[,d] @@`: ((a, b), (c, d)).
#[allow(clippy::type_complexity)]
fn hunk_header(line: &str) -> Option<((u32, Option<u32>), (u32, Option<u32>))> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    Some((range_spec(old)?, range_spec(new)?))
}

fn hunk_range(start: u32, count: Option<u32>) -> Option<LineRange> {
    let lines = count.unwrap_or(1);
    if lines == 0 { None } else { Some(LineRange { start, end: start + lines - 1 }) }
}

/// A primeira tabulação literal nunca faz parte do nome do arquivo.
fn header_path(line: &str, prefix: &str) -> Option<String> {
    let rest = line.get(4..).unwrap_or("");
    let token = rest.split('\t').next().unwrap_or("");
    let path = if token.starts_with('"') { unquote_git_patch_path(token) } else { token.to_string() };
    path.strip_prefix(prefix).map(str::to_string)
}

pub fn parse_review_guide_change(name_only: &str, patch: &str) -> ReviewGuideChange {
    let mut out = ReviewGuideChange::default();
    let mut old_path: Option<String> = None;
    let mut current: Option<String> = None;
    let mut in_hunks = false;
    for line in patch.split('\n') {
        if line.starts_with("diff --git ") {
            old_path = None;
            current = None;
            in_hunks = false;
        } else if !in_hunks && line.starts_with("--- ") {
            old_path = header_path(line, "a/");
        } else if !in_hunks && line.starts_with("+++ ") {
            let Some(path) = header_path(line, "b/").or_else(|| old_path.clone()) else { continue };
            if !out.hunks.contains_key(&path) {
                out.order.push(path.clone());
                out.hunks.insert(path.clone(), FileHunks::default());
            }
            current = Some(path);
        } else if let Some(path) = &current {
            let Some(((a, b), (c, d))) = hunk_header(line) else { continue };
            in_hunks = true;
            let entry = out.hunks.get_mut(path).expect("arquivo registrado");
            if let Some(r) = hunk_range(a, b) {
                entry.old.push(r);
            }
            if let Some(r) = hunk_range(c, d) {
                entry.new.push(r);
            }
        }
    }
    out.files = name_only.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect();
    out
}

fn clamp_excerpt(e: &Excerpt, change: &ReviewGuideChange) -> Option<Excerpt> {
    let start = e.start.min(e.end);
    let end = e.start.max(e.end);
    let hunks = change.hunks.get(&e.path)?;
    let list = match e.side {
        Side::New => &hunks.new,
        Side::Old => &hunks.old,
    };
    let overlapping: Vec<&LineRange> = list.iter().filter(|h| h.start <= end && start <= h.end).collect();
    let first = overlapping.first()?;
    let last = overlapping.last()?;
    Some(Excerpt { start: start.max(first.start), end: end.min(last.end), ..e.clone() })
}

fn merge_excerpts(excerpts: Vec<Excerpt>) -> Vec<Excerpt> {
    let mut merged: Vec<Excerpt> = Vec::new();
    for e in excerpts {
        let group: Vec<usize> = (0..merged.len())
            .filter(|&i| {
                let o = &merged[i];
                o.path == e.path && o.side == e.side && o.start <= e.end + 1 && e.start <= o.end + 1
            })
            .collect();
        let Some(&first) = group.first() else {
            merged.push(e);
            continue;
        };
        let start = group.iter().map(|&i| merged[i].start).fold(e.start, u32::min);
        let end = group.iter().map(|&i| merged[i].end).fold(e.end, u32::max);
        let caption = group
            .iter()
            .map(|&i| &merged[i].caption)
            .find(|c| !c.is_empty())
            .cloned()
            .unwrap_or_else(|| e.caption.clone());
        let combined = Excerpt { start, end, caption, ..merged[first].clone() };
        let mut next = Vec::new();
        for (i, o) in merged.into_iter().enumerate() {
            if i == first {
                next.push(combined.clone());
            } else if !group.contains(&i) {
                next.push(o);
            }
        }
        merged = next;
    }
    merged
        .into_iter()
        .map(|e| Excerpt { end: e.end.min(e.start + MAX_EXCERPT_LINES - 1), ..e })
        .collect()
}

pub fn normalize_review_guide(stops: Vec<Stop>, change: &ReviewGuideChange) -> Vec<Stop> {
    let changed: HashSet<&str> = change.files.iter().map(String::as_str).collect();
    let in_change = |p: &str| changed.contains(p);

    let shaped: Vec<Stop> = stops
        .into_iter()
        .filter(|s| !s.title.trim().is_empty())
        .map(|s| {
            let excerpts = merge_excerpts(
                s.excerpts
                    .iter()
                    .filter(|e| in_change(&e.path))
                    .filter_map(|e| clamp_excerpt(e, change))
                    .collect(),
            );
            let notes = s
                .notes
                .iter()
                .filter(|n| {
                    !n.title.trim().is_empty()
                        && excerpts.iter().any(|e| e.path == n.path && e.start <= n.line && n.line <= e.end)
                })
                .cloned()
                .collect();
            Stop {
                attention: s.attention.filter(|a| !a.note.trim().is_empty()),
                files: s
                    .files
                    .iter()
                    .filter(|f| in_change(&f.path))
                    .map(|f| GuideFile {
                        path: f.path.clone(),
                        note: f.note.clone().filter(|n| !n.trim().is_empty()),
                    })
                    .collect(),
                notes,
                questions: s.questions.into_iter().filter(|q| !q.trim().is_empty()).collect(),
                excerpts,
                title: s.title,
                summary: s.summary,
            }
        })
        .collect();

    let mut placed: HashSet<String> =
        shaped.iter().flat_map(|s| s.excerpts.iter().map(|e| e.path.clone())).collect();
    let mut stops: Vec<Stop> = shaped
        .into_iter()
        .map(|s| {
            let files: Vec<GuideFile> = s.files.iter().filter(|f| !placed.contains(&f.path)).cloned().collect();
            for f in &files {
                placed.insert(f.path.clone());
            }
            Stop { files, ..s }
        })
        .collect();
    let unplaced: Vec<String> = change.files.iter().filter(|p| !placed.contains(*p)).cloned().collect();
    if !unplaced.is_empty() {
        stops.push(Stop {
            title: "Other files".into(),
            summary: "Changed files the tour does not otherwise cover.".into(),
            attention: None,
            excerpts: vec![],
            files: unplaced.into_iter().map(|path| GuideFile { path, note: None }).collect(),
            notes: vec![],
            questions: vec![],
        });
    }
    stops
}
