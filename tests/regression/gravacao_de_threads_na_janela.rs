// `save_threads` gravava harness-threads.json na thread da janela. A troca do arquivo sai numa thread própria;
// duas gravações seguidas deixam a última no disco, e flush (o on_exit) espera essa gravação.
#[test]
fn gravacao_das_threads_sai_da_janela_e_a_ultima_versao_vence() {
    let dir = std::env::temp_dir().join(format!("rizoma-threads-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("harness-threads.json");
    let older: Vec<crate::threads::Thread> = serde_json::from_str(r#"[{"id":"alfa-antiga","title":"alfa-antiga","target":{"kind":"cli","label":"Claude Code"}}]"#).unwrap();
    let newer: Vec<crate::threads::Thread> = serde_json::from_str(r#"[{"id":"beta-nova","title":"beta-nova","target":{"kind":"cli","label":"Claude Code"}}]"#).unwrap();
    crate::threads::queue_save(&path, &older).unwrap();
    crate::threads::queue_save(&path, &newer).unwrap();
    crate::threads::flush_saves();
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(raw.contains("beta-nova"), "a última versão tem de ser a que fica no disco");
    assert!(!raw.contains("alfa-antiga"), "a versão anterior não pode sobrescrever a última");
    let writer = crate::threads::save_writer_id();
    assert!(writer.is_some());
    assert_ne!(writer, Some(std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
}
