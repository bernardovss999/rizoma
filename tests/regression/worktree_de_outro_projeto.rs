// Bug: a worktree pedida num projeto entrava na conversa nova do projeto aberto depois (o agente trabalhava na pasta errada).
use super::*;
use crate::desktop::segundo_plano::WorktreePronta;

#[test]
fn worktree_pronta_de_outro_projeto_nao_entra_na_conversa() {
    let outro = temp_repo();
    let aqui = temp_repo();
    let (pasta_alheia, origem) = (outro.join("wt").to_string_lossy().into_owned(), outro.to_string_lossy().into_owned());
    let mut h = app(|app| {
        app.harnesses = vec![cli_falso("Claude Code")];
        app.target = Some(Target::Cli { label: "Claude Code".into() });
        app.cwd = aqui.to_string_lossy().into_owned();
        app.t3.mode = "talk".into();
        app.access = "read".into();
    });
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.composer = "Explique o projeto".into();
    app.t3.new_worktree = true;
    app.cb.bg.wt_ready = Some(WorktreePronta { id: "t-alheia".into(), pasta: pasta_alheia.clone(), origem: origem.clone() });
    assert!(app.oferece_worktree());
    app.send(&ctx);
    assert!(app.threads.iter().all(|t| t.cwd != pasta_alheia), "a conversa nasceu na worktree de outro projeto");
    assert!(app.cb.bg.wt_ready.as_ref().is_some_and(|w| w.origem == origem), "a worktree do outro projeto continua disponível lá");
    until(&mut h, "a worktree deste projeto", |h| !h.state().cb.bg.wt_busy);
    drop(h);
    for dir in [&outro, &aqui] {
        let _ = crate::gitops::remove_tree(dir, Duration::from_secs(5));
    }
}
