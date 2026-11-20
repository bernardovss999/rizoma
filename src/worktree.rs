//! Pastas Git isoladas por conversa. A cópia de origem e seu índice ficam intactos.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code):
//! `apps/server/src/git/Layers/GitCore.ts` (`createWorktree` e `removeWorktree`).
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn git(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(cwd).args(args).stdin(Stdio::null());
    let output = crate::local::hidden(&mut cmd)
        .output()
        .map_err(|e| format!("Git indisponível: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().into())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().into())
    }
}

fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

pub fn create(cwd: &Path, id: &str) -> Result<PathBuf, String> {
    if !id_valido(id) {
        return Err("Identificador de conversa inválido.".into());
    }
    let root = PathBuf::from(
        git(cwd, &["rev-parse", "--show-toplevel"])
            .map_err(|error| format!("A worktree exige um repositório Git: {error}"))?,
    );
    let parent = root
        .parent()
        .ok_or("O repositório está na raiz do volume.")?;
    let name = root
        .file_name()
        .ok_or("Repositório sem nome.")?
        .to_string_lossy();
    let head = git(&root, &["rev-parse", "--verify", "HEAD"])
        .map_err(|_| "Faça um commit no repositório antes de criar uma worktree.")?;
    let relative = cwd.canonicalize().map_err(|e| e.to_string())?;
    let canonical_root = root.canonicalize().map_err(|e| e.to_string())?;
    let relative = relative
        .strip_prefix(&canonical_root)
        .map_err(|_| "Pasta fora do repositório.")?;
    let dir = parent.join(format!("{name}-rizoma-worktrees")).join(id);
    if dir.exists() {
        return Err("O caminho da worktree já existe.".into());
    }
    let dest = dir.to_str().ok_or("Caminho da worktree inválido.")?;
    let branch = format!("rizoma/{id}");
    // Desliga hooks Git para a operação de criação. Os CLIs continuam usando as regras normais do projeto.
    let no_hooks = if cfg!(windows) {
        "core.hooksPath=NUL"
    } else {
        "core.hooksPath=/dev/null"
    };
    git(
        &root,
        &[
            "-c", no_hooks, "worktree", "add", "-b", &branch, dest, &head,
        ],
    )?;
    let child = dir.join(relative);
    Ok(if child.is_dir() { child } else { dir })
}

/// Remove a worktree da conversa e o ramo `rizoma/<id>` (o `removeWorktree` do t3code). `cwd` é qualquer pasta do
/// repositório de origem ou da própria worktree. O ramo só some se a worktree saiu; sem a pasta, não há erro.
#[allow(dead_code)]
pub fn remove(cwd: &Path, id: &str) -> Result<(), String> {
    if !id_valido(id) {
        return Err("Identificador de conversa inválido.".into());
    }
    // `--git-common-dir` é o `.git` do repositório principal, mesmo quando `cwd` está dentro de uma worktree.
    let comum = git(cwd, &["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .map_err(|error| format!("A worktree exige um repositório Git: {error}"))?;
    let comum = PathBuf::from(comum);
    let root = comum.parent().ok_or("Repositório sem pasta de origem.")?.to_path_buf();
    let name = root.file_name().ok_or("Repositório sem nome.")?.to_string_lossy().into_owned();
    let dir = root
        .parent()
        .ok_or("O repositório está na raiz do volume.")?
        .join(format!("{name}-rizoma-worktrees"))
        .join(id);
    if dir.exists() {
        let dest = dir.to_str().ok_or("Caminho da worktree inválido.")?;
        git(&root, &["worktree", "remove", "--force", dest])?;
        // Sobras que o Git não rastreia (pastas geradas por um CLI) não podem deixar a pasta para trás.
        let _ = std::fs::remove_dir_all(&dir);
    }
    let _ = git(&root, &["worktree", "prune"]);
    let branch = format!("rizoma/{id}");
    if git(&root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok() {
        git(&root, &["branch", "-D", &branch])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn remove_apaga_a_pasta_e_o_ramo_da_conversa_sem_tocar_na_origem() {
        let root = std::env::temp_dir().join(format!("rizoma-worktree-remove-{}-{}", std::process::id(), crate::threads::now_ms()));
        let repo = root.join("projeto");
        fs::create_dir_all(&repo).unwrap();
        for args in [&["init", "-q"][..], &["add", "-A"]] {
            git(&repo, args).unwrap();
        }
        fs::write(repo.join("app.txt"), "base").unwrap();
        git(&repo, &["add", "app.txt"]).unwrap();
        git(&repo, &["-c", "user.name=Fixture", "-c", "user.email=fixture@invalid", "commit", "-qm", "base"]).unwrap();
        let a = create(&repo, "t-a").unwrap();
        fs::write(a.join("lixo.tmp"), "sobra").unwrap();
        assert!(a.exists());
        // De dentro da própria worktree também acha o repositório de origem.
        remove(&a, "t-a").unwrap();
        assert!(!a.exists(), "a pasta da worktree devia ter sido apagada");
        assert!(git(&repo, &["rev-parse", "--verify", "--quiet", "refs/heads/rizoma/t-a"]).is_err(), "o ramo devia ter sumido");
        assert_eq!(fs::read_to_string(repo.join("app.txt")).unwrap(), "base");
        remove(&repo, "t-a").unwrap(); // idempotente
        assert!(remove(&repo, "../fora").is_err());
        crate::gitops::remove_tree(&root, std::time::Duration::from_secs(10)).unwrap();
    }
}
