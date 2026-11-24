// Andar com as setas até um "/comando" ou "@arquivo" já escrito não abre as sugestões; editar abre (T3 #37122).
use crate::desktop::Desktop;
use crate::t3::composer::{detect_trigger, mesmo_gatilho};
use eframe::egui::{self, vec2, Key};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn mesmo_gatilho_compara_tipo_e_inicio() {
    let a = detect_trigger("/mod ab", 4);
    let b = detect_trigger("/mod ab", 2);
    assert!(a.is_some());
    assert!(mesmo_gatilho(a.as_ref(), b.as_ref()), "{a:?} {b:?}");
    assert!(!mesmo_gatilho(a.as_ref(), None));
    assert!(!mesmo_gatilho(None, None));
}

#[test]
fn setas_voltando_ao_comando_nao_abrem_o_menu() {
    let mut h = Harness::builder().with_size(vec2(1200.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(3);
    h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).next().expect("o compositor").click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("/mod".into()));
    h.run_steps(3);
    assert!(!h.state().ag.menu.is_empty(), "digitar / abre as sugestões");
    h.input_mut().events.push(egui::Event::Text(" ab".into()));
    h.run_steps(3);
    assert!(h.state().ag.menu.is_empty(), "o espaço fecha");
    for _ in 0..3 {
        h.key_press(Key::ArrowLeft);
        h.run_steps(1);
    }
    h.run_steps(2);
    assert!(h.state().ag.menu.is_empty(), "voltar com as setas não reabre");
    h.input_mut().events.push(egui::Event::Text("e".into()));
    h.run_steps(3);
    assert!(!h.state().ag.menu.is_empty(), "editar de novo abre: {:?}", h.state().composer);
}
