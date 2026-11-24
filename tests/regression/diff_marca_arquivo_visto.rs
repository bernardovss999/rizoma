// O painel de diff marca o arquivo como visto, conta os vistos e avisa quando o arquivo muda depois (filesViewedStore do T3).
use crate::desktop::visto_no_diff::{MUDOU, ROTULO};
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};

fn diff(extra: &str) -> String {
    format!("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,1 +1,1 @@\n-velho\n+novo{extra}\ndiff --git a/b.rs b/b.rs\n--- a/b.rs\n+++ b/b.rs\n@@ -1,1 +1,1 @@\n-x\n+y\n")
}

fn espera(h: &mut Harness<'static, Desktop>, rotulo: &str) {
    for _ in 0..60 {
        h.run_steps(2);
        if h.query_by_label_contains(rotulo).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn marcar_visto_conta_e_avisa_quando_muda() {
    let raw = serde_json::json!({
        "id": "t-visto", "title": "Arquivos alterados", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "Mude.", "ok": true}, {"role": "agent", "text": "Mudei.", "ok": true, "diff": diff("")}],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1400.0, 1600.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-visto");
    h.state_mut().t3.diff_open = true;
    espera(&mut h, "0 de 2 arquivos vistos");
    assert!(h.query_by_label_contains("0 de 2 arquivos vistos").is_some());
    h.get_by_label(ROTULO).click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("1 de 2 arquivos vistos").is_some(), "o arquivo aberto conta como visto");
    // O agente mexe de novo no mesmo arquivo: a marca fica velha.
    h.state_mut().threads[0].messages[1].diff = diff(" de novo");
    espera(&mut h, MUDOU);
    assert!(h.query_by_label_contains(MUDOU).is_some(), "mudou depois de visto");
    assert!(h.query_by_label_contains("0 de 2 arquivos vistos").is_some());
}
