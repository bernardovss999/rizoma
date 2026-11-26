// Bug: "Continuar com esta" arquivava as outras respostas sem parar os agentes delas, que seguiam rodando escondidos.
use super::*;

#[test]
fn continuar_com_esta_para_os_agentes_arquivados() {
    let mut h = app(|app| {
        for id in ["t-fica", "t-sai"] {
            let mut t = thread_in("", id);
            t.id = id.into();
            t.group = "g1".into();
            t.messages.push(crate::threads::Message { role: crate::threads::Role::Agent, ok: None, ..Default::default() });
            app.threads.push(t);
        }
        app.open_thread("t-fica");
    });
    h.get_by_label("Continuar com esta").click();
    h.run_steps(4);
    let threads = &h.state().threads;
    assert!(threads[1].archived);
    assert_eq!(threads[1].messages.last().unwrap().ok, Some(false), "o agente arquivado continua rodando");
    assert!(threads[0].running(), "a conversa escolhida segue");
}
