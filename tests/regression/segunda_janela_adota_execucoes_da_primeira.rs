// Bug: a segunda janela adotava as execuções da janela viva e dava como interrompida a que esperava na fila dela.
use super::*;
use crate::rotinas::Motor;
use egui_kittest::Harness;

#[test]
fn a_segunda_janela_nao_mexe_no_que_a_primeira_esta_rodando() {
    let dir = std::env::temp_dir().join(format!("rizoma-adota-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let arquivo = dir.join(agenda::FILE);
    let _primeira = Motor::abrir(&dir);
    let mut a = Agendado { id: "a1".into(), prompt: "p".into(), enabled: true, last_ms: now_ms(), ..Default::default() };
    // Na fila de uma conversa que a segunda janela ainda não conhece (a primeira acabou de criá-la).
    a.push_run(Execucao { at_ms: now_ms() - 5_000, status: Status::NaFila, thread: "so-na-primeira".into(), ..Default::default() });
    agenda::save(&arquivo, &[a]).unwrap();

    let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().agenda.dir_override = Some(dir.clone());
    h.run_steps(4);
    assert_eq!(agenda::load(&arquivo)[0].last_run().unwrap().status, Status::NaFila);
    assert!(h.state().agenda.active.is_empty(), "quem acompanha é a primeira janela");
    let _ = std::fs::remove_dir_all(&dir);
}
