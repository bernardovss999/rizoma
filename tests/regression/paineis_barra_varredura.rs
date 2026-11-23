// Varredura de ação da barra lateral (resolveSidebarSweepKeys / startActionSweep): arrastar do botão Arquivar de uma linha sobre outras arquiva a faixa toda.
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
fn faixa_da_varredura_segue_a_ordem_e_pula_o_que_nao_vale() {
    let l: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
    assert_eq!(crate::desktop::barra_lateral::faixa_da_varredura(&l, "b", "d", |k| k != "c"), vec!["b", "d"]);
    assert_eq!(crate::desktop::barra_lateral::faixa_da_varredura(&l, "d", "b", |_| true), vec!["b", "c", "d"]);
    assert!(crate::desktop::barra_lateral::faixa_da_varredura(&l, "x", "b", |_| true).is_empty());
}

#[test]
fn arrastar_do_botao_arquivar_arquiva_a_faixa() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        for (i, t) in ["Alfa", "Beta", "Gama"].iter().enumerate() {
            app.threads.push(thread(&format!("t{i}"), &format!("{t} conversa")));
        }
        app
    });
    h.run_steps(6);
    let ordem = crate::desktop::barra_logica::visible_order(&h.state().threads, h.state().t3.side.sort);
    let titulo = |h: &Harness<'static, Desktop>, id: &str| h.state().threads.iter().find(|t| t.id == id).unwrap().title.clone();
    let (primeira, ultima) = (titulo(&h, ordem.first().unwrap()), titulo(&h, ordem.last().unwrap()));
    let r1 = h.get_by_label_contains(&primeira).rect();
    let r3 = h.get_by_label_contains(&ultima).rect();
    // passa o mouse na primeira linha para o botão Arquivar aparecer, aperta nele e arrasta até a última
    h.input_mut().events.push(egui::Event::PointerMoved(r1.center()));
    h.run_steps(2);
    let botao = h.get_by_label("Arquivar").rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(botao));
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::PointerButton { pos: botao, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
    for k in 1..=6 {
        let p = botao + (egui::pos2(botao.x, r3.center().y) - botao) * (k as f32 / 6.0);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.run_steps(1);
    }
    h.input_mut().events.push(egui::Event::PointerButton { pos: egui::pos2(botao.x, r3.center().y), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(4);
    let arquivadas = h.state().threads.iter().filter(|t| t.archived).count();
    assert_eq!(arquivadas, 3, "a faixa inteira foi arquivada");
}
