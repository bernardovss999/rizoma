// Conversa nova "Sem projeto" (ou sem pasta de git) não oferece nem cria worktree (T3 #41269, offersWorkspaceModes).
use super::super::Desktop;
use crate::contratos::nova_conversa::offers_workspace_modes;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn regra_do_t3() {
    assert!(offers_workspace_modes(false, true, false));
    assert!(offers_workspace_modes(false, false, true));
    assert!(!offers_workspace_modes(true, true, true), "sem projeto nunca tem git");
    assert!(!offers_workspace_modes(false, false, false));
}

#[test]
fn so_projeto_com_git_oferece_e_o_atalho_respeita() {
    let dir = std::env::temp_dir().join(format!("rz-sem-projeto-wt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(2);
    h.state_mut().cwd = dir.to_string_lossy().into_owned();
    assert!(h.state().oferece_worktree(), "projeto com git oferece");
    h.state_mut().escolher_sem_projeto();
    assert!(!h.state().oferece_worktree(), "sem projeto não oferece");
    h.state_mut().cwd = String::new();
    assert!(!h.state().oferece_worktree(), "sem pasta não oferece");
    // O atalho pode marcar, mas o envio sem projeto não cria worktree (`enviar_turno` também pergunta `oferece_worktree`).
    let _ = std::fs::remove_dir_all(&dir);
}
