//! Leitura do `git diff` unificado: arquivos, trechos, linhas numeradas e somas de adições e remoções.

use super::*;

/// Tira o `a/` ou `b/` e as aspas que o git põe em caminhos com caracteres especiais. `/dev/null` vira `None`.
pub(super) fn clean_path(raw: &str) -> Option<String> {
    let raw = raw.trim_end_matches(['\t', ' ']);
    // `--- a/x\t2026-01-01` (diff fora do git): o que vem depois do tab é a data
    let raw = raw.split('\t').next().unwrap_or(raw);
    if raw == "/dev/null" {
        return None;
    }
    let unquoted = unquote(raw);
    let path = unquoted.strip_prefix("a/").or_else(|| unquoted.strip_prefix("b/")).unwrap_or(&unquoted);
    Some(path.to_string())
}

/// Desfaz o `"caf\303\251.txt"` do git (aspas e escapes em octal, como em C).
pub(super) fn unquote(raw: &str) -> String {
    let Some(inner) = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) else { return raw.to_string() };
    let mut bytes = Vec::new();
    let mut chars = inner.bytes().peekable();
    while let Some(b) = chars.next() {
        if b != b'\\' {
            bytes.push(b);
            continue;
        }
        match chars.next() {
            Some(b'n') => bytes.push(b'\n'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'"') => bytes.push(b'"'),
            Some(b'\\') => bytes.push(b'\\'),
            Some(d @ b'0'..=b'7') => {
                let mut value = (d - b'0') as u32;
                for _ in 0..2 {
                    match chars.peek() {
                        Some(n @ b'0'..=b'7') => {
                            value = value * 8 + (n - b'0') as u32;
                            chars.next();
                        }
                        _ => break,
                    }
                }
                bytes.push(value as u8);
            }
            Some(other) => {
                bytes.push(b'\\');
                bytes.push(other);
            }
            None => bytes.push(b'\\'),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Os dois caminhos da linha `diff --git a/x b/y`. Sem rename os dois são iguais, então o meio exato resolve caminhos
/// com espaço; com rename, o `rename from/to` corrige depois.
pub(super) fn git_header_paths(rest: &str) -> (Option<String>, Option<String>) {
    if rest.starts_with('"') {
        // pelo menos um lado veio entre aspas
        if let Some(end) = rest[1..].find("\" ") {
            let (a, b) = rest.split_at(end + 2);
            return (clean_path(a.trim()), clean_path(b.trim()));
        }
    }
    if let (Some(a), true) = (rest.strip_prefix("a/"), rest.len() >= 5) {
        let half = (rest.len() - 1) / 2; // "a/" + p + " b/" + p: o " b/" começa em 2 + p
        if rest.len() % 2 == 1 && rest.is_char_boundary(half) {
            let (left, right) = rest.split_at(half);
            if right.starts_with(" b/") && left[2..] == right[3..] {
                let path = a[..half - 2].to_string();
                return (Some(path.clone()), Some(path));
            }
        }
        if let Some(i) = rest.rfind(" b/") {
            return (clean_path(&rest[..i]), clean_path(&rest[i + 1..]));
        }
    }
    (None, None)
}

/// `@@ -a,b +c,d @@ seção`. Sem a vírgula o tamanho é 1.
pub(super) fn parse_hunk_header(line: &str) -> Option<Hunk> {
    let rest = line.strip_prefix("@@ -")?;
    let end = rest.find(" @@")?;
    let (ranges, section) = (&rest[..end], rest[end + 3..].trim_start());
    let (old, new) = ranges.split_once(" +")?;
    let range = |r: &str| -> Option<(u32, u32)> {
        match r.split_once(',') {
            Some((s, l)) => Some((s.parse().ok()?, l.parse().ok()?)),
            None => Some((r.parse().ok()?, 1)),
        }
    };
    let (old_start, old_len) = range(old)?;
    let (new_start, new_len) = range(new)?;
    Some(Hunk {
        header: line.to_string(),
        old_start,
        old_len,
        new_start,
        new_len,
        section: section.to_string(),
        lines: Vec::new(),
    })
}

pub(super) struct Building {
    old_path: Option<String>,
    new_path: Option<String>,
    added: bool,
    deleted: bool,
    renamed: bool,
    binary: bool,
    hunks: Vec<Hunk>,
}

impl Building {
    fn new(old_path: Option<String>, new_path: Option<String>) -> Self {
        Self { old_path, new_path, added: false, deleted: false, renamed: false, binary: false, hunks: Vec::new() }
    }

    fn finish(mut self) -> FileDiff {
        if self.added {
            self.old_path = None;
        }
        if self.deleted {
            self.new_path = None;
        }
        let status = if self.added || (self.old_path.is_none() && self.new_path.is_some()) {
            FileStatus::Added
        } else if self.deleted || (self.new_path.is_none() && self.old_path.is_some()) {
            FileStatus::Deleted
        } else if self.renamed || self.old_path != self.new_path {
            FileStatus::Renamed
        } else {
            FileStatus::Modified
        };
        let count = |kind| self.hunks.iter().flat_map(|h| &h.lines).filter(|l| l.kind == kind).count() as u32;
        let (additions, deletions) = (count(LineKind::Add), count(LineKind::Del));
        FileDiff {
            old_path: self.old_path,
            new_path: self.new_path,
            status,
            binary: self.binary,
            hunks: self.hunks,
            additions,
            deletions,
        }
    }
}

/// Lê um diff unificado (o de `git diff`, de `git diff --no-index` ou de `diff -u`) em arquivos e trechos.
/// Tolera texto cortado no meio: o último trecho fica com as linhas que chegaram.
pub fn parse_unified(diff: &str) -> Vec<FileDiff> {
    let mut files = Vec::new();
    let mut current: Option<Building> = None;
    // linhas que ainda faltam no trecho aberto (antigo, novo)
    let mut remaining: Option<(u32, u32)> = None;
    let (mut old_no, mut new_no) = (0u32, 0u32);

    for raw in diff.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);

        if let Some((old_left, new_left)) = remaining.as_mut() {
            let hunk = current.as_mut().and_then(|f| f.hunks.last_mut());
            if let Some(hunk) = hunk {
                let (kind, text) = match line.as_bytes().first() {
                    Some(b'+') => (Some(LineKind::Add), &line[1..]),
                    Some(b'-') => (Some(LineKind::Del), &line[1..]),
                    Some(b' ') => (Some(LineKind::Context), &line[1..]),
                    // `\ No newline at end of file` não é linha do arquivo
                    Some(b'\\') => (None, ""),
                    // linha de contexto vazia que perdeu o espaço (editores que cortam espaço no fim)
                    None => (Some(LineKind::Context), ""),
                    _ => (None, ""),
                };
                let is_marker = line.starts_with('\\');
                match kind {
                    Some(LineKind::Add) if *new_left > 0 => {
                        hunk.lines.push(DiffLine { kind: LineKind::Add, old_no: None, new_no: Some(new_no), text: text.to_string() });
                        new_no += 1;
                        *new_left -= 1;
                    }
                    Some(LineKind::Del) if *old_left > 0 => {
                        hunk.lines.push(DiffLine { kind: LineKind::Del, old_no: Some(old_no), new_no: None, text: text.to_string() });
                        old_no += 1;
                        *old_left -= 1;
                    }
                    Some(LineKind::Context) if *old_left > 0 && *new_left > 0 => {
                        hunk.lines.push(DiffLine { kind: LineKind::Context, old_no: Some(old_no), new_no: Some(new_no), text: text.to_string() });
                        old_no += 1;
                        new_no += 1;
                        *old_left -= 1;
                        *new_left -= 1;
                    }
                    _ if is_marker => {}
                    _ => remaining = None,
                }
                if remaining.is_some_and(|(o, n)| o == 0 && n == 0) {
                    remaining = None;
                }
                if remaining.is_some() || kind.is_some() || is_marker {
                    continue;
                }
            } else {
                remaining = None;
            }
        }

        if let Some(rest) = line.strip_prefix("diff --git ") {
            if let Some(done) = current.take() {
                files.push(done.finish());
            }
            let (old_path, new_path) = git_header_paths(rest);
            current = Some(Building::new(old_path, new_path));
        } else if let Some(rest) = line.strip_prefix("--- ") {
            // diff sem cabeçalho `diff --git`: o `---` abre o arquivo
            let opens = match &current {
                None => true,
                Some(file) => !file.hunks.is_empty(),
            };
            if opens {
                if let Some(done) = current.take() {
                    files.push(done.finish());
                }
                current = Some(Building::new(None, None));
            }
            if let Some(file) = current.as_mut() {
                file.old_path = clean_path(rest);
                if file.old_path.is_none() {
                    file.added = true;
                }
            }
        } else if let Some(rest) = line.strip_prefix("+++ ") {
            if let Some(file) = current.as_mut() {
                file.new_path = clean_path(rest);
                if file.new_path.is_none() {
                    file.deleted = true;
                }
            }
        } else if line.starts_with("@@ ") {
            if let (Some(file), Some(hunk)) = (current.as_mut(), parse_hunk_header(line)) {
                old_no = hunk.old_start;
                new_no = hunk.new_start;
                remaining = Some((hunk.old_len, hunk.new_len));
                file.hunks.push(hunk);
            }
        } else if let Some(file) = current.as_mut() {
            if line.starts_with("new file mode") {
                file.added = true;
            } else if line.starts_with("deleted file mode") {
                file.deleted = true;
            } else if let Some(p) = line.strip_prefix("rename from ").or_else(|| line.strip_prefix("copy from ")) {
                file.old_path = Some(unquote(p));
                file.renamed = true;
            } else if let Some(p) = line.strip_prefix("rename to ").or_else(|| line.strip_prefix("copy to ")) {
                file.new_path = Some(unquote(p));
                file.renamed = true;
            } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
                file.binary = true;
                if line.starts_with("Binary files /dev/null") {
                    file.added = true;
                } else if line.ends_with("and /dev/null differ") {
                    file.deleted = true;
                }
            }
        }
    }
    if let Some(done) = current.take() {
        files.push(done.finish());
    }
    files
}

/// Soma de linhas adicionadas e removidas de todos os arquivos.
pub fn total(files: &[FileDiff]) -> Stat {
    files.iter().fold(Stat::default(), |acc, f| Stat { additions: acc.additions + f.additions, deletions: acc.deletions + f.deletions })
}
