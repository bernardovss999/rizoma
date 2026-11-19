//! Pastas Git isoladas por conversa. A cópia de origem e seu índice ficam intactos.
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

pub fn create(cwd: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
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
