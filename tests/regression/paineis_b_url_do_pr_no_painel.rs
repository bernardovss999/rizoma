// useOpenPanelPullRequestUrl: com o PR ligado aberto no painel, "Copiar link" (clique real) copia o endereço do PR mesmo antes do detalhe chegar.
use crate::desktop::*;
use eframe::egui::{self, vec2};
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
fn copiar_link_do_pr_aberto_no_painel() {
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1"));
        app.open_thread("t1");
        app
    });
    h.run_steps(4);
    assert_eq!(crate::desktop::paineis::url_do_pr_no_painel(&h.ctx), None, "sem PR no painel, sem endereço");
    let url = "https://github.com/o/r/pull/42";
    h.state_mut().threads[0].watch_pr = url.into();
    h.run_steps(6);
    assert!(h.state().t3.diff_open, "o painel abriu no PR ligado");
    assert_eq!(crate::desktop::paineis::url_do_pr_no_painel(&h.ctx).as_deref(), Some(url));
    h.get_by_label("Copiar link").click();
    h.run_steps(2);
    let copiado: Option<String> = h.ctx.data(|d| d.get_temp(egui::Id::new("t3-ultimo-copiado")));
    assert_eq!(copiado.as_deref(), Some(url));
}
