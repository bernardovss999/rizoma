// Seletor de esforço: letra digitada pula para o nível que começa com ela e as setas andam um nível (T3 #40798).
use crate::t3::paridade_b::esforco_tecla::{nivel_pela_tecla, TeclaEsforco};
use eframe::egui;
use egui_kittest::kittest::Queryable;

fn rotulos() -> Vec<String> {
    ["Padrão", "Baixo", "Médio", "Alto", "Muito alto", "Máximo"].iter().map(|s| s.to_string()).collect()
}

#[test]
fn letra_procura_a_partir_do_atual_e_da_a_volta() {
    let r = rotulos();
    assert_eq!(nivel_pela_tecla(&r, 0, TeclaEsforco::Letra('m')), Some(2));
    assert_eq!(nivel_pela_tecla(&r, 2, TeclaEsforco::Letra('m')), Some(4));
    assert_eq!(nivel_pela_tecla(&r, 4, TeclaEsforco::Letra('M')), Some(5));
    assert_eq!(nivel_pela_tecla(&r, 5, TeclaEsforco::Letra('m')), Some(2), "dá a volta");
    assert_eq!(nivel_pela_tecla(&r, 3, TeclaEsforco::Letra('a')), Some(3), "o próprio nível é o último a conferir");
    assert_eq!(nivel_pela_tecla(&r, 0, TeclaEsforco::Letra('z')), None);
    assert_eq!(nivel_pela_tecla(&r, 0, TeclaEsforco::Letra(' ')), None);
}

#[test]
fn setas_andam_um_nivel_sem_passar_das_pontas() {
    let r = rotulos();
    assert_eq!(nivel_pela_tecla(&r, 0, TeclaEsforco::Anterior), Some(0));
    assert_eq!(nivel_pela_tecla(&r, 0, TeclaEsforco::Proximo), Some(1));
    assert_eq!(nivel_pela_tecla(&r, 5, TeclaEsforco::Proximo), Some(5));
}

#[test]
fn trilho_focado_troca_o_esforco_pela_letra() {
    use std::sync::{Arc, Mutex};
    let atual = Arc::new(Mutex::new(String::from("low")));
    let a2 = atual.clone();
    let mut h = egui_kittest::Harness::new_ui(move |ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            return;
        }
        let efforts: Vec<String> = ["low", "medium", "high", "xhigh", "max"].iter().map(|s| s.to_string()).collect();
        let cur = a2.lock().unwrap().clone();
        if let Some(novo) = crate::desktop::effort_track(ui, &cur, &efforts) {
            *a2.lock().unwrap() = novo;
        }
    });
    h.run();
    h.run();
    h.get_by_label("Esforço").focus();
    h.run();
    h.get_by_label("Esforço").type_text("m");
    h.run();
    assert_eq!(*atual.lock().unwrap(), "medium");
    h.get_by_label("Esforço").type_text("m");
    h.run();
    assert_eq!(*atual.lock().unwrap(), "xhigh");
    h.get_by_label("Esforço").key_down(egui::Key::ArrowRight);
    h.run();
    assert_eq!(*atual.lock().unwrap(), "max");
}
