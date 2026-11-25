// "Copiar como Markdown" só valia para a primeira resposta desenhada em cada passada: a segunda saía como texto cru.
use crate::desktop::*;
use eframe::egui::{self, vec2, Event, PointerButton};
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn a_segunda_resposta_tambem_copia_o_markdown() {
    let raw = serde_json::json!({
        "id": "t-md2", "title": "Markdown", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Explique.", "ok": true},
            {"role": "agent", "text": "Primeira resposta com *itálico*.", "ok": true},
            {"role": "user", "text": "E mais?", "ok": true},
            {"role": "agent", "text": "Isto é **muito importante** mesmo.", "ok": true}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1100.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-md2");
    h.run_steps(8);
    let rect = h.get_by_label_contains("muito importante").rect();
    let (a, b) = (egui::pos2(rect.left() + 1.0, rect.center().y), egui::pos2(rect.right() - 1.0, rect.center().y));
    h.input_mut().events.push(Event::PointerMoved(a));
    h.run_steps(1);
    h.input_mut().events.push(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    for passo in 1..=6 {
        h.input_mut().events.push(Event::PointerMoved(a + (b - a) * (passo as f32 / 6.0)));
        h.run_steps(1);
    }
    h.input_mut().events.push(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    h.input_mut().events.push(Event::Copy);
    h.run_steps(1);
    let copiados: Vec<String> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::output::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    let ultimo = copiados.last().cloned().unwrap_or_default();
    assert!(ultimo.contains("**muito importante**"), "a área de transferência recebe o Markdown: {copiados:?}");
}
