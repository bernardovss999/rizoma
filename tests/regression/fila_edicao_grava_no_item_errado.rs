// Bug: a edição da fila guardava a POSIÇÃO do item; se a fila andava, salvava na mensagem errada (ou travava a fila).
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};

fn app(fila: &[&str]) -> Harness<'static, Desktop> {
    let fila: Vec<String> = fila.iter().map(|t| (*t).to_owned()).collect();
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t1", "title": "Fila", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": [{"role": "user", "text": "oi", "ok": true}, {"role": "agent", "text": "trabalhando"}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.threads[0].queue = fila.iter().map(|t| crate::threads::Queued { text: t.clone(), ..Default::default() }).collect();
        app.open_thread("t1");
        app
    });
    h.run_steps(6);
    h
}

fn turno(h: &mut Harness<'static, Desktop>, session: Option<crate::sessions::Session>) -> std::sync::mpsc::Sender<crate::sessions::Event> {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().runs.insert("t1".into(), crate::desktop::Run { events: rx, session, started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    h.run_steps(3);
    tx
}

/// Abre a edição da mensagem `linha` pelo botão e acrescenta `acrescimo` ao texto.
fn editar(h: &mut Harness<'static, Desktop>, linha: usize, acrescimo: &str) {
    let texto = h.state().threads[0].queue[linha].text.clone();
    h.get_all_by_label("Editar").nth(linha).expect("botão Editar da linha").click();
    h.run_steps(3);
    h.get_by(move |n| n.role() == egui::accesskit::Role::MultilineTextInput && n.value().as_deref() == Some(texto.as_str())).focus();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text(acrescimo.into()));
    h.run_steps(2);
}

fn salvar(h: &mut Harness<'static, Desktop>) {
    h.get_by_label("Salvar edição").click();
    h.run_steps(3);
}

fn textos(h: &Harness<'static, Desktop>) -> Vec<String> {
    h.state().threads[0].queue.iter().map(|q| q.text.clone()).collect()
}

#[test]
fn salvar_grava_na_mensagem_editada_quando_a_fila_anda() {
    let mut h = app(&["A", "B", "C"]);
    let _tx = turno(&mut h, None);
    editar(&mut h, 1, " editada");
    // Uma orientação devolvida entra na frente da fila (o mesmo vale quando sai uma mensagem da frente).
    h.state_mut().threads[0].queue.insert(0, crate::threads::Queued { text: "voltou".into(), ..Default::default() });
    h.run_steps(3);
    salvar(&mut h);
    assert_eq!(textos(&h), ["voltou", "A", "B editada", "C"]);
}

#[test]
fn mensagem_editada_que_sai_da_fila_nao_deixa_a_fila_travada() {
    let mut h = app(&["A", "B"]);
    let _tx = turno(&mut h, None);
    editar(&mut h, 1, "");
    h.state_mut().threads[0].queue.pop(); // automação cancelada, conversa rebobinada…
    h.run_steps(3);
    assert!(!h.state().ag.queue_edits.contains_key("t1"), "a edição de uma mensagem que saiu é encerrada");
    assert_eq!(textos(&h), ["A"]);

    editar(&mut h, 0, "");
    h.state_mut().threads[0].queue.clear();
    h.run_steps(3);
    assert!(!h.state().ag.queue_edits.contains_key("t1"), "com a fila vazia também");
}

#[test]
fn edicao_nao_salva_vai_para_o_compositor_vazio_quando_a_mensagem_sai() {
    let mut h = app(&["A", "B"]);
    let _tx = turno(&mut h, None);
    h.state_mut().composer.clear();
    editar(&mut h, 1, " com mais detalhes");
    h.state_mut().threads[0].queue.pop();
    h.run_steps(3);
    assert_eq!(h.state().composer, "B com mais detalhes", "o texto digitado não se perde");
    assert_eq!(textos(&h), ["A"], "nada é gravado em outra mensagem");
}

#[test]
fn orientacao_recusada_nao_descarta_a_edicao_em_andamento() {
    let mut h = app(&["A", "B"]);
    let tx = turno(&mut h, None);
    h.state_mut().threads[0].messages.last_mut().unwrap().pending_orientation = Some("voltou".into());
    editar(&mut h, 1, " editada");
    tx.send(crate::sessions::Event::SteerRejected("agora não".into())).unwrap();
    h.run_steps(3);
    salvar(&mut h);
    assert_eq!(textos(&h), ["voltou", "A", "B editada"]);
}

#[test]
fn orientar_pelo_atalho_nao_mexe_na_fila_durante_a_edicao() {
    let pasta = std::env::temp_dir().join(format!("rizoma-fila-edicao-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("estado.json"), r#"{"approval":null,"can_steer":true,"done":false}"#).unwrap();
    let session = crate::runner::attach(&pasta, || {});
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !session.can_steer() && std::time::Instant::now() < limite {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(session.can_steer());
    let mut h = app(&["A", "B", "C"]);
    let _tx = turno(&mut h, Some(session));
    editar(&mut h, 1, " editada");
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND | Modifiers::SHIFT });
        h.run_steps(1);
    }
    h.run_steps(2);
    let depois = textos(&h);
    salvar(&mut h);
    let salvo = textos(&h);
    drop(h);
    let _ = std::fs::remove_dir_all(&pasta);
    assert_eq!(depois, ["A", "B", "C"], "o atalho não tira mensagem da fila com a edição aberta");
    assert_eq!(salvo, ["A", "B editada", "C"]);
}
