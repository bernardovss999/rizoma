//! Worktree ligada e pasta `.t3` ainda não criada (`devHome.ts`).

use std::fs;
use std::path::{Path, PathBuf};

pub fn points_at_linked_worktree(git_file: &str) -> bool {
    let Some(gitdir) = git_file
        .split(['\n', '\r'])
        .map(str::trim)
        .find(|line| line.starts_with("gitdir:"))
        .map(|line| line["gitdir:".len()..].trim().to_owned())
    else {
        return false;
    };
    if gitdir.is_empty() {
        return false;
    }
    let normalized = gitdir.replace('\\', "/");
    let segments: Vec<&str> = normalized.split(['/', '\\']).filter(|segment| !segment.is_empty()).collect();
    segments.len() >= 3 && segments[segments.len() - 2] == "worktrees"
}

fn git_file_says_worktree(path: &Path) -> Option<bool> {
    let git = path.join(".git");
    let meta = fs::metadata(&git).ok()?;
    if !meta.is_file() {
        return Some(false);
    }
    let contents = fs::read_to_string(&git).unwrap_or_default();
    Some(points_at_linked_worktree(&contents))
}

pub fn resolve_git_worktree_path(cwd: &Path) -> Option<PathBuf> {
    let mut directory = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    loop {
        if let Some(linked) = git_file_says_worktree(&directory) {
            return linked.then(|| directory);
        }
        let parent = directory.parent()?.to_path_buf();
        if parent == directory {
            return None;
        }
        directory = parent;
    }
}

pub fn resolve_worktree_t3_home(cwd: &Path) -> Option<PathBuf> {
    Some(resolve_git_worktree_path(cwd)?.join(".t3"))
}
