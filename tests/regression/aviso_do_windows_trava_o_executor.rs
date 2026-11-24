// Bug: o aviso do Windows (PowerShell, 1 a 5 s) rodava dentro do laço do executor e parava a leitura de eventos e pedidos.
use super::*;
use crate::sessions::Event;

#[test]
fn aviso_lento_nao_segura_o_executor() {
    let dir = std::env::temp_dir().join(format!("rizoma-aviso-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    let req = Request::new(sessions::Provider::ClaudeCode, "claude.exe".into(), "oi", std::env::temp_dir());
    fs::write(dir.join("pedido.json"), serde_json::to_vec(&Job { request: req, title: "T".into() }).unwrap()).unwrap();
    fs::write(dir.join("app"), "0").unwrap();
    fs::File::options().write(true).open(dir.join("app")).unwrap().set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
    let inicio = Instant::now();
    serve_with(&dir, |_| {
        let (tx, rx) = mpsc::channel();
        tx.send(Event::Done { ok: true, summary: "ok".into() }).unwrap();
        Ok(Session::remote(rx, Arc::new(Remote::for_test(std::env::temp_dir().join("sem-controle")))))
    }, |_| thread::sleep(Duration::from_secs(5))).unwrap();
    assert!(inicio.elapsed() < Duration::from_millis(3500), "o executor esperou o aviso: {:?}", inicio.elapsed());
    let _ = fs::remove_dir_all(&dir);
}
