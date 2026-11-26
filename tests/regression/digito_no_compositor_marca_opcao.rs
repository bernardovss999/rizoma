// Bug: um número digitado no compositor marcava, sem aviso, uma opção da pergunta do agente.
use super::*;

#[test]
fn numero_digitado_no_compositor_nao_responde_a_pergunta() {
    let mut h = app(|app| {
        let mut t = thread_in("", "Conversa com pergunta");
        let perguntas = serde_json::json!([
            {"id": "q1", "header": "Banco", "question": "Qual banco usar?", "options": [{"label": "SQLite"}, {"label": "Postgres"}], "allow_custom_answer": false}
        ]);
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, text: "Preciso saber:".into(), ok: Some(true), questions: serde_json::from_value(perguntas).unwrap(), ..Default::default() });
        app.threads.push(t);
        app.open_thread("t-ui");
    });
    h.run_steps(4);
    let digitar = |h: &mut Harness<'static, Desktop>| {
        h.input_mut().events.push(egui::Event::Key { key: egui::Key::Num2, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        h.input_mut().events.push(egui::Event::Text("2".into()));
        h.run_steps(3);
    };
    // A conversa abre com o cursor no compositor.
    digitar(&mut h);
    assert!(h.state().composer.contains('2'), "o teste precisa digitar no compositor: {:?}", h.state().composer);
    assert!(h.query_by_label_contains("0 respondida").is_some(), "o número digitado no compositor marcou uma opção");
    // Sem campo de texto com o cursor, o atalho 1–9 continua valendo.
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    h.run_steps(2);
    digitar(&mut h);
    assert!(h.query_by_label_contains("1 respondida").is_some(), "o atalho 1–9 parou de funcionar");
}
