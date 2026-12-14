use crate::threads::{self, Thread};

// Um título manual precisa sobreviver à reabertura e ficar protegido da geração automática.
#[test]
fn titulo_manual_da_thread_sobrevive_ao_reabrir() {
    let mut thread: Thread = serde_json::from_value(serde_json::json!({
        "id": "t-1",
        "title": "Título original",
        "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}
    })).unwrap();

    assert!(!thread.rename("   "));
    assert!(!thread.titled);
    assert!(thread.rename("  Título escolhido  "));
    assert!(!thread.rename("Título escolhido"));
    let dir = std::env::temp_dir().join(format!(
        "rizoma-titulo-manual-{}-{}", std::process::id(), threads::now_ms(),
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("threads.json");
    threads::queue_save(&path, &[thread]).unwrap();
    threads::flush_saves();
    let reloaded = threads::load(&path);
    std::fs::remove_dir_all(dir).unwrap();

    assert_eq!(reloaded[0].id, "t-1");
    assert_eq!(reloaded[0].project, "rizoma");
    assert_eq!(reloaded[0].title, "Título escolhido");
    assert!(reloaded[0].titled);
}
