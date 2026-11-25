// Bug: `finish` esperava a thread do stderr sem prazo; um neto segurando o pipe deixava o turno "em andamento" para sempre.
use super::*;

#[test]
fn join_com_prazo_desiste_de_thread_presa() {
    let presa = thread::spawn(|| thread::sleep(Duration::from_secs(6)));
    let inicio = Clock::now();
    assert!(!join_com_prazo(presa, Duration::from_millis(300)));
    assert!(inicio.elapsed() < Duration::from_secs(2), "esperou {:?}", inicio.elapsed());
}

#[test]
fn join_com_prazo_junta_thread_que_termina() {
    let rapida = thread::spawn(|| thread::sleep(Duration::from_millis(30)));
    assert!(join_com_prazo(rapida, Duration::from_secs(2)));
}
