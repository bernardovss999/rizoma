// Cliques rápidos em conversas diferentes da barra lateral abrem cada uma; não viram "renomear" (T3 #41258).
// O egui conta o duplo clique só pelo tempo, mesmo em pontos diferentes: sem conferir a linha, o segundo clique
// rápido abria o renomear em vez de abrir a outra conversa.
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};

fn thread(id: &str, titulo: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1", "Alfa conversa"));
        app.threads.push(thread("t2", "Beta conversa"));
        app
    });
    h.run_steps(6);
    h
}

/// Clique cru (apertar e soltar no mesmo quadro): dois seguidos ficam dentro do tempo de duplo clique do egui.
fn clicar(h: &mut Harness<'static, Desktop>, ponto: eframe::egui::Pos2) {
    h.input_mut().events.push(eframe::egui::Event::PointerMoved(ponto));
    h.input_mut().events.push(eframe::egui::Event::PointerButton { pos: ponto, button: eframe::egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.input_mut().events.push(eframe::egui::Event::PointerButton { pos: ponto, button: eframe::egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.step();
}

#[test]
fn segundo_clique_rapido_em_outra_linha_abre_a_conversa() {
    let mut h = app();
    let alfa = h.get_by_label("Alfa conversa").rect().center();
    let beta = h.get_by_label("Beta conversa").rect().center();
    // Relógio fixo: 100 ms entre os cliques, qualquer que seja o número de passadas que o quadro leve nesta máquina.
    h.input_mut().time = Some(10.0);
    clicar(&mut h, alfa);
    assert_eq!(h.state().current.as_deref(), Some("t1"));
    h.input_mut().time = Some(10.1);
    clicar(&mut h, beta);
    h.run_steps(3);
    assert_eq!(h.state().current.as_deref(), Some("t2"), "o clique rápido na outra linha abre a conversa");
    assert!(h.state().t3.rename.is_none(), "e não entra em renomear");
}

#[test]
fn duplo_clique_na_linha_aberta_ainda_renomeia() {
    let mut h = app();
    h.get_by_label_contains("Alfa conversa").click();
    h.run_steps(3);
    // Aberta, o título aparece também no cabeçalho: clica na linha da barra (à esquerda).
    let na_barra = |h: &Harness<'static, Desktop>| h.query_all_by_label("Alfa conversa").find(|n| n.rect().left() < 300.0).expect("linha na barra").rect().center();
    let ponto = na_barra(&h);
    clicar(&mut h, ponto);
    clicar(&mut h, ponto);
    h.run_steps(3);
    assert!(h.state().t3.rename.is_some(), "duplo clique na conversa aberta abre o campo de renomear");
}
