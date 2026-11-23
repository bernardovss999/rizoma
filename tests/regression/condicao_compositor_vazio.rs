// Condição de atalho `composerEmpty`: liga sem texto nem anexo e desliga ao editar a fila (T3 #30644).
use crate::desktop::Desktop;
use crate::t3::keys::when_matches;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn compositor_vazio_entra_e_sai_do_contexto() {
    let mut h = Harness::builder().with_size(vec2(1000.0, 700.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(2);
    let ctx = h.ctx.clone();
    let c = h.state().contexto_de_atalhos(&ctx);
    assert!(c.contains("composerEmpty"));
    assert!(when_matches("composerFocus && turnRunning && composerEmpty", &[&"composerFocus", &"turnRunning", &"composerEmpty"].iter().map(|s| **s).collect()));
    h.state_mut().composer = "oi".into();
    assert!(!h.state().contexto_de_atalhos(&ctx).contains("composerEmpty"));
    h.state_mut().composer = "   ".into();
    h.state_mut().ag.images.push("print.png".into());
    assert!(!h.state().contexto_de_atalhos(&ctx).contains("composerEmpty"), "anexo conta como conteúdo");
}
