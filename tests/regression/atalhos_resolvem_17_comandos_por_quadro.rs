// Atalhos de navegação: 17 comandos eram resolvidos (clone da config e tokenização do `when`) a cada quadro, sem tecla nenhuma.
use super::super::Desktop;
use crate::desktop::atalhos::NAV_KEYS_RESOLVIDOS;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use std::sync::atomic::Ordering;

#[test]
fn sem_tecla_apertada_nenhum_atalho_e_resolvido() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(6);
    let antes = NAV_KEYS_RESOLVIDOS.load(Ordering::Relaxed);
    for _ in 0..30 {
        h.run_steps(1);
    }
    assert_eq!(NAV_KEYS_RESOLVIDOS.load(Ordering::Relaxed), antes, "30 quadros sem tecla: zero resoluções");
    h.input_mut().events.push(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    assert!(NAV_KEYS_RESOLVIDOS.load(Ordering::Relaxed) > antes, "com tecla, resolve");
}
