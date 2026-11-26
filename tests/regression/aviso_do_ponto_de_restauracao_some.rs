// Bug: a falha do ponto de restauração era escrita no texto da resposta: o resultado do turno a apagava (ou grudava nela).
use super::*;

#[test]
fn falha_do_ponto_de_restauracao_continua_na_conversa_depois_do_turno() {
    let repo = repo_com_filtro("exit 1");
    let mut h = app(|app| {
        app.harnesses = vec![cli_falso("Claude Code")];
        app.threads.push(conversa_cli("t-aviso", &repo));
        app.open_thread("t-aviso");
    });
    despachar(&mut h, 0);
    until(&mut h, "o turno terminar", |h| !h.state().threads[0].running());
    h.run_steps(4);
    let visivel = h.query_by_label_contains("ponto de restauração").is_some();
    let resposta = h.state().threads[0].messages.last().unwrap().text.clone();
    drop(h);
    let _ = crate::gitops::remove_tree(&repo, Duration::from_secs(5));
    assert!(visivel, "o aviso do ponto de restauração sumiu da conversa");
    assert!(resposta.starts_with("Não consegui começar"), "o aviso não se mistura à resposta: {resposta}");
}
