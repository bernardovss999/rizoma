//! A árvore de arquivos alterados: ordenação numérica sem diferenciar maiúsculas e acentos, compactação de cadeias
//! de uma pasta só e somas por pasta.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/lib/turnDiffTree.ts).

use super::*;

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
pub(super) fn fold_char(c: char) -> char {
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
pub(super) struct MutDir {
    name: String,
    path: String,
    stat: Stat,
    order: Vec<String>,
    dirs: BTreeMap<String, MutDir>,
    files: Vec<TreeNode>,
}

pub(super) fn to_nodes(dir: MutDir) -> Vec<TreeNode> {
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
pub(super) fn compact(node: TreeNode) -> TreeNode {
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

/// A árvore achatada na ordem da tela, a partir dos nós.
pub fn flatten_rows(nodes: &[TreeNode]) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    flatten_into(nodes, 0, &mut rows);
    rows
}

pub(super) fn flatten_into(nodes: &[TreeNode], depth: usize, out: &mut Vec<TreeRow>) {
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
/// O diff lido de uma vez, com o total e a árvore já calculados: a janela só desenha (o `parse_unified`, o total e a
/// árvore rodavam a cada quadro no painel e na timeline).
#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub files: std::sync::Arc<Vec<FileDiff>>,
    pub total: Stat,
    pub rows: std::sync::Arc<Vec<TreeRow>>,
}

pub fn parse_all(text: &str) -> Parsed {
    let files = parse_unified(text);
    Parsed { total: total(&files), rows: std::sync::Arc::new(tree(&files)), files: std::sync::Arc::new(files) }
}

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
