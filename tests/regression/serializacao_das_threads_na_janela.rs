// `queue_save` serializava (JSON bonito) todas as threads na thread da janela a cada segundo do streaming; agora só copia.
#[test]
fn enfileirar_gravacao_custa_menos_que_serializar() {
    let msgs: Vec<serde_json::Value> = (0..30).map(|i| serde_json::json!({"role": "agent", "text": "x".repeat(3000) + &i.to_string(), "ok": true})).collect();
    let list: Vec<crate::threads::Thread> = (0..300)
        .map(|i| serde_json::from_value(serde_json::json!({"id": format!("t{i}"), "title": "t", "target": {"kind": "cli", "label": "Claude Code"}, "messages": msgs})).unwrap())
        .collect();
    let dir = std::env::temp_dir().join(format!("rizoma-ser-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    // Sob carga (outros testes e compilações ao mesmo tempo) uma única medida oscila; vale o menor de cada custo em
    // várias repetições, que é o custo real sem a interferência. A comparação em si não mudou.
    let (mut serialize, mut queue) = (std::time::Duration::MAX, std::time::Duration::MAX);
    for _ in 0..5 {
        let started = std::time::Instant::now();
        let _ = serde_json::to_string_pretty(&list).unwrap();
        serialize = serialize.min(started.elapsed());
        let started = std::time::Instant::now();
        crate::threads::queue_save(&dir.join("harness-threads.json"), &list).unwrap();
        queue = queue.min(started.elapsed());
        crate::threads::flush_saves();
    }
    assert!(queue * 2 < serialize, "enfileirar levou {queue:?}, serializar levaria {serialize:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
