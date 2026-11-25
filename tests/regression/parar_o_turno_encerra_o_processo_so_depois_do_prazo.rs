// Bug: Session::cancel matava a árvore na hora (e dentro do lock do pid); agora interrompe e só mata se o turno não fechar no prazo.
use super::*;
use std::{path::PathBuf, sync::{mpsc, Arc}};

fn dorminhoco() -> std::process::Child {
    let mut c = std::process::Command::new(if cfg!(windows) { "ping" } else { "sleep" });
    if cfg!(windows) { c.args(["-n", "60", "127.0.0.1"]); } else { c.arg("60"); }
    c.stdout(Stdio::null()).spawn().unwrap()
}

fn sessao(filho: &Child) -> (Session, mpsc::Receiver<Value>) {
    let req = Request::new(Provider::ClaudeCode, PathBuf::new(), "tarefa", PathBuf::new());
    let (tx, rx) = mpsc::channel();
    let live = Arc::new(live::Live::new(Provider::ClaudeCode, tx));
    let control = Arc::new(Control::default());
    *control.pid.lock().unwrap() = Some(filho.id());
    let (_etx, erx) = mpsc::channel();
    let _ = req;
    (Session { events: erx, control, live: Some(live), remote: None }, rx)
}

#[test]
fn parar_manda_interrupt_e_deixa_o_processo_vivo_durante_o_prazo() {
    let mut filho = dorminhoco();
    let (sessao, rx) = sessao(&filho);
    sessao.cancel_com_prazo(Duration::from_millis(1500));
    let frame = rx.recv_timeout(Duration::from_secs(1)).expect("o interrupt não foi enviado");
    assert_eq!(frame["request"]["subtype"], "interrupt");
    thread::sleep(Duration::from_millis(300));
    assert!(filho.try_wait().unwrap().is_none(), "o processo foi morto antes do prazo");
    let limite = Clock::now() + Duration::from_secs(10);
    while Clock::now() < limite && filho.try_wait().unwrap().is_none() {
        thread::sleep(Duration::from_millis(50));
    }
    let saiu = filho.try_wait().unwrap().is_some();
    if !saiu { let _ = filho.kill(); }
    assert!(saiu, "passado o prazo sem Done o processo devia ser encerrado");
}

#[test]
fn turno_que_fecha_no_prazo_nao_e_morto() {
    let mut filho = dorminhoco();
    let (sessao, _rx) = sessao(&filho);
    sessao.cancel_com_prazo(Duration::from_millis(600));
    // O turno terminou sozinho (o `Done` limpa o pid): nada de matar.
    *sessao.control.pid.lock().unwrap() = None;
    thread::sleep(Duration::from_millis(1500));
    assert!(filho.try_wait().unwrap().is_none());
    let _ = filho.kill();
    let _ = filho.wait();
}
