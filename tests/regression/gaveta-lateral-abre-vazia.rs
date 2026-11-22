//! Bug (v0.1.5): a barra lateral (e o diff e o terminal) abria como uma faixa vazia que crescia: o
//! `show_animated_inside` do egui não desenha o conteúdo durante a animação, que só aparecia no fim (e sumia no primeiro
//! quadro ao fechar). Agora o conteúdo, já na largura final, entra deslizando junto com a borda.

use super::inicio_parado_repinta_20_vezes_por_segundo::app_com_movimento;
use egui_kittest::kittest::Queryable;

#[test]
fn barra_lateral_desliza_com_o_conteudo_a_vista() {
    let mut h = app_com_movimento();
    h.state_mut().t3.side_open = false;
    for _ in 0..60 {
        h.step();
    }
    assert!(h.query_by_label("Nova thread").is_none(), "fechada, a barra não aparece");
    h.state_mut().t3.side_open = true;
    for _ in 0..4 {
        h.step();
    }
    let no_meio = h.query_by_label("Nova thread").map(|n| n.rect());
    assert!(no_meio.is_some(), "no meio da animação de abrir, o conteúdo da barra já aparece");
    assert!(no_meio.unwrap().left() < 0.0, "e vem deslizando da esquerda: {:?}", no_meio);
    for _ in 0..40 {
        h.step();
    }
    let aberta = h.get_by_label("Nova thread").rect();
    assert!(aberta.left() >= 0.0, "aberta, no lugar: {aberta:?}");
    // Parada, a barra fica na largura dela (256 px menos as margens), e não encolhe para a mínima nos quadros seguintes.
    for _ in 0..10 {
        h.step();
    }
    let parada = h.get_by_label("Nova thread").rect();
    assert!((parada.width() - aberta.width()).abs() < 0.5 && (parada.width() - 232.0).abs() < 1.0, "a barra mudou de largura parada: {aberta:?} → {parada:?}");
    // Fechando: o conteúdo sai deslizando (não some no primeiro quadro).
    h.state_mut().t3.side_open = false;
    for _ in 0..3 {
        h.step();
    }
    let fechando = h.query_by_label("Nova thread").map(|n| n.rect());
    assert!(fechando.is_some_and(|r| r.left() < aberta.left()), "fechando, o conteúdo sai pela esquerda: {fechando:?}");
    for _ in 0..40 {
        h.step();
    }
    assert!(h.query_by_label("Nova thread").is_none(), "fechada de novo");
}
