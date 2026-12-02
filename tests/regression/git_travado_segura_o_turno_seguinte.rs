// Bug: o git do ponto de restauração ia para uma fila única; um `git add` preso segurava o turno de todas as conversas seguintes.
use super::*;

#[test]
fn git_preso_numa_conversa_nao_segura_o_turno_da_outra() {
    let marca = std::env::temp_dir().join(format!("rizoma-liberar-fila-{}-{}", std::process::id(), crate::threads::now_ms()));
    let preso = repo_com_filtro(&filtro_preso(&marca));
    let livre = temp_repo();
    let mut h = app(|app| {
        app.harnesses = vec![cli_falso("Claude Code")];
        app.threads.push(conversa_cli("t-preso", &preso));
        app.threads.push(conversa_cli("t-livre", &livre));
        // Desde a 0.2.4 o turno desiste do ponto depois de alguns segundos; aqui ele precisa seguir esperando para o
        // teste ver que a outra conversa anda enquanto esta está presa.
        app.cb.bg.espera_do_ponto = Duration::from_secs(300);
    });
    despachar(&mut h, 0);
    despachar(&mut h, 1);
    assert_eq!(h.state().threads[0].messages[0].text, "responda apenas OK", "a mensagem entra antes do git");
    let limite = std::time::Instant::now() + Duration::from_secs(40);
    while std::time::Instant::now() < limite && h.state().threads[1].running() {
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(30));
    }
    let segundo_andou = !h.state().threads[1].running();
    let primeiro_esperando = h.state().threads[0].running();
    std::fs::write(&marca, "").unwrap();
    until(&mut h, "o primeiro turno depois do git", |h| !h.state().threads[0].running());
    drop(h);
    for dir in [&preso, &livre] {
        let _ = crate::gitops::remove_tree(dir, Duration::from_secs(5));
    }
    let _ = std::fs::remove_file(&marca);
    assert!(primeiro_esperando, "o git da primeira conversa devia estar preso");
    assert!(segundo_andou, "o git preso de uma conversa segurou o turno da outra");
}
