// T3 #41070: "Nova conversa" numa pasta com t3.json pedindo worktree abre o rascunho na hora (sem worktree) e, quando
// a leitura termina em segundo plano, "Usar worktree para esta conversa" liga sozinho.
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn rascunho_abre_ja_e_o_modo_do_t3_json_chega_depois() {
    let raiz = std::env::temp_dir().join(format!("rizoma-t3json-ui-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&raiz).unwrap();
    std::fs::write(raiz.join("t3.json"), r#"{"defaultThreadEnvMode":"worktree"}"#).unwrap();
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(2);
    h.state_mut().cwd = raiz.to_string_lossy().into_owned();
    h.state_mut().new_thread();
    assert!(h.state().current.is_none(), "o rascunho já está aberto");
    assert!(!h.state().t3.new_worktree, "abre no modo provisório, sem esperar o arquivo");
    for _ in 0..300 {
        h.run_steps(1);
        if h.state().t3.new_worktree {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(h.state().t3.new_worktree, "o defaultThreadEnvMode do t3.json chegou");
    // Uma conversa nova numa pasta sem t3.json volta ao local.
    std::fs::remove_file(raiz.join("t3.json")).unwrap();
    h.state_mut().new_thread();
    h.run_steps(20);
    assert!(!h.state().t3.new_worktree);
    let _ = std::fs::remove_dir_all(&raiz);
}
