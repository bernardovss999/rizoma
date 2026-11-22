// Bug (v0.1.6): a logo nova só estava na janela e na abertura; dentro do app a marca do Rizoma era só texto.

use eframe::egui;

#[test]
fn textura_da_logo_e_a_nova_e_carrega_uma_vez_so() {
    let ctx = egui::Context::default();
    let a = crate::marca::textura(&ctx).expect("a logo abre");
    assert_eq!(a.size(), [256, 256], "é o quadro de 256 px do .ico novo");
    let b = crate::marca::textura(&ctx).expect("a logo abre");
    assert_eq!(a.id(), b.id(), "a segunda chamada reaproveita a textura");
}

#[test]
fn card_de_boas_vindas_desenha_a_logo() {
    let fonte = include_str!("../../src/desktop/recursos.rs");
    assert!(fonte.contains("crate::marca::textura"), "o card de boas-vindas não usa a logo do Rizoma");
}
