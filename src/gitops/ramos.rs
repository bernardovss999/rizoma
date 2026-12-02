//! Ramos locais, worktrees e a lista de PRs do repositório.

use super::*;

/// Um ramo local (`BranchPicker`): nome, se é o atual e o ramo remoto que ele acompanha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub current: bool,
    pub upstream: Option<String>,
}

pub fn parse_branches(raw: &str) -> Vec<Branch> {
    raw.lines()
        .filter_map(|line| {
            let mut parts = line.split('|');
            let name = trim_ascii_whitespace(parts.next()?);
            if name.is_empty() {
                return None;
            }
            let current = trim_ascii_whitespace(parts.next()?) == "*";
            let upstream = parts.next().map(trim_ascii_whitespace).filter(|u| !u.is_empty()).map(str::to_owned);
            Some(Branch { name: name.to_owned(), current, upstream })
        })
        .collect()
}

/// `trimAsciiWhitespace` (T3 #41274): nomes de ramo mantêm o espaço Unicode do começo e do fim.
pub fn trim_ascii_whitespace(texto: &str) -> &str {
    texto.trim_matches(|c: char| c.is_ascii_whitespace())
}

pub fn branches(cwd: &Path) -> Result<Vec<Branch>, String> {
    git(cwd, &["branch", "--format=%(refname:short)|%(HEAD)|%(upstream:short)"]).map(|raw| parse_branches(&raw))
}

pub fn checkout(cwd: &Path, name: &str) -> Result<String, String> {
    git(cwd, &["switch", name])?;
    Ok(name.to_owned())
}

/// Uma worktree do repositório (`git worktree list --porcelain`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    pub path: String,
    pub branch: Option<String>,
    pub bare: bool,
}

pub fn parse_worktrees(raw: &str) -> Vec<Worktree> {
    let mut saida = Vec::new();
    for bloco in raw.split("\n\n") {
        let mut wt = Worktree { path: String::new(), branch: None, bare: false };
        for line in bloco.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                wt.path = p.trim().to_owned();
            } else if let Some(b) = line.strip_prefix("branch ") {
                wt.branch = Some(b.trim().trim_start_matches("refs/heads/").to_owned());
            } else if line.trim() == "bare" {
                wt.bare = true;
            }
        }
        if !wt.path.is_empty() {
            saida.push(wt);
        }
    }
    saida
}

pub fn worktrees(cwd: &Path) -> Result<Vec<Worktree>, String> {
    git(cwd, &["worktree", "list", "--porcelain"]).map(|raw| parse_worktrees(&raw))
}

/// Pasta irmã para uma worktree nova: `<repo>-wt-<ramo saneado>`.
pub fn worktree_path(cwd: &Path, branch: &str) -> std::path::PathBuf {
    let nome = cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "repo".into());
    cwd.parent().unwrap_or(cwd).join(format!("{nome}-wt-{}", sanitize_branch(branch).replace('/', "-")))
}

/// Cria uma worktree num ramo novo (`WorktreeBaseBranchPicker` do T3); devolve a pasta.
pub fn worktree_add(cwd: &Path, branch: &str) -> Result<std::path::PathBuf, String> {
    let ramo = sanitize_branch(branch);
    if ramo.is_empty() {
        return Err("Dê um nome ao ramo.".into());
    }
    let destino = worktree_path(cwd, &ramo);
    git(cwd, &["worktree", "add", "-b", &ramo, &destino.to_string_lossy()])?;
    Ok(destino)
}

/// Remove uma worktree (limpeza de `worktreeCleanup`); recusa a pasta principal.
pub fn worktree_remove(cwd: &Path, path: &str) -> Result<(), String> {
    let lista = worktrees(cwd)?;
    if lista.first().is_some_and(|w| w.path.replace('\\', "/") == path.replace('\\', "/")) {
        return Err("A worktree principal não pode ser removida.".into());
    }
    git(cwd, &["worktree", "remove", "--force", path]).map(|_| ())
}

/// Esquece worktrees cuja pasta já não existe (`worktreeCleanup`).
pub fn worktree_prune(cwd: &Path) -> Result<(), String> {
    git(cwd, &["worktree", "prune"]).map(|_| ())
}

/// Um pull request da lista (`PullRequest*` do T3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrItem {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub branch: String,
    pub url: String,
    pub author: String,
}

pub fn parse_pr_list(raw: &str) -> Result<Vec<PrItem>, String> {
    let valor: serde_json::Value = serde_json::from_str(raw).map_err(|e| format!("Resposta do gh ilegível: {e}"))?;
    let lista = valor.as_array().ok_or("Resposta do gh sem lista de PRs.")?;
    Ok(lista
        .iter()
        .filter_map(|item| {
            Some(PrItem {
                number: item.get("number")?.as_u64()?,
                title: item.get("title")?.as_str()?.to_owned(),
                state: item.get("state").and_then(|s| s.as_str()).unwrap_or("").to_owned(),
                branch: item.get("headRefName").and_then(|s| s.as_str()).unwrap_or("").to_owned(),
                url: item.get("url").and_then(|s| s.as_str()).unwrap_or("").to_owned(),
                author: item.get("author").and_then(|a| a.get("login")).and_then(|s| s.as_str()).unwrap_or("").to_owned(),
            })
        })
        .collect())
}

pub fn pr_list(cwd: &Path) -> Result<Vec<PrItem>, String> {
    let raw = run_program("gh", cwd, &["pr", "list", "--state", "all", "--limit", "30", "--json", "number,title,state,headRefName,url,author"], None)?;
    parse_pr_list(&raw)
}
