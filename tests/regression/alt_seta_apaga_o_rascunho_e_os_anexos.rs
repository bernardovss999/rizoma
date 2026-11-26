// Bug: Alt+↑ (editar a última da fila) trocava o rascunho do compositor pelo texto da fila e perdia os anexos dela.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t1", "title": "Fila", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": [{"role": "user", "text": "oi", "ok": true}, {"role": "agent", "text": "trabalhando"}],
            "queue": [
                {"text": "primeira", "contexts": [], "images": []},
                {"text": "segunda", "contexts": [{"title": "notas.md", "source": "nota", "text": "x"}], "images": ["C:/tmp/print-tela.png"]},
            ],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t1");
        app
    });
    h.run_steps(6);
    h
}

fn alt_cima(h: &mut Harness<'static, Desktop>) {
    let id = egui::Id::new(crate::desktop::agentico::COMPOSER_ID);
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(2);
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key: Key::ArrowUp, physical_key: None, pressed, repeat: false, modifiers: Modifiers::ALT });
        h.run_steps(1);
    }
    h.run_steps(3);
}

#[test]
fn editar_a_ultima_da_fila_preserva_o_rascunho_e_os_anexos() {
    let (tx, rx) = std::sync::mpsc::channel::<crate::sessions::Event>();
    let mut h = app();
    h.state_mut().runs.insert("t1".into(), crate::desktop::Run { events: rx, session: None, started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    h.state_mut().composer = "rascunho".into();
    h.run_steps(2);
    alt_cima(&mut h);
    assert_eq!(h.state().composer, "rascunho", "o rascunho continua no compositor");
    assert_eq!(h.state().threads[0].queue.len(), 2, "a mensagem continua na fila enquanto é editada");
    // A edição abre no próprio balão, já com o foco.
    h.input_mut().events.push(egui::Event::Text(" revista".into()));
    h.run_steps(2);
    h.get_by_label("Salvar edição").click();
    h.run_steps(3);
    let q = &h.state().threads[0].queue[1];
    assert_eq!(q.text, "segunda revista");
    assert_eq!((q.contexts.len(), q.images.len()), (1, 1), "os anexos ficaram na mensagem");
    assert_eq!(h.state().composer, "rascunho");
    drop(tx);
}

#[test]
fn com_uma_edicao_aberta_o_atalho_nao_troca_de_mensagem() {
    let (tx, rx) = std::sync::mpsc::channel::<crate::sessions::Event>();
    let mut h = app();
    h.state_mut().runs.insert("t1".into(), crate::desktop::Run { events: rx, session: None, started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    h.run_steps(2);
    h.get_all_by_label("Editar").next().unwrap().click();
    h.run_steps(3);
    alt_cima(&mut h);
    assert_eq!(h.state().threads[0].queue.len(), 2, "nada sai da fila");
    assert!(h.state().composer.is_empty(), "nada vai para o compositor");
    // O balão em edição segue sendo o primeiro.
    h.get_by(|n| n.role() == egui::accesskit::Role::MultilineTextInput && n.value().as_deref() == Some("primeira"));
    drop(tx);
}
