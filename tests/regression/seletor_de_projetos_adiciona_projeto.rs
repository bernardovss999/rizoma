// O seletor de projetos da barra lateral também adiciona um projeto: abre a paleta em "Adicionar projeto" (T3 #33057).
use crate::desktop::*;
use super::super::Desktop;
use eframe::egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn adicionar_projeto_abre_a_paleta_no_grupo_de_adicionar() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(6);
    h.get_by_label("Ordenar threads").click();
    h.run_steps(3);
    h.get_by_label("Adicionar projeto").click();
    h.run_steps(3);
    let paleta = h.state().t3.palette.as_ref().expect("a paleta abriu");
    let itens = h.state().palette_items("");
    assert_eq!(itens[paleta.index].0, "Adicionar projeto", "o destaque começa em Adicionar projeto");
    assert!(itens.iter().any(|i| i.1 == "Adicionar uma pasta como projeto"));
}
