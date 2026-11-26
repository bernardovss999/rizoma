// Bug: um `Done` maior que 64 KB não era reconhecido; ao reabrir, o turno terminado virava "interrompido" e entrava de novo na fila.
use super::*;

fn gravar(tag: &str, linhas: &[Event]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-fim-grande-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    for evento in linhas {
        append(&dir.join("eventos.jsonl"), &serde_json::to_string(evento).unwrap()).unwrap();
    }
    dir
}

#[test]
fn fim_de_turno_grande_e_reconhecido() {
    let grande = "x".repeat(300 * 1024);
    let terminado = gravar("done", &[Event::Text("a".into()), Event::Done { ok: true, summary: grande.clone() }]);
    let aberto = gravar("texto", &[Event::Done { ok: true, summary: "turno anterior".into() }, Event::Text(grande)]);
    let (sim, nao) = (finished(&terminado), finished(&aberto));
    let _ = fs::remove_dir_all(terminado);
    let _ = fs::remove_dir_all(aberto);
    assert!(sim, "o turno terminado com resumo grande não foi reconhecido");
    assert!(!nao, "um texto grande depois não é o fim do turno");
}
