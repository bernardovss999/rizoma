//! Bug (v0.1.5): na abertura, o título (e o subtítulo) mudava de tamanho trocando o tamanho da fonte a cada quadro,
//! arredondado para inteiro: o texto crescia aos degraus (vários quadros iguais e um salto de 1 px de fonte) e cada
//! tamanho novo rasterizava glifos grandes no atlas de fonte, que crescia no meio da animação e era reenviado inteiro
//! (engasgo). Agora o texto é diagramado em poucos tamanhos fixos, aquecidos no primeiro quadro, e escalado.

use super::super::Entrada;
use super::super::imagens::Imagens;
use eframe::egui::{self, Pos2, Rect, Shape, vec2};

const TITULO_2: &str = super::super::textos::TITULO_2;

/// Pinta a abertura parada no instante `t` (relógio da abertura) e devolve a maior largura desenhada da 2ª linha do
/// título (0 se não há).
fn largura_do_titulo(ctx: &egui::Context, entrada: &mut Entrada, t: f32) -> f32 {
    entrada.congelada = Some(t);
    let tela = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 850.0));
    let saida = ctx.run(egui::RawInput { screen_rect: Some(tela), ..Default::default() }, |ctx| {
        entrada.mostrar(ctx, 0.0);
    });
    saida
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.job.text == TITULO_2 && t.opacity_factor > 0.5 => Some(t.galley.size().x),
            _ => None,
        })
        .fold(0.0, f32::max)
}

#[test]
fn titulo_cresce_continuo_sem_glifo_novo_no_meio_da_abertura() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    crate::tema::definir_escuro(false);
    let ctx = egui::Context::default();
    crate::desktop::install_fonts(&ctx);
    let mut entrada = Entrada::nova(0.0, Imagens::vazias());
    // Os dois primeiros quadros aquecem as fontes da abertura; dali em diante o atlas não pode crescer.
    largura_do_titulo(&ctx, &mut entrada, 0.0);
    largura_do_titulo(&ctx, &mut entrada, 1.0 / 60.0);
    let atlas = ctx.fonts(|f| (f.font_image_size(), f.font_atlas_fill_ratio()));
    let ritmo = super::super::linha::RITMO;
    // Os dois crescimentos do título, no relógio da abertura: 0,65–1,05 s e 1,92–2,06 s do vídeo.
    for (de, ate) in [(0.65 * ritmo, 1.05 * ritmo), (1.92 * ritmo, 2.06 * ritmo)] {
        let mut larguras = Vec::new();
        let mut t = de + 1.0 / 60.0;
        while t < ate - 1.0 / 60.0 {
            larguras.push(largura_do_titulo(&ctx, &mut entrada, t));
            t += 1.0 / 60.0;
        }
        let degraus = larguras.windows(2).filter(|w| (w[1] - w[0]).abs() < 1e-3).count();
        assert_eq!(degraus, 0, "o título ficou parado em {degraus} quadros enquanto crescia ({de:.2}–{ate:.2} s): {larguras:?}");
        assert!(larguras.windows(2).all(|w| w[1] > w[0]), "cresce a cada quadro: {larguras:?}");
    }
    // O resto da abertura (cursores, medidas, troca para a serifa, a nuvem) também não traz glifo novo.
    let mut t = 0.0;
    while t <= super::super::linha::DURACAO {
        largura_do_titulo(&ctx, &mut entrada, t);
        t += 0.1;
    }
    assert_eq!(atlas, ctx.fonts(|f| (f.font_image_size(), f.font_atlas_fill_ratio())), "o atlas de fonte cresceu no meio da abertura");
}
