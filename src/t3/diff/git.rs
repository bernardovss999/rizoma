//! O estado do git da pasta (branch, à frente/atrás, arquivos sujos), a lista de commits e os links de commit.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (packages/client-runtime/src/state/vcsStatusRevalidation.ts).

use super::*;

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

pub(super) fn run_git(cwd: &Path, args: &[&str]) -> Option<String> {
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
