// Uma composição de IME (japonês) sobre um trecho selecionado que tem menção substitui o trecho (T3 #37274).
use crate::desktop::Desktop;
use eframe::egui::{self, vec2, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn composicao_troca_o_trecho_selecionado() {
    let mut h = Harness::builder().with_size(vec2(1200.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(3);
    h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).next().expect("o compositor").click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("LEFT @src/a.rs RIGHT".into()));
    h.run_steps(2);
    // Seleciona " RIGHT" e a menção antes dele: Shift+← até o começo da menção.
    for _ in 0.." @src/a.rs RIGHT".chars().count() {
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    }
    h.run_steps(2);
    for parcial in ["u", "う", "あ"] {
        h.input_mut().events.push(egui::Event::Ime(egui::ImeEvent::Preedit(parcial.into())));
        h.run_steps(1);
    }
    h.input_mut().events.push(egui::Event::Ime(egui::ImeEvent::Commit("あ".into())));
    h.run_steps(3);
    assert_eq!(h.state().composer, "LEFTあ");
}
