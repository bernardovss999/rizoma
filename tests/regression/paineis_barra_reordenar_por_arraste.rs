// Reordenar threads da barra lateral arrastando uma sobre a outra (Sidebar.logic do T3), com arraste real e a ordem gravada.
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

fn thread(id: &str, titulo: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

#[test]
fn arrastar_a_ultima_sobre_a_primeira_poe_ela_no_topo() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1", "Alfa conversa"));
        app.threads.push(thread("t2", "Beta conversa"));
        app.threads.push(thread("t3", "Gama conversa"));
        app
    });
    h.run_steps(6);
    let ordem_inicial = crate::desktop::barra_logica::visible_order(&h.state().threads, h.state().t3.side.sort);
    let ultima = ordem_inicial.last().cloned().unwrap();
    let primeira = ordem_inicial.first().cloned().unwrap();
    let titulo = |id: &str| h.state().threads.iter().find(|t| t.id == id).unwrap().title.clone();
    let (t_ult, t_pri) = (titulo(&ultima), titulo(&primeira));
    let de = h.get_by_label_contains(&t_ult).rect().center();
    let para = h.get_by_label_contains(&t_pri).rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(de));
    h.input_mut().events.push(egui::Event::PointerButton { pos: de, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.run_steps(1);
    for k in 1..=6 {
        let p = de + (para - de) * (k as f32 / 6.0);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.run_steps(1);
    }
    h.input_mut().events.push(egui::Event::PointerButton { pos: para, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(3);
    let depois = crate::desktop::barra_logica::visible_order(&h.state().threads, h.state().t3.side.sort);
    let na_tela = h.state().t3.side.ordem.aplicar(&depois);
    assert_eq!(na_tela.first(), Some(&ultima), "a thread arrastada foi para o topo: {:?}", h.state().t3.side.ordem);
}

// Itens "Pull requests" e "Issues" na barra lateral: cada um abre a própria tela na área principal (v0.2.1; antes o
// primeiro só ligava a aba de PRs do painel direito, que não aparecia sem conversa).
#[test]
fn item_de_pull_requests_na_barra_abre_a_tela_de_prs() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(6);
    h.get_by_label("Issues");
    assert!(!h.state().t3.diff_open);
    h.get_by_label("Pull requests").click();
    h.run_steps(4);
    assert_eq!(h.state().tela_da_forja(), Some(crate::desktop::paineis::Tela::Prs));
    assert!(!h.state().t3.diff_open, "o painel direito não é mexido");
    h.get_by_label("Issues").click();
    h.run_steps(4);
    assert_eq!(h.state().tela_da_forja(), Some(crate::desktop::paineis::Tela::Issues));
}
