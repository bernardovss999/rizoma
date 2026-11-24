// Bug: a worktree nascia ao lado do repositório (dentro do Google Drive) e `remove` saía no primeiro erro sem apagar pasta nem ramo.
use super::*;
use std::fs;

fn repo() -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("rizoma-wt-fora-{}-{}", std::process::id(), crate::threads::now_ms()));
    let repo = root.join("projeto");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]).unwrap();
    fs::write(repo.join("app.txt"), "base").unwrap();
    git(&repo, &["add", "app.txt"]).unwrap();
    git(&repo, &["-c", "user.name=T", "-c", "user.email=t@invalid", "commit", "-qm", "base"]).unwrap();
    (root, repo)
}

#[test]
fn worktree_nasce_fora_da_pasta_do_repositorio() {
    let (root, repo) = repo();
    let wt = create(&repo, "t-fora").unwrap();
    assert!(!wt.starts_with(&root), "a worktree ficou ao lado do repositório: {}", wt.display());
    assert!(wt.is_dir());
    remove(&repo, "t-fora").unwrap();
    assert!(!wt.exists());
    let _ = crate::gitops::remove_tree(&root, std::time::Duration::from_secs(10));
}

#[test]
fn a_pasta_padrao_fica_nos_dados_locais_do_rizoma() {
    let base = base_padrao();
    assert!(base.ends_with(std::path::Path::new("Rizoma").join("worktrees")), "{}", base.display());
}

#[test]
fn remove_continua_e_apaga_a_pasta_mesmo_se_o_git_recusar() {
    let (root, repo) = repo();
    let wt = create(&repo, "t-trava").unwrap();
    // Uma worktree travada: `git worktree remove --force` recusa.
    git(&repo, &["worktree", "lock", wt.to_str().unwrap()]).unwrap();
    let _ = remove(&repo, "t-trava");
    assert!(!wt.exists(), "o primeiro erro do git deixou a pasta para trás");
    let _ = git(&repo, &["worktree", "prune"]);
    let _ = crate::gitops::remove_tree(&root, std::time::Duration::from_secs(10));
}
