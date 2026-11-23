// Setas e PageUp/PageDown rolam o painel (o do PR) depois de um clique nele ou quando ele abre (T3 #39319).
use crate::desktop::{delta_de_rolagem, rolar_por_teclado};
use eframe::egui::{self, vec2, Key};
use egui_kittest::Harness;

#[test]
fn quanto_cada_tecla_rola() {
    assert_eq!(delta_de_rolagem(true, false, false, false, false, false, 500.0), -40.0);
    assert_eq!(delta_de_rolagem(false, true, false, false, false, false, 500.0), 40.0);
    assert_eq!(delta_de_rolagem(false, false, true, false, false, false, 500.0), -460.0);
    assert_eq!(delta_de_rolagem(false, false, false, true, false, false, 500.0), 460.0);
    assert!(delta_de_rolagem(false, false, false, false, false, true, 500.0) < -1.0e6);
    assert_eq!(delta_de_rolagem(false, false, false, false, false, false, 500.0), 0.0);
}

fn deslocamento(h: &Harness<'_, (bool, f32)>) -> f32 {
    h.state().1
}

#[test]
fn page_down_rola_quando_o_painel_abre_e_para_depois_de_clicar_fora() {
    let mut h = Harness::builder().with_size(vec2(600.0, 400.0)).build_ui_state(
        |ui, estado: &mut (bool, f32)| {
            let saida = egui::ScrollArea::vertical().id_salt("painel-teste").max_height(380.0).max_width(300.0).show(ui, |ui| {
                rolar_por_teclado(ui, egui::Id::new("painel-teste"), ui.clip_rect(), estado.0);
                for i in 0..200 {
                    ui.label(format!("linha {i}"));
                }
            });
            estado.0 = false;
            estado.1 = saida.state.offset.y;
        },
        (true, 0.0),
    );
    h.run_steps(2);
    assert_eq!(deslocamento(&h), 0.0);
    h.key_press(Key::PageDown);
    h.run_steps(40);
    let depois = deslocamento(&h);
    assert!(depois > 100.0, "PageDown rolou ao abrir: {depois}");
    // Clicar fora do painel tira o foco de rolagem: a seta não rola mais.
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(300.0, 397.0)));
    h.input_mut().events.push(egui::Event::PointerButton { pos: egui::pos2(300.0, 397.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.input_mut().events.push(egui::Event::PointerButton { pos: egui::pos2(300.0, 397.0), button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(2);
    h.key_press(Key::ArrowDown);
    h.run_steps(40);
    assert_eq!(deslocamento(&h), depois);
}
