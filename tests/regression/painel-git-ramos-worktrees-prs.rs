// Recurso novo: lista de ramos, worktrees e PRs do painel direito (BranchPicker, worktrees, PullRequest do T3).
use super::*;

#[test]
fn ramos_marcam_o_atual_e_o_remoto() {
    let b = parse_branches("main|*|origin/main\nfeat/x| |\n");
    assert_eq!(b.len(), 2);
    assert!(b[0].current && b[0].upstream.as_deref() == Some("origin/main"));
    assert!(!b[1].current && b[1].upstream.is_none());
}

#[test]
fn worktrees_lidas_do_porcelain() {
    let w = parse_worktrees("worktree /a/repo\nHEAD abc\nbranch refs/heads/main\n\nworktree /a/wt\nHEAD def\nbranch refs/heads/v017/x\n");
    assert_eq!(w.len(), 2);
    assert_eq!(w[1].branch.as_deref(), Some("v017/x"));
}

#[test]
fn lista_de_prs_ignora_item_sem_numero_e_erra_em_texto_ruim() {
    let lista = parse_pr_list(r#"[{"number":7,"title":"A","state":"OPEN","headRefName":"b","url":"u","author":{"login":"eu"}},{"title":"sem número"}]"#).unwrap();
    assert_eq!(lista.len(), 1);
    assert_eq!(lista[0].author, "eu");
    assert!(parse_pr_list("nada").is_err());
}

#[test]
fn trocar_de_ramo_funciona_num_repositorio_real() {
    let dir = std::env::temp_dir().join(format!("rizoma-ramos-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    for args in [vec!["init", "-q", "-b", "main"], vec!["config", "user.email", "t@r.local"], vec!["config", "user.name", "T"], vec!["config", "commit.gpgsign", "false"]] {
        git(&dir, &args).unwrap();
    }
    std::fs::write(dir.join("a.txt"), "um\n").unwrap();
    git(&dir, &["add", "-A"]).unwrap();
    git(&dir, &["-c", "core.hooksPath=NUL", "commit", "-q", "-m", "i"]).unwrap();
    git(&dir, &["branch", "outro"]).unwrap();
    checkout(&dir, "outro").unwrap();
    let b = branches(&dir).unwrap();
    assert!(b.iter().any(|x| x.name == "outro" && x.current));
    assert!(worktrees(&dir).unwrap().len() == 1);
    let _ = std::fs::remove_dir_all(&dir);
}
