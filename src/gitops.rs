//! Ações de Git da conversa: commit, push e PR (as "Git actions" do t3code, `apps/server/src/git/GitManager.ts`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code).
//! O Rizoma usa o `git` e o `gh` deste computador, com a identidade, os hooks e as credenciais da pessoa. Nada é
//! enviado sem um clique: push e PR só saem pelos botões do painel.

use std::{
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[cfg(test)]
#[path = "../tests/regression/git_status_com_acento_vem_escapado.rs"]
mod git_status_com_acento_vem_escapado;
#[cfg(test)]
#[path = "../tests/regression/git_e_gh_sem_prazo.rs"]
mod git_e_gh_sem_prazo;

use crate::local::hidden;

mod execucao;
pub use execucao::*;

const PATCH_LIMIT: usize = 120_000;

fn git(cwd: &Path, args: &[&str]) -> Result<String, String> {
    git_output(cwd, args)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// `(código do porcelain, caminho)`.
    pub changed: Vec<(String, String)>,
    pub default_branch: Option<String>,
    pub has_remote: bool,
    pub gh: bool,
}

impl Status {
    pub fn on_default(&self) -> bool {
        self.branch.is_some() && self.branch == self.default_branch
    }
}

/// Lê o `git status --porcelain=v2 --branch`.
pub fn parse_status(raw: &str) -> Status {
    let mut status = Status::default();
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            status.branch = (rest != "(detached)").then(|| rest.to_owned());
        } else if let Some(rest) = line.strip_prefix("# branch.upstream ") {
            status.upstream = Some(rest.to_owned());
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    status.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    status.behind = n.parse().unwrap_or(0);
                }
            }
        } else if let Some(rest) = line.strip_prefix("1 ") {
            let fields: Vec<&str> = rest.splitn(8, ' ').collect();
            if let (Some(code), Some(path)) = (fields.first(), fields.get(7)) {
                status.changed.push((code.to_string(), path.to_string()));
            }
        } else if let Some(rest) = line.strip_prefix("2 ") {
            let fields: Vec<&str> = rest.splitn(9, ' ').collect();
            if let (Some(code), Some(paths)) = (fields.first(), fields.get(8)) {
                let path = paths.split('\t').next().unwrap_or(paths);
                status.changed.push((code.to_string(), path.to_string()));
            }
        } else if let Some(path) = line.strip_prefix("? ") {
            status.changed.push(("??".into(), path.to_owned()));
        } else if let Some(rest) = line.strip_prefix("u ") {
            let fields: Vec<&str> = rest.splitn(10, ' ').collect();
            let path = fields.get(9).copied().unwrap_or_else(|| rest.rsplit(' ').next().unwrap_or(rest));
            status.changed.push(("UU".into(), path.to_owned()));
        }
    }
    status
}

/// Lê o `git status --porcelain=v2 --branch -z`: entradas separadas por NUL, sem escape nos nomes. Nas renomeações o
/// caminho antigo vem como uma entrada à parte, logo depois.
pub fn parse_status_z(raw: &str) -> Status {
    let mut linhas = Vec::new();
    let mut partes = raw.split('\0');
    while let Some(parte) = partes.next() {
        if parte.is_empty() {
            continue;
        }
        linhas.push(parte);
        if parte.starts_with("2 ") {
            partes.next(); // o caminho de origem da renomeação
        }
    }
    parse_status(&linhas.join("\n"))
}

/// `origin/HEAD` sem o `origin/`; sem ele, `main` ou `master` quando existem.
pub fn default_branch(cwd: &Path) -> Option<String> {
    if let Ok(head) = git(cwd, &["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]) {
        return head.strip_prefix("origin/").map(str::to_owned).or(Some(head));
    }
    ["main", "master"].into_iter().find(|b| git(cwd, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{b}")]).is_ok()).map(str::to_owned)
}

pub fn gh_available() -> bool {
    executar("gh", &std::env::temp_dir(), &["--version"], None, Duration::from_secs(10)).is_ok()
}

pub fn status(cwd: &Path) -> Result<Status, String> {
    let (codigo, raw, erro) = executar_bruto("git", cwd, &["status", "--porcelain=v2", "--branch", "--untracked-files=all", "-z"], None, PRAZO_PADRAO)
        .map_err(|e| format!("Esta pasta não é um repositório Git: {e}"))?;
    if codigo != 0 {
        return Err(format!("Esta pasta não é um repositório Git: {}", erro.trim()));
    }
    let mut status = parse_status_z(&raw);
    status.default_branch = default_branch(cwd);
    status.has_remote = git(cwd, &["remote"]).is_ok_and(|r| r.lines().any(|l| l.trim() == "origin"));
    status.gh = gh_available();
    Ok(status)
}

fn limit(text: String, max: usize) -> String {
    if text.len() <= max {
        return text;
    }
    let mut cut = max;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}\n[…]", &text[..cut])
}

/// Prepara tudo para o commit (`git add -A`) e devolve o resumo e o patch preparados.
pub fn stage_all(cwd: &Path) -> Result<(String, String), String> {
    git(cwd, &["add", "-A"])?;
    staged(cwd)
}

pub fn staged(cwd: &Path) -> Result<(String, String), String> {
    let summary = git(cwd, &["diff", "--cached", "--stat"])?;
    let patch = git(cwd, &["diff", "--cached", "--no-color"])?;
    Ok((summary, limit(patch, PATCH_LIMIT)))
}

/// O `git diff --cached --numstat` do que está preparado.
pub fn staged_numstat(cwd: &Path) -> Result<Vec<crate::textgen::Change>, String> {
    Ok(crate::textgen::parse_numstat(&git(cwd, &["diff", "--cached", "--numstat"])?))
}

pub fn message(subject: &str, body: &str) -> String {
    let subject = subject.trim();
    let body = body.trim();
    if body.is_empty() { format!("{subject}\n") } else { format!("{subject}\n\n{body}\n") }
}

/// Faz o commit do que está preparado. Devolve o hash curto.
pub fn commit(cwd: &Path, subject: &str, body: &str) -> Result<String, String> {
    if subject.trim().is_empty() {
        return Err("Escreva o assunto do commit.".into());
    }
    if git(cwd, &["diff", "--cached", "--quiet"]).is_ok() {
        return Err("Não há nada preparado para o commit.".into());
    }
    run_program("git", cwd, &["commit", "-F", "-"], Some(&message(subject, body)))?;
    git(cwd, &["rev-parse", "--short", "HEAD"])
}

/// Nome de ramo válido a partir da sugestão do modelo.
pub fn sanitize_branch(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.trim().to_lowercase().chars() {
        let c = if c.is_ascii_alphanumeric() || c == '/' || c == '-' || c == '_' || c == '.' { c } else { '-' };
        if c == '-' && out.ends_with('-') {
            continue;
        }
        out.push(c);
    }
    let out = out.trim_matches(|c| c == '-' || c == '/' || c == '.').replace("..", ".").replace("//", "/");
    let out: String = out.chars().take(60).collect();
    out.trim_end_matches(['-', '/', '.']).to_owned()
}

pub fn new_branch(cwd: &Path, name: &str) -> Result<String, String> {
    let name = sanitize_branch(name);
    if name.is_empty() {
        return Err("Nome de ramo vazio.".into());
    }
    git(cwd, &["check-ref-format", "--branch", &name])?;
    git(cwd, &["switch", "-c", &name])?;
    Ok(name)
}

pub fn push(cwd: &Path, status: &Status) -> Result<String, String> {
    let branch = status.branch.as_deref().ok_or("Sem ramo atual (HEAD destacado).")?;
    if !status.has_remote {
        return Err("O repositório não tem o remoto origin.".into());
    }
    if status.upstream.is_some() {
        git(cwd, &["push"])
    } else {
        git(cwd, &["push", "-u", "origin", branch])
    }
}

/// Commits, estatística e patch do ramo contra a base, para o texto do PR.
pub fn pr_inputs(cwd: &Path, base: &str) -> Result<(String, String, String), String> {
    let base_ref = if git(cwd, &["rev-parse", "--verify", "--quiet", &format!("origin/{base}")]).is_ok() { format!("origin/{base}") } else { base.to_owned() };
    let range = format!("{base_ref}...HEAD");
    let commits = git(cwd, &["log", "--oneline", &format!("{base_ref}..HEAD")])?;
    let stat = git(cwd, &["diff", "--stat", &range])?;
    let patch = git(cwd, &["diff", "--no-color", &range])?;
    Ok((commits, stat, limit(patch, PATCH_LIMIT)))
}

/// O `git log --oneline` do ramo atual contra a base.
pub fn pr_commits(cwd: &Path, base: &str) -> Result<String, String> {
    let base_ref = if git(cwd, &["rev-parse", "--verify", "--quiet", &format!("origin/{base}")]).is_ok() { format!("origin/{base}") } else { base.to_owned() };
    git(cwd, &["log", "--oneline", &format!("{base_ref}..HEAD")])
}

/// O `git diff --numstat` do ramo atual contra a base.
pub fn pr_numstat(cwd: &Path, base: &str) -> Result<Vec<crate::textgen::Change>, String> {
    let base_ref = if git(cwd, &["rev-parse", "--verify", "--quiet", &format!("origin/{base}")]).is_ok() { format!("origin/{base}") } else { base.to_owned() };
    Ok(crate::textgen::parse_numstat(&git(cwd, &["diff", "--numstat", &format!("{base_ref}...HEAD")])?))
}

/// O endereço do PR na saída do `gh pr create`.
pub fn pr_url(output: &str) -> Option<String> {
    output.split_whitespace().find(|w| {
        w.starts_with("https://")
            && (w.contains("/pull/") || w.contains("/pulls/") || w.contains("/merge_requests/") || w.contains("/pull-requests/") || w.contains("/pullrequest/"))
    }).map(|w| w.trim_end_matches(['.', ')']).to_owned())
}

pub fn create_pr(cwd: &Path, base: &str, title: &str, body: &str) -> Result<String, String> {
    if title.trim().is_empty() {
        return Err("Escreva o título do PR.".into());
    }
    if let Ok(remoto) = git(cwd, &["remote", "get-url", "origin"]) {
        if crate::controle_codigo::reconhecer_remoto(remoto.trim()).is_some() {
            return crate::controle_codigo::abrir_pedido(cwd, base, title, body);
        }
    }
    let out = run_program("gh", cwd, &["pr", "create", "--base", base, "--title", title.trim(), "--body-file", "-"], Some(body))?;
    pr_url(&out).ok_or_else(|| format!("O gh não devolveu o endereço do PR: {out}"))
}

mod acompanhar;
mod ramos;
pub use acompanhar::*;
pub use ramos::*;

/// Apaga uma pasta de teste com repositório Git. No Windows, enquanto outra thread ainda lê o Git da pasta (o app
/// relê o status em segundo plano), o `remove_dir_all` falha com "arquivo em uso" (erro 32). Por isso tenta de novo
/// por até `wait`, em vez de ignorar o erro e deixar a pasta no temp.
#[cfg(test)]
pub(crate) fn remove_tree(dir: &Path, wait: std::time::Duration) -> std::io::Result<()> {
    let started = std::time::Instant::now();
    loop {
        match std::fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(_) if !dir.exists() => return Ok(()),
            Err(error) if started.elapsed() >= wait => return Err(error),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../tests/regression/painel-git-ramos-worktrees-prs.rs"]
mod painel_git_ramos_worktrees_prs;
