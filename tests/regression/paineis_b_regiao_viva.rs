// useLiveRegion: copiar o link do PR (clique real) anuncia "Link do PR copiado." na árvore de acessibilidade; repetir ganha NBSP; some em 7 s.
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn thread(id: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": "Conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

#[test]
fn copiar_link_do_pr_anuncia_ao_leitor_de_tela() {
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1"));
        app.open_thread("t1");
        app
    });
    h.run_steps(4);
    h.state_mut().threads[0].watch_pr = "https://github.com/o/r/pull/42".into();
    h.run_steps(6);
    assert!(h.query_by_label("Link do PR copiado.").is_none());
    h.get_by_label("Copiar link").click();
    h.run_steps(2);
    h.get_by_label("Link do PR copiado.");
    h.get_by_label("Copiar link").click();
    h.run_steps(2);
    h.get_by_label("Link do PR copiado.\u{00A0}");
    h.run_steps(32);
    assert!(h.query(egui_kittest::kittest::by().label_contains("Link do PR copiado.")).is_none(), "limpo depois de 7 s");
}
