// Bug: o aviso do CLI virava um passo sem tipo ("O pedido de Bash exige outro modo" aparecia como comando) e desalinhava a atividade.
use super::*;
use std::sync::mpsc;

#[test]
fn aviso_do_cli_aparece_com_o_proprio_texto() {
    let (tx, rx) = mpsc::channel();
    let mut h = app(|app| {
        let mut t = thread_in("", "Aviso");
        t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, ok: None, ..Default::default() });
        app.threads.push(t);
        app.runs.insert("t-ui".into(), Run { events: rx, session: None, started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    });
    tx.send(crate::sessions::Event::Notice("O pedido de Bash exige outro modo.".into())).unwrap();
    tx.send(crate::sessions::Event::Tool { name: "Read".into(), detail: "a.txt".into(), output: String::new(), truncated: false }).unwrap();
    h.run_steps(3);
    let message = h.state().threads[0].messages.last().unwrap();
    assert_eq!(message.tools.len(), 2, "{:?}", message.tools);
    assert_eq!(message.atividade.len(), message.tools.len(), "cada passo tem a sua atividade");
    let (nome, detalhe) = message.tools[0].split_once(" · ").unwrap_or((message.tools[0].as_str(), ""));
    let titulo = crate::t3::timeline::step_title(nome, detalhe, false).1;
    assert!(titulo.contains("exige outro modo"), "o aviso virou outro passo: {titulo}");
}
