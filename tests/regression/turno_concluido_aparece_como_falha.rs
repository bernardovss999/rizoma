use crate::sessions::{Event, drain_events};
use std::sync::mpsc;

// Um canal já fechado ap?s o evento terminal produzia uma falha extra e avançava a fila duas vezes.
#[test]
fn turno_concluido_antes_do_fechamento_termina_uma_vez() {
    let (tx, rx) = mpsc::channel();
    let done = Event::Done { ok: true, summary: "Concluído".into() };
    tx.send(Event::Text("Resposta".into())).unwrap();
    tx.send(done.clone()).unwrap();
    drop(tx);
    assert_eq!(drain_events(&rx), vec![Event::Text("Resposta".into()), done]);
}
