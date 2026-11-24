// T3 #41193: com o ramo um commit atrás do upstream, o painel Git mostra "Fazer pull"; o clique real traz o commit
// (git de verdade em pasta temporária) e o painel diz "Pull concluído".
use crate::desktop::*;
use crate::regression::paridade_d::painel_git_fazer_pull::{commit_e_envia, git, origem_e_dois_clones};
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn thread_em(cwd: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": "t-pull", "title": "Conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn espera(h: &mut Harness<'static, Desktop>, o_que: &str, mut pronto: impl FnMut(&Harness<'static, Desktop>) -> bool) {
    for _ in 0..600 {
        h.run_steps(1);
        if pronto(h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("não apareceu: {o_que}");
}

#[test]
fn fazer_pull_pelo_painel_git_com_clique() {
    let (raiz, a, b) = origem_e_dois_clones("pull-clique");
    commit_e_envia(&a, "novo.txt", "dois\n");
    git(&b, &["fetch", "-q"]);
    let cwd = b.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread_em(&cwd));
        app.open_thread("t-pull");
        app
    });
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().open_git(&ctx, 0);
    espera(&mut h, "Fazer pull", |h| h.query_by_label("Fazer pull").is_some());
    assert!(h.query_by_label("Enviar 0 commit(s)").is_none());
    h.get_by_label("Fazer pull").click();
    espera(&mut h, "Pull concluído", |h| h.query_by_label_contains("Pull concluído").is_some());
    assert!(b.join("novo.txt").exists(), "o commit do upstream chegou na pasta");
    // O status relido some com o botão: o ramo está alinhado.
    espera(&mut h, "botão sumir", |h| h.query_by_label("Fazer pull").is_none());
    drop(h);
    let _ = crate::gitops::remove_tree(&raiz, std::time::Duration::from_secs(30));
}
