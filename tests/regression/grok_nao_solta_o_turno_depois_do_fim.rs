//! O `grok -p` escreve `end` e continua vivo. A leitura esperava o processo sair e o turno não fechava.
use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use crate::sessions::{self, Access, Event, Provider, Request};

#[test]
fn processo_que_fica_vivo_depois_do_end_nao_segura_o_turno() {
    let dir = std::env::temp_dir().join(format!("rizoma-grok-fim-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let bat = dir.join("grok.cmd");
    let beat = dir.join("beat.txt");
    fs::write(
        &bat,
        "@echo off\r\necho {\"type\":\"text\",\"data\":\"ok\"}\r\necho {\"type\":\"end\",\"stopReason\":\"end_turn\",\"sessionId\":\"s\",\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}\r\n:loop\r\necho .>> \"%~dp0beat.txt\"\r\nping -n 2 127.0.0.1 >nul\r\ngoto loop\r\n",
    )
    .unwrap();
    let mut req = Request::new(Provider::Grok, bat, "oi", dir.clone());
    req.access = Access::EditFiles;
    req.effort = Some("low".into());
    let session = sessions::spawn(req, || {}).expect("abre o falso grok");
    let inicio = Instant::now();
    let mut viu_fim = false;
    // Teto de 30 s: com a suíte inteira abrindo processos em paralelo, o Windows demora a subir o falso grok.
    while inicio.elapsed() < Duration::from_secs(30) {
        match session.events.recv_timeout(Duration::from_millis(200)) {
            Ok(Event::Done { ok: true, .. }) => {
                viu_fim = true;
                break;
            }
            Ok(Event::Done { ok: false, summary }) => panic!("turno falhou: {summary}"),
            Ok(_) => {}
            Err(_) => {}
        }
    }
    assert!(viu_fim, "o end não fechou o turno em 30 s");
    thread::sleep(Duration::from_secs(3));
    let antes = fs::metadata(&beat).map(|m| m.len()).unwrap_or(0);
    thread::sleep(Duration::from_secs(3));
    let depois = fs::metadata(&beat).map(|m| m.len()).unwrap_or(0);
    assert_eq!(antes, depois, "o processo seguiu gravando depois do end ({antes} -> {depois})");
    let _ = fs::remove_dir_all(&dir);
}
