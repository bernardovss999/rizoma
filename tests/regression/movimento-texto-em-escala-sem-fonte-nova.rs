//! Motor de movimento (v0.1.6): texto em escala sem tamanho de fonte novo. A galeria é diagramada uma vez e escalada:
//! o tamanho cresce contínuo (sem degraus de 1 px), nenhum glifo novo entra no atlas de fonte, a escala 1 é a própria
//! galeria (nítida) e a cópia escalada é refeita no lugar, sem alocar outra a cada quadro. O rótulo que troca anima a
//! largura na mola e o texto novo entra com zoom de 95 % a 100 %.

use super::*;
use eframe::egui::{self, Color32, FontId, Id, RawInput, Shape, ViewportId, pos2};
use std::sync::Arc;
use std::time::Duration;

#[test]
fn galeria_cresce_continua_sem_glifo_novo_no_atlas() {
    let ctx = egui::Context::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        let base = ctx.fonts(|f| f.layout_no_wrap("Uma raiz só para".into(), FontId::proportional(100.0), Color32::WHITE));
        let atlas = ctx.fonts(|f| (f.font_image_size(), f.font_atlas_fill_ratio()));
        let mut galeria = GaleriaEscalavel::nova(base.clone());
        let mut antes = 0.0;
        for i in 0..=100 {
            let k = 0.4 + 0.6 * i as f32 / 100.0;
            let g = galeria.em(k);
            assert!((g.size().x - base.size().x * k).abs() < 0.01, "largura em {k}: {}", g.size().x);
            assert!(g.size().x > antes, "cresce a cada passo, sem degrau");
            antes = g.size().x;
            let (v, v0) = (&g.rows[0].row.visuals.mesh.vertices, &base.rows[0].row.visuals.mesh.vertices);
            assert!(v.iter().zip(v0).all(|(a, b)| (a.pos.to_vec2() - b.pos.to_vec2() * k).length() < 1e-3 && a.uv == b.uv), "glifos escalados, mesma textura");
        }
        assert_eq!(atlas, ctx.fonts(|f| (f.font_image_size(), f.font_atlas_fill_ratio())), "nenhum glifo novo no atlas");
        assert!(Arc::ptr_eq(&galeria.em(1.0), &base), "na escala 1, a própria galeria");
        let primeira = Arc::as_ptr(&galeria.em(0.7));
        let segunda = Arc::as_ptr(&galeria.em(0.8));
        assert_eq!(primeira, segunda, "a cópia escalada é refeita no lugar");
    });
}

#[test]
fn rotulo_que_troca_anima_a_largura_na_mola_e_o_texto_entra_com_zoom() {
    let ctx = egui::Context::default();
    let id = Id::new("rotulo-teste");
    let mut larguras = Vec::new();
    let mut textos_por_quadro = Vec::new();
    for n in 0..40 {
        let t = n as f64 / 60.0;
        let texto = if n < 5 { "Opus 5.5" } else { "Sonnet 5 · padrão" };
        let saida = ctx.run(RawInput { time: Some(t), ..Default::default() }, |ctx| {
            crate::motion::store(ctx, crate::motion::Motion { on: true, now: t, ..Default::default() });
            egui::CentralPanel::default().show(ctx, |ui| {
                let galeria = ui.painter().layout_no_wrap(texto.into(), FontId::proportional(13.0), Color32::WHITE);
                larguras.push(largura_que_troca(ui, id.with("w"), galeria.size().x + 40.0, false));
                texto_que_troca(ui, id, galeria, pos2(20.0, 20.0), Color32::WHITE);
            });
        });
        let textos: Vec<(String, f32)> = saida
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((t.galley.job.text.clone(), t.galley.size().x)),
                _ => None,
            })
            .collect();
        let pede = saida.viewport_output.get(&ViewportId::ROOT).is_some_and(|v| v.repaint_delay == Duration::ZERO);
        textos_por_quadro.push((textos, pede));
    }
    let (antes, depois) = (larguras[4], *larguras.last().unwrap());
    assert!(depois > antes + 20.0, "a largura nova é maior: {antes} → {depois}");
    assert!(larguras[6] < depois - 10.0, "a largura anda, não salta: {:?}", &larguras[4..10]);
    let pico = larguras.iter().copied().fold(f32::MIN, f32::max);
    assert!(pico > depois + 0.5 && pico < depois + 0.12 * (depois - antes), "passa só um pouco do alvo (mola): pico {pico}, alvo {depois}");
    // No meio da troca há os dois textos (o antigo saindo, o novo entrando menor); no fim, só o novo, inteiro.
    let (meio, _) = &textos_por_quadro[7];
    assert!(meio.iter().any(|(t, _)| t == "Opus 5.5") && meio.iter().any(|(t, _)| t == "Sonnet 5 · padrão"), "{meio:?}");
    let (fim, pede) = textos_por_quadro.last().unwrap();
    assert_eq!(fim.len(), 1, "no fim, só o texto novo: {fim:?}");
    assert!(!pede, "assentado, o rótulo não pede quadro");
    let novo_meio = meio.iter().find(|(t, _)| t != "Opus 5.5").unwrap().1;
    assert!(novo_meio < fim[0].1 - 0.1 && novo_meio > 0.94 * fim[0].1, "entra com zoom de 95 % a 100 %: {novo_meio} / {}", fim[0].1);
}
