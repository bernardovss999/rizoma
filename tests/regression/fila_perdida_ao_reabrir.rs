use crate::threads::Thread;

// O app perdia a fila ao fechar e deixava o último turno em andamento sem um processo para concluí-lo.
#[test]
fn fila_preserva_ordem_e_anexos_sem_reenviar_turno_interrompido() {
    let raw = r#"{
        "id":"t1",
        "title":"Sessão de trabalho",
        "target":{"kind":"cli","label":"Claude Code"},
        "messages":[{"role":"agent","text":"Resposta parcial"}],
        "queue":[
            {"text":"Primeiro","contexts":[{"title":"Nota","source":"notas/a.md","text":"Trecho"}],"images":[]},
            {"text":"Segundo","contexts":[],"images":["C:/projeto/a.png"]}
        ]
    }"#;
    let mut thread: Thread = serde_json::from_str(raw).unwrap();
    assert!(thread.running());
    thread.recover_interrupted();
    assert!(!thread.running());
    assert_eq!(thread.messages.len(), 1);
    assert_eq!(thread.messages[0].ok, Some(false));
    assert!(thread.messages[0].text.starts_with("Resposta parcial"));
    let roundtrip: Thread = serde_json::from_str(&serde_json::to_string(&thread).unwrap()).unwrap();
    assert_eq!(roundtrip.queue, thread.queue);
    assert_eq!(roundtrip.queue[0].text, "Primeiro");
    assert_eq!(roundtrip.queue[0].contexts[0].source, "notas/a.md");
    assert_eq!(roundtrip.queue[1].images, ["C:/projeto/a.png"]);
}
