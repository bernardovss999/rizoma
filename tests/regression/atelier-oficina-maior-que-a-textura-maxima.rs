//! Regressão v0.1.6: a oficina (2172×724) ia à placa no tamanho original e o egui sem placa de vídeo, que só garante
//! texturas de 2048 px, derrubava a janela com "maximum texture side is 2048"; o quadro reduz a imagem sem deformar.

use super::*;

#[test]
fn regressao_v016_imagens_do_quadro_cabem_na_menor_textura_do_egui() {
    let maximo = egui::RawInput::default().max_texture_side.unwrap_or(2048);
    assert!(maximo >= LADO_MAXIMO as usize, "o egui garante {maximo} px");
    for (imagem, original) in [(Imagem::Oficina, [2172usize, 724]), (Imagem::Grao, [1024, 1024])] {
        let bytes = imagem.embutida().expect("a imagem está embutida em assets/entrada");
        let m = mascara(bytes).expect("a PNG abre");
        assert!(m.size[0] <= LADO_MAXIMO as usize && m.size[1] <= LADO_MAXIMO as usize, "{imagem:?} com {:?}", m.size);
        let (antes, depois) = (original[0] as f32 / original[1] as f32, m.size[0] as f32 / m.size[1] as f32);
        assert!((antes - depois).abs() < 0.01, "{imagem:?} deformou: {antes} → {depois}");
        // Máscara: branca, com a tinta no alfa (nem toda transparente, nem toda cheia).
        assert!(m.pixels.iter().all(|p| p.r() == p.g() && p.g() == p.b()), "{imagem:?} sem matiz");
        assert!(m.pixels.iter().any(|p| p.a() > 128) && m.pixels.iter().any(|p| p.a() < 32), "{imagem:?} tem tinta e papel");
    }
    // E a janela de teste (sem placa de vídeo) recebe as duas sem cair.
    let ctx = egui::Context::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        testes::carregar_agora(ctx);
    });
    assert!(testes::id_da_textura(&ctx, Imagem::Oficina).is_some() && testes::id_da_textura(&ctx, Imagem::Grao).is_some());
}
