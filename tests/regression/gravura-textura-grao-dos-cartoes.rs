//! Encaixe v0.1.6: a textura da abertura vira o grão de papel de todo cartão.

use super::*;

#[test]
fn encaixe_textura_grao_dos_cartoes() {
    super::tests::conferir(Placa::Textura, Pasta::Entrada, "textura.png", 1.0, "grão dos cartões", include_str!("../../src/desktop/componentes.rs"), "gravuras::grao(");
}

#[test]
fn encaixe_textura_pinta_o_grao_dentro_do_cartao_em_ladrilho() {
    let ctx = egui::Context::default();
    let Visual::Imagem { textura, .. } = super::tests::esperar(&ctx, Placa::Textura) else { panic!("a textura está em assets/entrada") };
    let mut cartao = Rect::NOTHING;
    let graos = super::tests::imagens_pintadas(&ctx, 900.0, textura, |ui| {
        let r = ui.scope(|ui| super::super::card(ui, |ui| { ui.label("cartão"); })).response.rect;
        cartao = r;
    });
    assert_eq!(graos.len(), 1, "um grão por cartão");
    assert!(cartao.expand(0.5).contains_rect(graos[0]), "o grão não sai do cartão");
    assert!(GRAO_ALFA <= 0.08, "o grão só se percebe de perto");
}
