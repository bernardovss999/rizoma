// Bug: com o agente trabalhando, a mensagem enviada com Enter ia para a fila em vez de direcionar o turno.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::Harness;

/// Um turno que aceita orientação (ou não), como o app o vê pela pasta do executor.
fn app(nome: &str, aceita: bool) -> (Harness<'static, Desktop>, std::path::PathBuf, std::sync::mpsc::Sender<crate::sessions::Event>) {
    let pasta = std::env::temp_dir().join(format!("rizoma-enter-orienta-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("estado.json"), format!(r#"{{"approval":null,"can_steer":{aceita},"done":false}}"#)).unwrap();
    let session = crate::runner::attach(&pasta, || {});
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while session.can_steer() != aceita && std::time::Instant::now() < limite {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t1", "title": "Turno", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": [{"role": "user", "text": "oi", "ok": true}, {"role": "agent", "text": "trabalhando"}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t1");
        app
    });
    h.run_steps(4);
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().runs.insert("t1".into(), crate::desktop::Run { events: rx, session: Some(session), started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    h.state_mut().t3.focus_composer = true;
    h.run_steps(4);
    h.state_mut().composer = "mude o rumo".into();
    h.run_steps(3);
    (h, pasta, tx)
}

fn enter(h: &mut Harness<'static, Desktop>, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers });
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn resultado(h: Harness<'static, Desktop>, pasta: std::path::PathBuf) -> (Vec<String>, Option<String>, String) {
    let fila = h.state().threads[0].queue.iter().map(|q| q.text.clone()).collect();
    let pendente = h.state().threads[0].messages.last().unwrap().pending_orientation.clone();
    let enviado = std::fs::read_to_string(pasta.join("controle.jsonl")).unwrap_or_default();
    drop(h);
    let _ = std::fs::remove_dir_all(&pasta);
    (fila, pendente, enviado)
}

#[test]
fn enter_direciona_o_turno_em_andamento() {
    let (mut h, pasta, _tx) = app("enter", true);
    enter(&mut h, Modifiers::NONE);
    let composer = h.state().composer.clone();
    let (fila, pendente, enviado) = resultado(h, pasta);
    assert_eq!(pendente.as_deref(), Some("mude o rumo"), "fila: {fila:?}");
    assert!(enviado.contains("mude o rumo"), "chegou ao executor: {enviado}");
    assert!(fila.is_empty() && composer.is_empty(), "fila {fila:?}, campo {composer:?}");
}

#[test]
fn ctrl_enter_continua_pondo_na_fila() {
    let (mut h, pasta, _tx) = app("ctrl", true);
    enter(&mut h, Modifiers::COMMAND);
    let (fila, pendente, _) = resultado(h, pasta);
    assert_eq!(fila, ["mude o rumo"]);
    assert_eq!(pendente, None);
}

#[test]
fn sem_canal_de_orientacao_enter_poe_na_fila() {
    let (mut h, pasta, _tx) = app("sem-canal", false);
    enter(&mut h, Modifiers::NONE);
    let (fila, pendente, _) = resultado(h, pasta);
    assert_eq!(fila, ["mude o rumo"]);
    assert_eq!(pendente, None);
}

#[test]
fn mensagem_com_imagem_vai_inteira_para_a_fila() {
    let (mut h, pasta, _tx) = app("imagem", true);
    h.state_mut().ag.images.push("C:/tmp/print.png".into());
    h.run_steps(2);
    enter(&mut h, Modifiers::NONE);
    let imagens = h.state().threads[0].queue.first().map(|q| q.images.clone());
    let (fila, pendente, _) = resultado(h, pasta);
    assert_eq!(fila, ["mude o rumo"]);
    assert_eq!(imagens, Some(vec!["C:/tmp/print.png".to_owned()]));
    assert_eq!(pendente, None);
}
