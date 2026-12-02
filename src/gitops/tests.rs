//! Testes das ações de Git: execução com prazo, worktrees, revisão do PR, status, commit, ramos e CI.

use super::*;

// Bug original: o corpo ia ao stdin na thread do chamador, antes de ler a saída; corpo grande travava o programa.
#[test]
fn corpo_grande_no_stdin_nao_trava_o_programa() {
    let corpo = "linha de descrição do pedido
".repeat(200_000);
    let saida = run_program("git", &std::env::temp_dir(), &["hash-object", "--stdin"], Some(&corpo)).unwrap();
    assert_eq!(saida.len(), 40, "esperava o hash do conteúdo, veio {saida:?}");
}

fn repo() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-gitops-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    for args in [
        vec!["init", "-q", "-b", "main"],
        vec!["config", "user.email", "teste@rizoma.local"],
        vec!["config", "user.name", "Teste"],
        vec!["config", "commit.gpgsign", "false"],
        vec!["config", "core.hooksPath", if cfg!(windows) { "NUL" } else { "/dev/null" }],
    ] {
        git(&dir, &args).unwrap();
    }
    std::fs::write(dir.join("a.txt"), "um\n").unwrap();
    git(&dir, &["add", "-A"]).unwrap();
    git(&dir, &["commit", "-q", "-m", "inicio"]).unwrap();
    dir
}

// Recurso novo: criar e limpar worktree pela interface (a principal é protegida).
#[test]
fn worktree_cria_lista_e_remove_sem_tocar_na_principal() {
    let dir = repo();
    let nova = worktree_add(&dir, "feat/teste").unwrap();
    assert!(nova.join("a.txt").exists());
    let lista = worktrees(&dir).unwrap();
    assert_eq!(lista.len(), 2);
    assert!(lista.iter().any(|w| w.branch.as_deref() == Some("feat/teste")));
    assert!(worktree_remove(&dir, &lista[0].path).is_err());
    worktree_remove(&dir, &nova.to_string_lossy()).unwrap();
    assert_eq!(worktrees(&dir).unwrap().len(), 1);
    assert!(worktree_add(&dir, "  ").is_err());
    remove_tree(&dir, std::time::Duration::from_secs(5)).unwrap();
    let _ = remove_tree(&nova, std::time::Duration::from_secs(1));
}

#[test]
fn revisao_do_pr_junta_revisoes_comentarios_e_linhas_do_codigo() {
    let view = r#"{"number":42,"title":"Busca nova","url":"https://github.com/o/r/pull/42","state":"OPEN","reviewDecision":"CHANGES_REQUESTED","mergeable":"MERGEABLE",
            "reviews":[{"author":{"login":"ana"},"state":"CHANGES_REQUESTED","body":"Falta teste."},{"author":{"login":"bia"},"state":"COMMENTED","body":""},{"author":{"login":"caio"},"state":"APPROVED","body":""}],
            "comments":[{"author":{"login":"dani"},"body":"Boa!"},{"author":{"login":"eva"},"body":"  "}]}"#;
    let inline = r#"[{"user":{"login":"ana"},"path":"src/busca.rs","line":12,"body":"unwrap aqui pode cair"},{"user":{"login":"ana"},"path":"src/x.rs","line":null,"original_line":7,"body":"renomear"}]"#;
    let r = parse_pr_review(view, inline).unwrap();
    assert_eq!((r.number, r.decision.as_str(), r.mergeable.as_str()), (42, "CHANGES_REQUESTED", "MERGEABLE"));
    let authors: Vec<&str> = r.notes.iter().map(|n| n.author.as_str()).collect();
    assert_eq!(authors, ["ana", "caio", "dani", "ana", "ana"], "revisão vazia 'COMMENTED' e comentário em branco saem");
    assert_eq!(r.notes[3].path, "src/busca.rs");
    assert_eq!(r.notes[4].line, Some(7), "sem `line`, usa `original_line`");
    assert_eq!(r.open_points(), 3);
    let prompt = review_fix_prompt(&r);
    assert!(prompt.contains("PR #42 — Busca nova"));
    assert!(prompt.contains("ana (pediu mudanças): Falta teste."));
    assert!(prompt.contains("em `src/busca.rs:12`: unwrap aqui pode cair"));
    assert!(!prompt.contains("caio (aprovou)"), "aprovação sem texto não vira ponto a resolver");
    assert!(prompt.contains("Não faça push"));
}

#[test]
fn revisao_com_resposta_ilegivel_vira_erro_e_integrar_usa_squash_por_padrao() {
    assert!(parse_pr_review("not json", "").is_err());
    assert_eq!(merge_args("7", ""), ["pr", "merge", "7", "--squash"]);
    assert_eq!(merge_args("7", "rebase"), ["pr", "merge", "7", "--rebase"]);
    assert_eq!(merge_args("7", "merge"), ["pr", "merge", "7", "--merge"]);
}

#[test]
fn status_porcelain_v2_le_ramo_contagens_e_arquivos() {
    let raw = "# branch.oid abc\n# branch.head feat/x\n# branch.upstream origin/feat/x\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b src/a.rs\n2 R. N... 100644 100644 100644 a b R100 novo.rs\tvelho.rs\n? solto.txt\n";
    let s = parse_status(raw);
    assert_eq!(s.branch.as_deref(), Some("feat/x"));
    assert_eq!(s.upstream.as_deref(), Some("origin/feat/x"));
    assert_eq!((s.ahead, s.behind), (2, 1));
    assert_eq!(s.changed, vec![(".M".into(), "src/a.rs".into()), ("R.".into(), "novo.rs".into()), ("??".into(), "solto.txt".into())]);
    assert_eq!(parse_status("# branch.head (detached)\n").branch, None);
}

#[test]
fn commit_real_prepara_tudo_e_grava_assunto_e_corpo() {
    let dir = repo();
    std::fs::write(dir.join("a.txt"), "um\ndois\n").unwrap();
    std::fs::write(dir.join("b.txt"), "novo\n").unwrap();
    let (summary, patch) = stage_all(&dir).unwrap();
    assert!(summary.contains("a.txt") && summary.contains("b.txt"));
    assert!(patch.contains("+dois"));
    let sha = commit(&dir, "Adiciona b e segunda linha", "- detalhe").unwrap();
    assert!(!sha.is_empty());
    let log = git(&dir, &["log", "-1", "--format=%s%n%b"]).unwrap();
    assert!(log.starts_with("Adiciona b e segunda linha") && log.contains("- detalhe"));
    assert!(commit(&dir, "vazio", "").unwrap_err().contains("nada preparado"));
    let s = status(&dir).unwrap();
    assert_eq!(s.branch.as_deref(), Some("main"));
    assert_eq!(s.default_branch.as_deref(), Some("main"));
    assert!(s.on_default() && s.changed.is_empty() && !s.has_remote);
    assert!(push(&dir, &s).unwrap_err().contains("origin"));
    let name = new_branch(&dir, "Feat/Menu Mobile!!").unwrap();
    assert_eq!(name, "feat/menu-mobile");
    assert_eq!(status(&dir).unwrap().branch.as_deref(), Some("feat/menu-mobile"));
    remove_tree(&dir, std::time::Duration::from_secs(5)).unwrap();
}

#[test]
fn ramo_sugerido_vira_nome_valido() {
    assert_eq!(sanitize_branch("  fix: login quebrado "), "fix-login-quebrado");
    assert_eq!(sanitize_branch("feat//a..b"), "feat/a.b");
    assert_eq!(sanitize_branch("---"), "");
    assert!(sanitize_branch(&"x".repeat(100)).len() <= 60);
}

#[test]
fn checagens_da_ci_e_pedido_de_correcao() {
    let raw = r#"[{"name":"testes","bucket":"fail","link":"https://github.com/o/r/actions/runs/123456/job/789"},{"name":"lint","bucket":"pass","link":"https://github.com/o/r/actions/runs/123456/job/790"},{"name":"deploy","bucket":"pending","link":""}]"#;
    let checks = parse_checks(raw);
    assert_eq!(checks.len(), 3);
    assert_eq!(checks[0].bucket, "fail");
    assert_eq!(run_id(&checks[0].link), Some("123456"));
    assert_eq!(run_id("https://vercel.com/x"), None);
    assert!(parse_checks("nada").is_empty());
    let prompt = ci_fix_prompt("https://github.com/o/r/pull/7", &checks[..1], "  AssertionError: x\n");
    assert!(prompt.contains("- testes (https://github.com/o/r/actions/runs/123456/job/789)") && prompt.contains("AssertionError: x") && prompt.contains("Não faça push"));
    let i = Issue { number: 12, title: "Menu não fecha".into(), url: "https://github.com/o/r/issues/12".into(), body: "No celular.".into() };
    let p = issue_prompt(&i);
    assert!(p.starts_with("Resolva a issue #12 — Menu não fecha") && p.contains("No celular."));
    assert!(issue_prompt(&Issue { body: String::new(), ..i }).contains("(sem descrição)"));
}

#[test]
fn endereco_do_pr_na_saida_do_gh() {
    assert_eq!(pr_url("Creating pull request\nhttps://github.com/o/r/pull/12\n").as_deref(), Some("https://github.com/o/r/pull/12"));
    assert_eq!(pr_url("nada"), None);
    assert_eq!(message("Assunto", ""), "Assunto\n");
    assert_eq!(message("Assunto", "corpo"), "Assunto\n\ncorpo\n");
}
