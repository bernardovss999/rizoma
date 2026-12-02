// Bug: o turno do modo Criar só começava depois do `git add` do ponto de restauração; no vault do Drive esse git não
// voltava e a conversa ficava "Rodando" sem resposta (a 0.2.2 esperava para sempre, a 0.2.3 até 2 min).
use super::*;

#[test]
fn git_lento_do_ponto_nao_segura_o_inicio_do_turno() {
    let marca = std::env::temp_dir().join(format!("rizoma-liberar-espera-{}-{}", std::process::id(), crate::threads::now_ms()));
    let repo = repo_com_filtro(&filtro_preso(&marca));
    let mut h = app(|app| {
        app.harnesses = vec![cli_falso("Claude Code")];
        app.threads.push(conversa_cli("t-espera", &repo));
        app.cb.bg.espera_do_ponto = Duration::from_millis(300);
    });
    despachar(&mut h, 0);
    // O git segue preso (o filtro só solta com a marca); o turno tem de começar mesmo assim.
    let limite = std::time::Instant::now() + Duration::from_secs(30);
    while std::time::Instant::now() < limite && h.state().threads[0].running() {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(30));
    }
    let comecou = !h.state().threads[0].running();
    let ultima = h.state().threads[0].messages.last().unwrap().clone();
    std::fs::write(&marca, "").unwrap();
    drop(h);
    let _ = crate::gitops::remove_tree(&repo, Duration::from_secs(30));
    let _ = std::fs::remove_file(&marca);
    assert!(comecou, "o turno ficou esperando o git do ponto de restauração");
    assert!(ultima.text.starts_with("Não consegui começar"), "o turno devia chegar à abertura do CLI: {}", ultima.text);
    assert!(ultima.aviso.contains("ponto de restauração"), "a conversa não avisa que seguiu sem o ponto: {:?}", ultima.aviso);
    assert!(ultima.checkpoint.is_empty(), "o ponto que chegou depois do início não vale para este turno");
}
