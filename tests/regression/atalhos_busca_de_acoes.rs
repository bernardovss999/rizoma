// A janela de atalhos busca a ação pelo nome ou pelo id do comando e diz quando nada casa (T3 #28612).
use crate::desktop::Desktop;
use crate::t3::atalhos::buscar_acoes;
use eframe::egui::{self, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

#[test]
fn busca_por_id_e_por_nome() {
    assert_eq!(buscar_acoes("sidebar.toggle").first().map(|a| a.0), Some("sidebar.toggle"));
    assert_eq!(buscar_acoes("paleta").first().map(|a| a.0), Some("commandPalette.toggle"));
    assert!(buscar_acoes("no-such-action").is_empty());
    assert_eq!(buscar_acoes("  ").len(), crate::t3::atalhos::CONFIGURABLE.len());
}

fn digitar(h: &mut Harness<'_, Desktop>, texto: &str) {
    let campo = h
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.accesskit_node().placeholder() == Some("Buscar ação"))
        .expect("campo Buscar ação");
    campo.click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text(texto.to_owned()));
    h.run_steps(3);
}

#[test]
fn digitar_na_busca_filtra_a_janela() {
    let mut h = Harness::builder().with_size(vec2(1100.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().t3.keys_open = true;
    h.run_steps(3);
    assert!(h.query_by_label("Paleta de comandos").is_some());
    digitar(&mut h, "sidebar.toggle");
    assert!(h.query_by_label("Mostrar ou esconder a barra lateral").is_some());
    assert!(h.query_by_label("Paleta de comandos").is_none(), "a busca filtra a lista");
    digitar(&mut h, "zzz-nada");
    assert!(h.query_by_label("Nenhum resultado.").is_some());
}
