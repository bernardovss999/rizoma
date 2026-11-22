use std::{fs, path::Path, process::Command};

fn git(cwd: &Path, args: &[&str]) {
    let output = Command::new("git").current_dir(cwd).args(args).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

// Bug: duas conversas editavam a mesma pasta e os diffs incluíam mudanças da outra thread.
#[test]
fn duas_conversas_com_worktree_trabalham_sem_sobrescrever_a_origem() {
    let root = std::env::temp_dir().join(format!("rizoma-worktree-teste-{}-{}", std::process::id(), crate::threads::now_ms()));
    let repo = root.join("projeto");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    fs::write(repo.join("app.txt"), "base").unwrap();
    git(&repo, &["add", "app.txt"]);
    git(&repo, &["-c", "user.name=Fixture", "-c", "user.email=fixture@invalid", "commit", "-qm", "base"]);
    fs::write(repo.join("app.txt"), "mudança do usuário").unwrap();
    let a = crate::worktree::create(&repo, "t-a").unwrap();
    let b = crate::worktree::create(&repo, "t-b").unwrap();
    fs::write(a.join("app.txt"), "da primeira thread").unwrap();
    assert_eq!(fs::read_to_string(b.join("app.txt")).unwrap(), "base");
    assert_eq!(fs::read_to_string(repo.join("app.txt")).unwrap(), "mudança do usuário");
    assert!(crate::worktree::create(&repo, "t-a").is_err());
    fs::remove_dir_all(root).unwrap();
}
