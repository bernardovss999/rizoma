//! Regressão v0.1.6: no tema escuro o grão do papel ia com a mesma tinta do claro (5 %) e, claro sobre o quase preto,
//! marmorizava a folha inteira (visto na captura da Memória); no escuro o grão é mais leve que no claro.

use super::testes::*;
use super::*;

/// A tinta (alfa) do grão que a folha pinta no tema pedido.
fn tinta_do_grao(escuro: bool) -> u8 {
    crate::tema::definir_escuro(escuro);
    let ctx = egui::Context::default();
    carregar_agora(&ctx);
    let saida = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 500.0))), ..Default::default() }, |ctx| folha(ctx));
    let grao = id_da_textura(&ctx, Imagem::Grao).expect("o grão está embutido em assets/entrada");
    formas(&saida.shapes)
        .iter()
        .filter_map(|f| match f {
            Shape::Mesh(m) if m.texture_id == grao => m.vertices.iter().map(|v| v.color.a()).max(),
            _ => None,
        })
        .max()
        .expect("a folha pinta o grão")
}

#[test]
fn regressao_v016_grao_do_papel_e_leve_e_mais_leve_no_escuro() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let (claro, escuro) = (tinta_do_grao(false), tinta_do_grao(true));
    crate::tema::definir_escuro(false);
    // Até 5 % de tinta no claro (a abertura usa 7 %) e até 3 % no escuro.
    assert!(claro > 0 && claro <= 13, "grão no claro com alfa {claro}");
    assert!(escuro > 0 && escuro <= 8, "grão no escuro com alfa {escuro}: marmoriza a folha");
    assert!(escuro < claro, "no escuro o grão é mais leve ({escuro} x {claro})");
}
