// T3 #41193 / `resolveQuickAction`: ramo só atrás do upstream oferece "Fazer pull" (`pull --ff-only`, git real);
// à frente e atrás ao mesmo tempo vira "Sincronizar ref" com a dica de rebase/merge; só à frente segue "Enviar".
use crate::contratos::sincronizar_ramo::{self as sinc, Sincronizar};
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) fn git(cwd: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(cwd)
        .args(["-c", "user.name=Teste", "-c", "user.email=teste@exemplo.invalid", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .expect("git disponível");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// Origem nua + dois clones (`a` e `b`), um commit inicial já enviado. Devolve (raiz, a, b).
pub(crate) fn origem_e_dois_clones(nome: &str) -> (PathBuf, PathBuf, PathBuf) {
    let raiz = std::env::temp_dir().join(format!("rizoma-{nome}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&raiz).unwrap();
    git(&raiz, &["init", "--bare", "-q", "origem.git"]);
    git(&raiz, &["clone", "-q", "origem.git", "a"]);
    let a = raiz.join("a");
    std::fs::write(a.join("leia.txt"), "um\n").unwrap();
    git(&a, &["add", "-A"]);
    git(&a, &["commit", "-q", "-m", "primeiro"]);
    git(&a, &["push", "-q", "-u", "origin", "HEAD:main"]);
    git(&raiz, &["clone", "-q", "-b", "main", "origem.git", "b"]);
    let b = raiz.join("b");
    (raiz, a, b)
}

pub(crate) fn commit_e_envia(repo: &Path, arquivo: &str, texto: &str) {
    std::fs::write(repo.join(arquivo), texto).unwrap();
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", arquivo]);
    git(repo, &["push", "-q"]);
}

#[test]
fn ramo_atras_do_upstream_faz_pull_e_fica_alinhado() {
    let (raiz, a, b) = origem_e_dois_clones("pull");
    commit_e_envia(&a, "novo.txt", "dois\n");
    git(&b, &["fetch", "-q"]);
    let antes = crate::gitops::status(&b).unwrap();
    assert_eq!((antes.ahead, antes.behind), (0, 1), "o clone b ficou um commit atrás");
    assert_eq!(sinc::sincronizar(&antes), Sincronizar::Pull);
    let nota = sinc::pull(&b, &antes).unwrap();
    assert_eq!(nota, "Pull concluído: main atualizada a partir de origin/main.");
    assert!(b.join("novo.txt").exists(), "o arquivo do upstream chegou");
    let depois = crate::gitops::status(&b).unwrap();
    assert_eq!((depois.ahead, depois.behind), (0, 0));
    assert_eq!(sinc::sincronizar(&depois), Sincronizar::Nada);
    // De novo, sem nada novo: "Já está atualizado".
    assert_eq!(sinc::pull(&b, &depois).unwrap(), "Já está atualizado: main já está sincronizada.");
    let _ = crate::gitops::remove_tree(&raiz, std::time::Duration::from_secs(10));
}

#[test]
fn ramo_divergido_nao_faz_pull_nem_envia() {
    let (raiz, a, b) = origem_e_dois_clones("divergiu");
    commit_e_envia(&a, "de-a.txt", "a\n");
    std::fs::write(b.join("de-b.txt"), "b\n").unwrap();
    git(&b, &["add", "-A"]);
    git(&b, &["commit", "-q", "-m", "de b"]);
    git(&b, &["fetch", "-q"]);
    let st = crate::gitops::status(&b).unwrap();
    assert_eq!((st.ahead, st.behind), (1, 1));
    assert_eq!(sinc::sincronizar(&st), Sincronizar::Divergiu);
    // O pull --ff-only recusa criar merge e o erro vem com o título do T3.
    let erro = sinc::pull(&b, &st).unwrap_err();
    assert!(erro.starts_with("Falha no pull: "), "{erro}");
    let _ = crate::gitops::remove_tree(&raiz, std::time::Duration::from_secs(10));
}

#[test]
fn decisao_segue_a_ordem_do_t3() {
    let base = crate::gitops::Status {
        branch: Some("feat".into()),
        upstream: Some("origin/feat".into()),
        has_remote: true,
        ..Default::default()
    };
    assert_eq!(sinc::sincronizar(&crate::gitops::Status { ahead: 2, ..base.clone() }), Sincronizar::Enviar(2));
    assert_eq!(sinc::sincronizar(&crate::gitops::Status { behind: 3, ..base.clone() }), Sincronizar::Pull);
    // Com alterações o commit vem antes; sem upstream ou sem ramo, nada de sincronizar.
    let sujo = crate::gitops::Status { behind: 1, changed: vec![(" M".into(), "a.rs".into())], ..base.clone() };
    assert_eq!(sinc::sincronizar(&sujo), Sincronizar::Nada);
    assert_eq!(sinc::sincronizar(&crate::gitops::Status { behind: 1, upstream: None, ..base.clone() }), Sincronizar::Nada);
    assert_eq!(sinc::sincronizar(&crate::gitops::Status { behind: 1, branch: None, ..base.clone() }), Sincronizar::Nada);
    assert_eq!(sinc::ROTULO_PULL, "Fazer pull");
}
