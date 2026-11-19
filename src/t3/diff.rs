//! Diff do que o agente mudou: leitura do `git diff` unificado, árvore de arquivos compactada com as somas de cada
//! pasta, rótulo `+12 -3` e o estado do git (branch, à frente/atrás, arquivos sujos).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `apps/web/src/lib/turnDiffTree.ts` (árvore, ordenação numérica sem diferenciar maiúsculas e acentos, compactação
//!   de cadeias de uma pasta só, somas por pasta) e `turnDiffTree.test.ts` (casos dos testes abaixo);
//! - `apps/web/src/components/chat/DiffStatLabel.tsx` e `DiffStatLabel.test.ts` (`formatCompactDiffCount`);
//! - `apps/web/src/components/chat/ChangedFilesTree.tsx` e `DiffPanel.tsx` (o que a tela mostra de cada arquivo);
//! - `packages/client-runtime/src/state/vcsStatusRevalidation.ts` (branch, à frente/atrás e arquivos sujos).
//! O t3code lê o diff com a biblioteca `@pierre/diffs`; aqui o leitor do formato unificado foi escrito do zero.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
    path::Path,
    process::{Command, Stdio},
};

use crate::local::hidden;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Add,
    Del,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// A linha `@@ -a,b +c,d @@ contexto` inteira.
    pub header: String,
    pub old_start: u32,
    pub old_len: u32,
    pub new_start: u32,
    pub new_len: u32,
    /// O que vem depois do segundo `@@` (em geral a função ou a seção).
    pub section: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiff {
    /// `None` quando o arquivo é novo.
    pub old_path: Option<String>,
    /// `None` quando o arquivo foi apagado.
    pub new_path: Option<String>,
    pub status: FileStatus,
    pub binary: bool,
    pub hunks: Vec<Hunk>,
    pub additions: u32,
    pub deletions: u32,
}

impl FileDiff {
    /// O caminho que a tela mostra: o novo, ou o antigo se o arquivo foi apagado.
    pub fn path(&self) -> &str {
        self.new_path.as_deref().or(self.old_path.as_deref()).unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stat {
    pub additions: u32,
    pub deletions: u32,
}

impl Stat {
    pub fn is_zero(&self) -> bool {
        self.additions == 0 && self.deletions == 0
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Leitura do diff unificado
// ---------------------------------------------------------------------------------------------------------------------

/// Tira o `a/` ou `b/` e as aspas que o git põe em caminhos com caracteres especiais. `/dev/null` vira `None`.
fn clean_path(raw: &str) -> Option<String> {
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
fn unquote(raw: &str) -> String {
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
fn git_header_paths(rest: &str) -> (Option<String>, Option<String>) {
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
fn parse_hunk_header(line: &str) -> Option<Hunk> {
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

struct Building {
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

// ---------------------------------------------------------------------------------------------------------------------
// Rótulo +12 -3
// ---------------------------------------------------------------------------------------------------------------------

fn compact_unit(value: f64, suffix: &str) -> String {
    if value < 10.0 {
        let text = format!("{:.1}", value);
        format!("{}{suffix}", text.strip_suffix(".0").unwrap_or(&text))
    } else {
        format!("{}{suffix}", value.round() as u64)
    }
}

/// `formatCompactDiffCount` do t3code: 999, 1.2k, 12k, 1m, 1b.
pub fn compact_count(value: u64) -> String {
    if value < 1000 {
        value.to_string()
    } else if value < 999_500 {
        compact_unit(value as f64 / 1000.0, "k")
    } else if value < 999_500_000 {
        compact_unit(value as f64 / 1_000_000.0, "m")
    } else {
        compact_unit(value as f64 / 1_000_000_000.0, "b")
    }
}

/// `+12 -3`, com números compactos.
pub fn stat_label(additions: u64, deletions: u64) -> String {
    format!("+{} -{}", compact_count(additions), compact_count(deletions))
}

// ---------------------------------------------------------------------------------------------------------------------
// Árvore de arquivos
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeNode {
    Dir { name: String, path: String, stat: Stat, children: Vec<TreeNode> },
    File { name: String, path: String, stat: Option<Stat> },
}

impl TreeNode {
    pub fn name(&self) -> &str {
        match self {
            TreeNode::Dir { name, .. } | TreeNode::File { name, .. } => name,
        }
    }
}

/// Uma linha da árvore já achatada, na ordem da tela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub is_dir: bool,
    /// Nome mostrado; pastas compactadas vêm como `src/a/b`.
    pub name: String,
    pub path: String,
    pub depth: usize,
    pub stat: Option<Stat>,
}

/// Letra para comparar sem diferenciar maiúsculas nem acentos (como o `Intl.Collator` com `sensitivity: "base"`).
fn fold_char(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Comparação "natural": `file2` antes de `file10`, sem diferenciar maiúsculas e acentos.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(ch) = it.peek().copied().filter(char::is_ascii_digit) {
                        digits.push(ch);
                        it.next();
                    }
                    digits
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(c), Some(d)) => {
                let order = fold_char(c).cmp(&fold_char(d));
                if order != Ordering::Equal {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

#[derive(Default)]
struct MutDir {
    name: String,
    path: String,
    stat: Stat,
    order: Vec<String>,
    dirs: BTreeMap<String, MutDir>,
    files: Vec<TreeNode>,
}

fn to_nodes(dir: MutDir) -> Vec<TreeNode> {
    let mut dirs: Vec<MutDir> = Vec::new();
    let mut map = dir.dirs;
    for key in &dir.order {
        if let Some(d) = map.remove(key) {
            dirs.push(d);
        }
    }
    // ordenação estável: empates (maiúsculas, acentos) ficam na ordem de chegada
    dirs.sort_by(|a, b| compare_names(&a.name, &b.name));
    let mut nodes: Vec<TreeNode> = dirs
        .into_iter()
        .map(|d| {
            let (name, path, stat) = (d.name.clone(), d.path.clone(), d.stat);
            compact(TreeNode::Dir { name, path, stat, children: to_nodes(d) })
        })
        .collect();
    let mut files = dir.files;
    files.sort_by(|a, b| compare_names(a.name(), b.name()));
    nodes.extend(files);
    nodes
}

/// Uma pasta com uma única subpasta (e nenhum arquivo) vira um nó só: `src/a/b`.
fn compact(node: TreeNode) -> TreeNode {
    let mut node = node;
    loop {
        match node {
            TreeNode::Dir { name, children, .. } if children.len() == 1 && matches!(children[0], TreeNode::Dir { .. }) => {
                let Some(TreeNode::Dir { name: child, path, stat, children }) = children.into_iter().next() else { unreachable!() };
                node = TreeNode::Dir { name: format!("{name}/{child}"), path, stat, children };
            }
            other => return other,
        }
    }
}

/// `buildTurnDiffTree` do t3code: pastas primeiro, ordem natural, somas por pasta. O separador é só `/`, como no git
/// (uma `\` num nome POSIX fica no nome).
pub fn tree_nodes(entries: &[(String, Option<Stat>)]) -> Vec<TreeNode> {
    let mut root = MutDir::default();
    for (path, stat) in entries {
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let Some((file_name, parents)) = segments.split_last() else { continue };
        let mut dir = &mut root;
        if let Some(stat) = stat {
            dir.stat.additions += stat.additions;
            dir.stat.deletions += stat.deletions;
        }
        for segment in parents {
            let next_path = if dir.path.is_empty() { segment.to_string() } else { format!("{}/{segment}", dir.path) };
            if !dir.dirs.contains_key(*segment) {
                dir.order.push(segment.to_string());
                dir.dirs.insert(segment.to_string(), MutDir { name: segment.to_string(), path: next_path, ..Default::default() });
            }
            dir = dir.dirs.get_mut(*segment).unwrap();
            if let Some(stat) = stat {
                dir.stat.additions += stat.additions;
                dir.stat.deletions += stat.deletions;
            }
        }
        dir.files.push(TreeNode::File { name: file_name.to_string(), path: segments.join("/"), stat: *stat });
    }
    to_nodes(root)
}

fn flatten_into(nodes: &[TreeNode], depth: usize, out: &mut Vec<TreeRow>) {
    for node in nodes {
        match node {
            TreeNode::Dir { name, path, stat, children } => {
                out.push(TreeRow { is_dir: true, name: name.clone(), path: path.clone(), depth, stat: Some(*stat) });
                flatten_into(children, depth + 1, out);
            }
            TreeNode::File { name, path, stat } => {
                out.push(TreeRow { is_dir: false, name: name.clone(), path: path.clone(), depth, stat: *stat });
            }
        }
    }
}

/// A árvore dos arquivos do diff, achatada na ordem da tela (`depth` = recuo).
pub fn tree(files: &[FileDiff]) -> Vec<TreeRow> {
    let entries: Vec<(String, Option<Stat>)> = files
        .iter()
        .map(|f| (f.path().replace('\\', "/"), (!f.binary).then_some(Stat { additions: f.additions, deletions: f.deletions })))
        .collect();
    let mut rows = Vec::new();
    flatten_into(&tree_nodes(&entries), 0, &mut rows);
    rows
}

/// As linhas que aparecem com algumas pastas recolhidas (pelo `path` da pasta).
pub fn visible_rows<'a>(rows: &'a [TreeRow], collapsed: &HashSet<String>) -> Vec<&'a TreeRow> {
    let mut out = Vec::new();
    let mut hidden_below: Option<usize> = None;
    for row in rows {
        if let Some(depth) = hidden_below {
            if row.depth > depth {
                continue;
            }
            hidden_below = None;
        }
        out.push(row);
        if row.is_dir && collapsed.contains(&row.path) {
            hidden_below = Some(row.depth);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------------
// git status
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitInfo {
    pub is_repo: bool,
    /// `None` com HEAD destacado.
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// Arquivos alterados, novos ou em conflito (sem contar ignorados).
    pub dirty_files: usize,
    pub untracked: usize,
    pub conflicts: usize,
}

/// Lê `git status --porcelain=v2 --branch -z`.
pub fn parse_porcelain_v2(output: &str) -> GitInfo {
    let mut info = GitInfo { is_repo: true, ..Default::default() };
    let mut entries = output.split('\0').filter(|e| !e.is_empty());
    while let Some(entry) = entries.next() {
        if let Some(head) = entry.strip_prefix("# branch.head ") {
            info.branch = (head != "(detached)").then(|| head.to_string());
        } else if let Some(up) = entry.strip_prefix("# branch.upstream ") {
            info.upstream = Some(up.to_string());
        } else if let Some(ab) = entry.strip_prefix("# branch.ab ") {
            for part in ab.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    info.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    info.behind = n.parse().unwrap_or(0);
                }
            }
        } else if entry.starts_with("1 ") {
            info.dirty_files += 1;
        } else if entry.starts_with("2 ") {
            info.dirty_files += 1;
            entries.next(); // o caminho antigo do rename vem na entrada seguinte
        } else if entry.starts_with("u ") {
            info.dirty_files += 1;
            info.conflicts += 1;
        } else if entry.starts_with("? ") {
            info.dirty_files += 1;
            info.untracked += 1;
        }
    }
    info
}

/// Estado do git na pasta. `None` se o git não existe; `is_repo: false` se a pasta não é um repositório.
pub fn git_status(cwd: &Path) -> Option<GitInfo> {
    let mut command = Command::new("git");
    command
        .args(["-c", "core.quotepath=false", "status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let output = hidden(&mut command).output().ok()?;
    if !output.status.success() {
        return Some(GitInfo::default());
    }
    Some(parse_porcelain_v2(&String::from_utf8_lossy(&output.stdout)))
}

// ---------------------------------------------------------------------------------------------------------------------
// Diff por commit e links de commit (docs/user/source-control.md: "Review turn changes")
// ---------------------------------------------------------------------------------------------------------------------

/// Quantos commits a lista mostra (o T3 mostra os 100 mais novos).
pub const COMMIT_LIMIT: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitInfo {
    pub sha: String,
    pub short: String,
    pub subject: String,
    pub author: String,
    /// Data ISO curta (`2026-11-19`).
    pub date: String,
}

/// Lê `git log --format=%H%x1f%an%x1f%as%x1f%s -z`.
pub fn parse_log(output: &str) -> Vec<CommitInfo> {
    output
        .split('\0')
        .filter_map(|entry| {
            let mut parts = entry.trim_start_matches('\n').splitn(4, '\x1f');
            let sha = parts.next()?.trim().to_string();
            if sha.len() < 7 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let author = parts.next()?.to_string();
            let date = parts.next()?.to_string();
            let subject = parts.next().unwrap_or("").to_string();
            Some(CommitInfo { short: sha.chars().take(7).collect(), sha, subject, author, date })
        })
        .collect()
}

fn run_git(cwd: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    command.args(["-c", "core.quotepath=false"]).args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let output = hidden(&mut command).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Os commits mais novos da branch atual. `None` fora de um repositório (ou sem commits).
pub fn list_commits(cwd: &Path, limit: usize) -> Option<Vec<CommitInfo>> {
    let max = format!("--max-count={}", limit.min(COMMIT_LIMIT));
    let text = run_git(cwd, &["log", &max, "-z", "--format=%H%x1f%an%x1f%as%x1f%s"])?;
    Some(parse_log(&text))
}

/// Só um sha de verdade vira argumento do git (nada de opções nem de texto solto).
pub fn is_sha(text: &str) -> bool {
    (7..=64).contains(&text.len()) && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// O que um commit mudou. Um commit de merge mostra as mudanças contra o primeiro pai, como o T3.
pub fn commit_diff(cwd: &Path, sha: &str) -> Option<String> {
    if !is_sha(sha) {
        return None;
    }
    let text = run_git(cwd, &["show", "--format=", "-m", "--first-parent", "--no-color", "--no-ext-diff", sha])?;
    Some(text)
}

/// O commit existe neste repositório, em qualquer branch.
pub fn commit_exists(cwd: &Path, sha: &str) -> bool {
    is_sha(sha) && run_git(cwd, &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_some()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommitLink {
    /// Link de commit de um host conhecido: abre no painel de diff se o repositório tem o commit.
    Commit { host: String, sha: String },
    /// Link de commit dentro de um pull request: sem o commit local, abre o pull request.
    PullCommit { host: String, pr_url: String, sha: String },
}

/// Reconhece links de commit de GitHub, GitLab, Bitbucket, Forgejo/Gitea/Codeberg e Azure DevOps.
pub fn parse_commit_link(url: &str) -> Option<CommitLink> {
    let rest = url.trim().strip_prefix("https://").or_else(|| url.trim().strip_prefix("http://"))?;
    let rest = rest.split(['?', '#']).next().unwrap_or(rest).trim_end_matches('/');
    let mut segments = rest.split('/');
    let host = segments.next()?.to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') {
        return None;
    }
    let segments: Vec<&str> = segments.collect();
    for (i, seg) in segments.iter().enumerate() {
        if matches!(*seg, "commit" | "commits") {
            let sha = segments.get(i + 1)?.to_ascii_lowercase();
            if !is_sha(&sha) || segments.len() != i + 2 || i < 2 {
                return None;
            }
            // `.../pull/12/commits/<sha>` (GitHub) e `.../merge_requests/12/commits` não são o commit solto.
            if *seg == "commits" && i >= 2 && matches!(segments[i - 2], "pull") {
                let pr_url = format!("https://{host}/{}", segments[..i].join("/"));
                return Some(CommitLink::PullCommit { host, pr_url, sha });
            }
            return Some(CommitLink::Commit { host, sha });
        }
    }
    None
}

/// Todos os commits citados em links `[texto](url)` ou soltos num texto de resposta, sem repetir, na ordem.
pub fn commit_links_in(text: &str) -> Vec<CommitLink> {
    let mut out: Vec<CommitLink> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>' | '[' | ']' | '"' | '\'' | '`')) {
        let word = word.trim_end_matches(['.', ',', ';', ':']);
        if (word.starts_with("https://") || word.starts_with("http://"))
            && let Some(link) = parse_commit_link(word)
            && !out.contains(&link)
        {
            out.push(link);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(additions: u32, deletions: u32) -> Option<Stat> {
        Some(Stat { additions, deletions })
    }

    fn nomes(nodes: &[TreeNode]) -> Vec<&str> {
        nodes.iter().map(TreeNode::name).collect()
    }

    // Saída real de `git diff` (Git 2.55, Windows), com arquivo alterado, novo, apagado, renomeado e binário.
    const DIFF: &str = "diff --git a/src/a.rs b/src/a.rs
index 3b18e51..9f2c1a0 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,4 +1,5 @@ fn main() {
 linha um
-linha dois
+linha dois nova
+linha extra
 linha três
 linha quatro
@@ -10,2 +11,2 @@ fn outra()
 dez
-onze
+onze!
diff --git a/novo.txt b/novo.txt
new file mode 100644
index 0000000..e69de29
--- /dev/null
+++ b/novo.txt
@@ -0,0 +1,2 @@
+olá
+mundo
\\ No newline at end of file
diff --git a/velho.txt b/velho.txt
deleted file mode 100644
index e69de29..0000000
--- a/velho.txt
+++ /dev/null
@@ -1 +0,0 @@
-tchau
diff --git a/docs/antes.md b/docs/depois.md
similarity index 90%
rename from docs/antes.md
rename to docs/depois.md
index 1111111..2222222 100644
--- a/docs/antes.md
+++ b/docs/depois.md
@@ -1 +1 @@
-título
+Título
diff --git a/img/logo.png b/img/logo.png
index 1234567..89abcde 100644
Binary files a/img/logo.png and b/img/logo.png differ
";

    #[test]
    fn le_arquivos_status_e_contagens_do_git_diff() {
        let files = parse_unified(DIFF);
        let resumo: Vec<(&str, FileStatus, u32, u32, bool)> =
            files.iter().map(|f| (f.path(), f.status, f.additions, f.deletions, f.binary)).collect();
        assert_eq!(
            resumo,
            vec![
                ("src/a.rs", FileStatus::Modified, 3, 2, false),
                ("novo.txt", FileStatus::Added, 2, 0, false),
                ("velho.txt", FileStatus::Deleted, 0, 1, false),
                ("docs/depois.md", FileStatus::Renamed, 1, 1, false),
                ("img/logo.png", FileStatus::Modified, 0, 0, true),
            ]
        );
        assert_eq!(files[3].old_path.as_deref(), Some("docs/antes.md"));
        assert_eq!(files[1].old_path, None);
        assert_eq!(files[2].new_path, None);
        assert_eq!(total(&files), Stat { additions: 6, deletions: 4 });
    }

    #[test]
    fn numera_as_linhas_de_cada_trecho_e_guarda_o_cabecalho() {
        let files = parse_unified(DIFF);
        let a = &files[0];
        assert_eq!(a.hunks.len(), 2);
        assert_eq!(a.hunks[0].section, "fn main() {");
        assert_eq!((a.hunks[0].old_start, a.hunks[0].old_len, a.hunks[0].new_start, a.hunks[0].new_len), (1, 4, 1, 5));
        let l = &a.hunks[0].lines;
        assert_eq!(l[0], DiffLine { kind: LineKind::Context, old_no: Some(1), new_no: Some(1), text: "linha um".into() });
        assert_eq!(l[1], DiffLine { kind: LineKind::Del, old_no: Some(2), new_no: None, text: "linha dois".into() });
        assert_eq!(l[2], DiffLine { kind: LineKind::Add, old_no: None, new_no: Some(2), text: "linha dois nova".into() });
        assert_eq!(l[3].new_no, Some(3));
        assert_eq!(l[4], DiffLine { kind: LineKind::Context, old_no: Some(3), new_no: Some(4), text: "linha três".into() });
        assert_eq!(a.hunks[1].lines[2].new_no, Some(12));
        // o aviso de "sem quebra de linha no fim" não vira linha
        assert_eq!(files[1].hunks[0].lines.len(), 2);
    }

    #[test]
    fn linha_que_parece_cabecalho_dentro_do_trecho_continua_conteudo() {
        let diff = "diff --git a/x.md b/x.md\n--- a/x.md\n+++ b/x.md\n@@ -1,2 +1,2 @@\n---- separador\n+--- titulo\n-x\n++++ y\n";
        let f = &parse_unified(diff)[0];
        assert_eq!((f.additions, f.deletions), (2, 2));
        assert_eq!(f.hunks[0].lines[0].text, "--- separador");
        assert_eq!(f.hunks[0].lines[3].text, "+++ y");
    }

    #[test]
    fn diff_cortado_no_streaming_e_crlf_nao_quebram() {
        let diff = "diff --git a/a.txt b/a.txt\r\n--- a/a.txt\r\n+++ b/a.txt\r\n@@ -1,3 +1,3 @@\r\n um\r\n-dois\r\n+DOIS";
        let f = &parse_unified(diff)[0];
        assert_eq!((f.additions, f.deletions), (1, 1));
        assert_eq!(f.hunks[0].lines[2].text, "DOIS");
        assert!(parse_unified("").is_empty());
        assert!(parse_unified("lixo sem diff\n").is_empty());
    }

    #[test]
    fn caminhos_com_espaco_aspas_e_acentos() {
        let diff = "diff --git a/minha pasta/a b.txt b/minha pasta/a b.txt\n--- a/minha pasta/a b.txt\n+++ b/minha pasta/a b.txt\n@@ -1 +1 @@\n-a\n+b\n\
                    diff --git \"a/caf\\303\\251.txt\" \"b/caf\\303\\251.txt\"\nnew file mode 100644\n--- /dev/null\n+++ \"b/caf\\303\\251.txt\"\n@@ -0,0 +1 @@\n+x\n";
        let files = parse_unified(diff);
        assert_eq!(files[0].path(), "minha pasta/a b.txt");
        assert_eq!(files[1].path(), "café.txt");
        assert_eq!(files[1].status, FileStatus::Added);
    }

    #[test]
    fn diff_sem_cabecalho_do_git_tambem_e_lido() {
        let diff = "--- a/um.txt\t2026-11-18\n+++ b/um.txt\t2026-11-18\n@@ -1 +1,2 @@\n x\n+y\n--- a/dois.txt\n+++ b/dois.txt\n@@ -1 +1 @@\n-p\n+q\n";
        let files = parse_unified(diff);
        assert_eq!(files.iter().map(FileDiff::path).collect::<Vec<_>>(), vec!["um.txt", "dois.txt"]);
        assert_eq!(files[0].additions, 1);
    }

    // turnDiffTree.test.ts: "sorts directory and file names numerically with directories first"
    #[test]
    fn arvore_ordena_numericamente_com_pastas_primeiro() {
        let tree = tree_nodes(&[
            ("file10.ts".into(), st(1, 0)),
            ("dir10/file10.ts".into(), st(1, 0)),
            ("file2.ts".into(), st(1, 0)),
            ("dir2/file10.ts".into(), st(1, 0)),
            ("dir2/file2.ts".into(), st(1, 0)),
        ]);
        assert_eq!(nomes(&tree), vec!["dir2", "dir10", "file2.ts", "file10.ts"]);
        let TreeNode::Dir { children, .. } = &tree[0] else { panic!() };
        assert_eq!(nomes(children), vec!["file2.ts", "file10.ts"]);
    }

    // turnDiffTree.test.ts: "preserves input order for case- and accent-insensitive name ties"
    #[test]
    fn arvore_mantem_a_ordem_de_chegada_em_empates_de_maiusculas_e_acentos() {
        let tree = tree_nodes(&[
            ("a.ts".into(), st(1, 0)),
            ("A.ts".into(), st(2, 0)),
            ("FOLDER/a.ts".into(), st(3, 0)),
            ("folder/a.ts".into(), st(4, 0)),
            ("café.ts".into(), st(5, 0)),
            ("Cafe.ts".into(), st(6, 0)),
            ("cafe.ts".into(), st(7, 0)),
        ]);
        assert_eq!(nomes(&tree), vec!["FOLDER", "folder", "a.ts", "A.ts", "café.ts", "Cafe.ts", "cafe.ts"]);
    }

    // turnDiffTree.test.ts: "builds nested directory nodes with aggregated stats"
    #[test]
    fn arvore_soma_as_linhas_de_cada_pasta() {
        let tree = tree_nodes(&[
            ("src/index.ts".into(), st(2, 1)),
            ("src/components/Button.tsx".into(), st(4, 2)),
            ("README.md".into(), st(1, 0)),
        ]);
        assert_eq!(
            tree,
            vec![
                TreeNode::Dir {
                    name: "src".into(),
                    path: "src".into(),
                    stat: Stat { additions: 6, deletions: 3 },
                    children: vec![
                        TreeNode::Dir {
                            name: "components".into(),
                            path: "src/components".into(),
                            stat: Stat { additions: 4, deletions: 2 },
                            children: vec![TreeNode::File { name: "Button.tsx".into(), path: "src/components/Button.tsx".into(), stat: st(4, 2) }],
                        },
                        TreeNode::File { name: "index.ts".into(), path: "src/index.ts".into(), stat: st(2, 1) },
                    ],
                },
                TreeNode::File { name: "README.md".into(), path: "README.md".into(), stat: st(1, 0) },
            ]
        );
    }

    // turnDiffTree.test.ts: "compacts only single-directory chains and stops at branch points"
    #[test]
    fn arvore_compacta_so_cadeias_de_uma_pasta() {
        let tree = tree_nodes(&[("src/a/b/first.ts".into(), st(1, 0)), ("src/c/d/second.ts".into(), st(2, 0))]);
        let TreeNode::Dir { name, children, .. } = &tree[0] else { panic!() };
        assert_eq!(name, "src");
        assert_eq!(nomes(children), vec!["a/b", "c/d"]);
        let TreeNode::Dir { path, .. } = &children[0] else { panic!() };
        assert_eq!(path, "src/a/b");

        let tree = tree_nodes(&[("apps/server/src/index.ts".into(), st(2, 1)), ("apps/server/main.ts".into(), st(4, 0))]);
        let TreeNode::Dir { name, path, stat, children } = &tree[0] else { panic!() };
        assert_eq!((name.as_str(), path.as_str(), *stat), ("apps/server", "apps/server", Stat { additions: 6, deletions: 1 }));
        assert_eq!(nomes(children), vec!["src", "main.ts"]);
    }

    // turnDiffTree.test.ts: "keeps a literal backslash in a POSIX file name instead of splitting it into a folder"
    #[test]
    fn arvore_nao_quebra_nome_com_barra_invertida() {
        let tree = tree_nodes(&[("back\\slash.txt".into(), st(1, 0)), ("back/slash.txt".into(), st(2, 0))]);
        assert_eq!(nomes(&tree), vec!["back", "back\\slash.txt"]);
    }

    #[test]
    fn arvore_achatada_tem_profundidade_e_recolhe_pastas() {
        let files = parse_unified(DIFF);
        let rows = tree(&files);
        let linhas: Vec<String> = rows.iter().map(|r| format!("{}{}", "  ".repeat(r.depth), r.name)).collect();
        assert_eq!(linhas, vec!["docs", "  depois.md", "img", "  logo.png", "src", "  a.rs", "novo.txt", "velho.txt"]);
        assert_eq!(rows[2].stat, Some(Stat::default()), "binário entra sem linhas na soma da pasta");
        assert_eq!(rows[3].stat, None);
        let recolhidas: HashSet<String> = ["src".to_string()].into();
        let visiveis: Vec<&str> = visible_rows(&rows, &recolhidas).iter().map(|r| r.name.as_str()).collect();
        assert_eq!(visiveis, vec!["docs", "depois.md", "img", "logo.png", "src", "novo.txt", "velho.txt"]);
    }

    // DiffStatLabel.test.ts: "promotes counts when rounding reaches the next suffix"
    #[test]
    fn contagem_compacta_sobe_de_unidade_ao_arredondar() {
        assert_eq!(compact_count(999_499), "999k");
        assert_eq!(compact_count(999_500), "1m");
        assert_eq!(compact_count(999_499_999), "999m");
        assert_eq!(compact_count(999_500_000), "1b");
        assert_eq!(compact_count(999), "999");
        assert_eq!(compact_count(1_200), "1.2k");
        assert_eq!(compact_count(1_000), "1k");
        assert_eq!(stat_label(12, 3), "+12 -3");
    }

    #[test]
    fn status_porcelain_le_branch_a_frente_atras_e_arquivos() {
        let saida = "# branch.oid 1234\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
                     1 .M N... 100644 100644 100644 aaa bbb src/a.rs\0\
                     2 R. N... 100644 100644 100644 aaa bbb R100 docs/depois.md\0docs/antes.md\0\
                     u UU N... 100644 100644 100644 100644 a b c conflito.txt\0? novo.txt\0! ignorado.log\0";
        assert_eq!(
            parse_porcelain_v2(saida),
            GitInfo {
                is_repo: true,
                branch: Some("main".into()),
                upstream: Some("origin/main".into()),
                ahead: 2,
                behind: 1,
                dirty_files: 4,
                untracked: 1,
                conflicts: 1,
            }
        );
        let destacado = parse_porcelain_v2("# branch.oid 1234\0# branch.head (detached)\0");
        assert_eq!((destacado.branch, destacado.dirty_files), (None, 0));
    }

    #[test]
    fn git_status_de_verdade_numa_pasta_temporaria() {
        let pasta = std::env::temp_dir().join(format!("rizoma-t3-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let Some(fora) = git_status(&pasta) else {
            eprintln!("git não encontrado: teste pulado");
            return;
        };
        assert!(!fora.is_repo, "pasta sem repositório");
        let git = |args: &[&str]| {
            let mut c = Command::new("git");
            c.args(args).current_dir(&pasta).stdout(Stdio::null()).stderr(Stdio::null());
            assert!(hidden(&mut c).status().unwrap().success(), "git {args:?}");
        };
        git(&["init", "-q", "-b", "principal"]);
        std::fs::write(pasta.join("a.txt"), "x").unwrap();
        std::fs::write(pasta.join("b.txt"), "y").unwrap();
        let info = git_status(&pasta).unwrap();
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(info.is_repo);
        assert_eq!(info.branch.as_deref(), Some("principal"));
        assert_eq!((info.dirty_files, info.untracked), (2, 2));
    }

    #[test]
    fn links_de_commit_dos_hosts_conhecidos() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        for url in [
            format!("https://github.com/pingdotgg/t3code/commit/{sha}"),
            format!("https://gitlab.com/g/s/p/-/commit/{sha}"),
            format!("https://bitbucket.org/o/r/commits/{sha}"),
            format!("https://codeberg.org/o/r/commit/{sha}?diff=split#x"),
            format!("https://dev.azure.com/org/proj/_git/repo/commit/{sha}"),
        ] {
            assert!(matches!(parse_commit_link(&url), Some(CommitLink::Commit { .. })), "{url}");
        }
        assert_eq!(parse_commit_link("https://github.com/o/r/commit/ABCDEF1"), Some(CommitLink::Commit { host: "github.com".into(), sha: "abcdef1".into() }));
        let pr = parse_commit_link(&format!("https://github.com/o/r/pull/12/commits/{sha}")).unwrap();
        assert_eq!(pr, CommitLink::PullCommit { host: "github.com".into(), pr_url: "https://github.com/o/r/pull/12".into(), sha: sha.into() });
        for nao in ["https://github.com/o/r/commits/main", "https://github.com/o/r/commit/xyz1234", "https://github.com/o/r", "ftp://github.com/o/r/commit/abcdef1", "commit/abcdef1"] {
            assert_eq!(parse_commit_link(nao), None, "{nao}");
        }
    }

    #[test]
    fn acha_links_de_commit_no_texto_da_resposta_sem_repetir() {
        let texto = "Veja [o commit](https://github.com/o/r/commit/abcdef1234) e https://github.com/o/r/commit/abcdef1234. Também <https://gitlab.com/a/b/-/commit/1234567>.";
        let links = commit_links_in(texto);
        assert_eq!(links.len(), 2);
        assert!(commit_links_in("nada aqui https://sett.company").is_empty());
    }

    #[test]
    fn le_o_log_do_git_e_ignora_lixo() {
        let log = "aaaaaaa1111111Ana2026-11-19Corrige: algo bbbbbbb2222222Bia2026-11-18semseparador lixo ";
        let commits = parse_log(log);
        assert_eq!(commits.len(), 2);
        assert_eq!((commits[0].short.as_str(), commits[0].author.as_str(), commits[0].subject.as_str()), ("aaaaaaa", "Ana", "Corrige: algo"));
        assert_eq!(commits[1].subject, "semseparador");
    }

    #[test]
    fn sha_so_aceita_hexadecimal_nao_vira_opcao_do_git() {
        assert!(is_sha("abcdef1"));
        assert!(!is_sha("--output=x"));
        assert!(!is_sha("abc"));
        assert!(commit_diff(Path::new("."), "--help").is_none());
    }

    #[test]
    fn commits_de_verdade_lista_mostra_diff_e_merge_contra_o_primeiro_pai() {
        let pasta = std::env::temp_dir().join(format!("rizoma-t3-commits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let ok = |args: &[&str]| -> bool {
            let mut c = Command::new("git");
            c.args(["-c", "user.name=T", "-c", "user.email=t@t.t", "-c", "commit.gpgsign=false"]).args(args).current_dir(&pasta).stdout(Stdio::null()).stderr(Stdio::null());
            hidden(&mut c).status().map(|s| s.success()).unwrap_or(false)
        };
        if !ok(&["init", "-q", "-b", "principal"]) {
            eprintln!("git não encontrado: teste pulado");
            let _ = std::fs::remove_dir_all(&pasta);
            return;
        }
        std::fs::write(pasta.join("a.txt"), "um
").unwrap();
        assert!(ok(&["add", "."]) && ok(&["commit", "-q", "-m", "primeiro"]));
        assert!(ok(&["checkout", "-q", "-b", "lateral"]));
        std::fs::write(pasta.join("b.txt"), "lado
").unwrap();
        assert!(ok(&["add", "."]) && ok(&["commit", "-q", "-m", "do lado"]));
        assert!(ok(&["checkout", "-q", "principal"]));
        std::fs::write(pasta.join("a.txt"), "um
dois
").unwrap();
        assert!(ok(&["commit", "-q", "-am", "segundo"]));
        assert!(ok(&["merge", "-q", "--no-ff", "-m", "junta", "lateral"]));
        let lista = list_commits(&pasta, 100).unwrap();
        let assuntos: Vec<&str> = lista.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(assuntos, ["junta", "segundo", "do lado", "primeiro"]);
        // O commit raiz também tem diff.
        let raiz = commit_diff(&pasta, &lista[3].sha).unwrap();
        assert_eq!(parse_unified(&raiz).iter().map(|f| f.path().to_string()).collect::<Vec<_>>(), ["a.txt"]);
        // O merge mostra o que veio da branch lateral (b.txt), contra o primeiro pai.
        let merge = parse_unified(&commit_diff(&pasta, &lista[0].sha).unwrap());
        assert_eq!(merge.iter().map(|f| f.path().to_string()).collect::<Vec<_>>(), ["b.txt"], "merge contra o primeiro pai");
        assert!(commit_exists(&pasta, &lista[2].sha));
        assert!(!commit_exists(&pasta, "0123456789abcdef0123456789abcdef01234567"));
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
