// Bug: `finished` achava o fim do turno por substring ("Done" em qualquer valor das 3 últimas linhas).
use super::*;
use crate::sessions::Event;

#[test]
fn evento_com_o_texto_done_nao_encerra_o_turno() {
    let dir = std::env::temp_dir().join(format!("rizoma-done-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    let linhas = [
        Event::Started { session_id: "s".into() },
        Event::Text("Done".into()),
        Event::Tool { name: "Done".into(), detail: "Done".into(), output: String::new(), truncated: false },
    ];
    let log: String = linhas.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
    fs::write(dir.join("eventos.jsonl"), &log).unwrap();
    assert!(!finished(&dir), "o turno ainda roda: um valor \"Done\" não é o evento Done");
    let fim = serde_json::to_string(&Event::Done { ok: true, summary: "Done".into() }).unwrap();
    fs::write(dir.join("eventos.jsonl"), format!("{log}{fim}\n")).unwrap();
    assert!(finished(&dir));
    let _ = fs::remove_dir_all(&dir);
}
