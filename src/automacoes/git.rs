//! O git das tarefas agendadas: as branches do projeto para o seletor de branch base (e se a pasta é um repositório)
//! e a worktree nova que parte da branch base escolhida, local ou do remoto.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/WorktreeBaseBranchPicker.tsx` (branches e `startFromOrigin`) e
//! `apps/server/src/scheduledTasks/ScheduledTaskService.ts` (pasta sem git não guarda worktree).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn git(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(cwd).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = crate::local::hidden(&mut cmd).output().map_err(|e| format!("Git indisponível: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// As branches do projeto: (nome, é a padrão). `Err` quando a pasta não é um repositório Git.
pub fn branches(cwd: &Path) -> Result<Vec<(String, bool)>, String> {
    git(cwd, &["rev-parse", "--show-toplevel"])?;
    let padrao = git(cwd, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).ok().map(|r| r.trim_start_matches("origin/").to_owned());
    let lista = git(cwd, &["for-each-ref", "--format=%(refname:short)", "refs/heads", "refs/remotes"])?;
    let mut out: Vec<(String, bool)> = Vec::new();
    for nome in lista.lines().map(str::trim).filter(|n| !n.is_empty() && !n.ends_with("/HEAD") && *n != "origin") {
        let e_padrao = padrao.as_deref() == Some(nome);
        if !out.iter().any(|(n, _)| n == nome) {
            out.push((nome.to_owned(), e_padrao));
        }
    }
    Ok(out)
}

/// Uma worktree nova da conversa `id` que começa na branch base (`origin/<base>` com `do_remoto`). A cópia de
/// origem fica intacta: o ajuste roda só dentro da worktree recém-criada.
pub fn worktree_da_base(cwd: &Path, id: &str, base: &str, do_remoto: bool) -> Result<PathBuf, String> {
    let dir = crate::worktree::create(cwd, id)?;
    let base = base.trim();
    if base.is_empty() {
        return Ok(dir);
    }
    let alvo = if do_remoto {
        let local = base.trim_start_matches("origin/");
        // Sem rede, o último estado conhecido do remoto ainda serve.
        let _ = git(&dir, &["fetch", "origin", local]);
        format!("origin/{local}")
    } else {
        base.to_owned()
    };
    git(&dir, &["reset", "--hard", &alvo]).map_err(|e| format!("Não consegui partir de {alvo}: {e}"))?;
    Ok(dir)
}
