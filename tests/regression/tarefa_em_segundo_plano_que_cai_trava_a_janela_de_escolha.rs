// Bug: se o trabalho em segundo plano entrava em pânico, o fecho `done` nunca rodava e `dialog`/`wt_busy` ficavam ligados para sempre ("Já há uma janela de escolha aberta").
#[test]
fn pânico_no_trabalho_em_segundo_plano_solta_as_travas_e_avisa() {
    let mut h = super::app(|d| {
        d.cb.bg.dialog = true;
        d.cb.bg.wt_busy = true;
    });
    let ctx = h.ctx.clone();
    h.state().cb.bg.spawn(&ctx, || -> u8 { panic!("falha de teste em segundo plano") }, |_, _| panic!("done não deve rodar"));
    h.run_steps(20);
    let d = h.state();
    assert!(!d.cb.bg.dialog, "a trava do diálogo ficou ligada depois do pânico");
    assert!(!d.cb.bg.wt_busy, "a trava da worktree ficou ligada depois do pânico");
    assert!(d.failed && !d.feedback.is_empty(), "a pessoa não foi avisada da falha");
}
