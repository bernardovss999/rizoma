// Bug: Ctrl+Shift+Enter (orientar com a fila) apagava o rascunho, perdia os anexos e tirava a mensagem sem enviá-la.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::Harness;
use crate::threads::{Context, Queued};

fn app(fila: Vec<Queued>) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t1", "title": "Fila", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": [{"role": "user", "text": "oi", "ok": true}, {"role": "agent", "text": "trabalhando"}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.threads[0].queue = fila.clone();
        app.open_thread("t1");
        app
    });
    h.run_steps(6);
    h.state_mut().composer = "rascunho".into();
    h.state_mut().feedback.clear();
    h
}

fn item(texto: &str) -> Queued {
    Queued { text: texto.into(), ..Default::default() }
}

fn turno(h: &mut Harness<'static, Desktop>, session: Option<crate::sessions::Session>) -> std::sync::mpsc::Sender<crate::sessions::Event> {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().runs.insert("t1".into(), crate::desktop::Run { events: rx, session, started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    h.run_steps(3);
    tx
}

/// Um turno de verdade que aceita orientação: o app acompanha uma pasta de executor com `can_steer`.
fn sessao_que_aceita(nome: &str) -> (std::path::PathBuf, crate::sessions::Session) {
    let pasta = std::env::temp_dir().join(format!("rizoma-orientar-{nome}-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("estado.json"), r#"{"approval":null,"can_steer":true,"done":false}"#).unwrap();
    let session = crate::runner::attach(&pasta, || {});
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !session.can_steer() && std::time::Instant::now() < limite {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(session.can_steer());
    (pasta, session)
}

fn orientar(h: &mut Harness<'static, Desktop>) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND | Modifiers::SHIFT });
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn textos(h: &Harness<'static, Desktop>) -> Vec<String> {
    h.state().threads[0].queue.iter().map(|q| q.text.clone()).collect()
}

fn pendente(h: &Harness<'static, Desktop>) -> Option<String> {
    h.state().threads[0].messages.last().unwrap().pending_orientation.clone()
}

#[test]
fn sem_sessao_a_mensagem_fica_na_fila_com_aviso() {
    let mut h = app(vec![item("segunda")]);
    let _tx = turno(&mut h, None);
    orientar(&mut h);
    assert_eq!(h.state().composer, "rascunho", "o rascunho não é substituído");
    assert_eq!(textos(&h), ["segunda"], "a mensagem não some");
    assert!(h.state().failed && h.state().feedback.contains("fila"), "avisa: {:?}", h.state().feedback);
}

#[test]
fn com_sessao_a_primeira_da_fila_vira_orientacao_sem_tocar_no_rascunho() {
    let (pasta, session) = sessao_que_aceita("envia");
    let mut h = app(vec![item("primeira"), item("segunda")]);
    let _tx = turno(&mut h, Some(session));
    orientar(&mut h);
    let (composer, fila, orientacao) = (h.state().composer.clone(), textos(&h), pendente(&h));
    let enviado = std::fs::read_to_string(pasta.join("controle.jsonl")).unwrap_or_default();
    // Com a primeira ainda sem confirmação, a segunda espera na fila (senão a pendente seria sobrescrita).
    std::thread::sleep(std::time::Duration::from_millis(400));
    orientar(&mut h);
    let (fila_depois, orientacao_depois) = (textos(&h), pendente(&h));
    drop(h);
    let _ = std::fs::remove_dir_all(&pasta);
    assert_eq!(composer, "rascunho");
    assert_eq!(fila, ["segunda"]);
    assert_eq!(orientacao.as_deref(), Some("primeira"));
    assert!(enviado.contains("primeira"), "a orientação chegou ao executor: {enviado}");
    assert_eq!(fila_depois, ["segunda"]);
    assert_eq!(orientacao_depois.as_deref(), Some("primeira"));
}

#[test]
fn mensagem_com_anexos_nao_vai_so_com_o_texto() {
    let (pasta, session) = sessao_que_aceita("anexos");
    let com_anexos = Queued {
        text: "veja a tela".into(),
        contexts: vec![Context { title: "notas.md".into(), source: "nota".into(), text: "x".into() }],
        images: vec!["C:/tmp/print-tela.png".into()],
        ..Default::default()
    };
    let mut h = app(vec![com_anexos.clone()]);
    let _tx = turno(&mut h, Some(session));
    orientar(&mut h);
    let (composer, fila, falhou, aviso) = (h.state().composer.clone(), h.state().threads[0].queue.clone(), h.state().failed, h.state().feedback.clone());
    drop(h);
    let _ = std::fs::remove_dir_all(&pasta);
    assert_eq!(composer, "rascunho");
    assert_eq!(fila, vec![com_anexos], "texto e anexos continuam juntos na fila");
    assert!(falhou && aviso.contains("anexos"), "avisa: {aviso:?}");
}
