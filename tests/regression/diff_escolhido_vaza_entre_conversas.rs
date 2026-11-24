// O arquivo escolhido e as pastas dobradas do diff eram globais: trocar de conversa levava a escolha junto.
use crate::desktop::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn cada_conversa_guarda_o_arquivo_escolhido_e_as_pastas_dobradas() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(1);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.diff_por_conversa(&ctx, "a");
    app.t3.diff.picked = Some("src/a.rs".into());
    app.t3.diff.collapsed.insert("src".into());
    app.diff_por_conversa(&ctx, "b");
    assert_eq!(app.t3.diff.picked, None, "a conversa b começa sem arquivo escolhido");
    assert!(app.t3.diff.collapsed.is_empty());
    app.t3.diff.picked = Some("lib/b.rs".into());
    app.diff_por_conversa(&ctx, "a");
    assert_eq!(app.t3.diff.picked.as_deref(), Some("src/a.rs"), "a volta para a conversa a restaura a escolha dela");
    assert!(app.t3.diff.collapsed.contains("src"));
    app.diff_por_conversa(&ctx, "b");
    assert_eq!(app.t3.diff.picked.as_deref(), Some("lib/b.rs"));
}
