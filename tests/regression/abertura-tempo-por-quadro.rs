//! Abertura (v0.1.6): mede o tempo de CPU de cada quadro da abertura inteira a 60 fps (a cena, a pintura e a
//! tesselação do egui; a placa de vídeo fica de fora). A média tem de caber num quadro de 60 fps mesmo no perfil de
//! teste, sem otimização, e depois do primeiro quadro (que aquece as fontes) nenhum quadro pode engasgar.

use super::super::Entrada;
use super::super::imagens::Imagens;
use eframe::egui::{self, Pos2, Rect, vec2};
use std::time::Instant;

/// O tempo de CPU (ms) de cada quadro da abertura inteira a 60 fps.
fn medir_uma_vez(ctx: &egui::Context) -> Vec<f64> {
    let mut entrada = Entrada::nova(0.0, Imagens::vazias());
    let tela = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 850.0));
    let mut tempos = Vec::new();
    let mut t = 0.0_f32;
    while t <= super::super::linha::DURACAO {
        entrada.congelada = Some(t);
        let inicio = Instant::now();
        let saida = ctx.run(egui::RawInput { screen_rect: Some(tela), time: Some(t as f64), ..Default::default() }, |ctx| {
            entrada.mostrar(ctx, t as f64);
        });
        let primitivos = ctx.tessellate(saida.shapes, saida.pixels_per_point);
        std::hint::black_box(primitivos);
        tempos.push(inicio.elapsed().as_secs_f64() * 1000.0);
        t += 1.0 / 60.0;
    }
    tempos
}

#[test]
fn quadros_da_abertura_cabem_em_60_fps() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    crate::tema::definir_escuro(false);
    // Três passadas: um engasgo de verdade (glifo novo no atlas, alocação grande) volta no mesmo quadro em todas; um pico
    // de outro teste disputando a CPU, não. Vale o menor tempo de cada quadro.
    let ctx = egui::Context::default();
    crate::desktop::install_fonts(&ctx);
    let passadas: Vec<Vec<f64>> = (0..3).map(|_| medir_uma_vez(&ctx)).collect();
    let primeiro = passadas[0][0];
    let melhores: Vec<f64> = (1..passadas[0].len()).map(|i| passadas.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min)).collect();
    let media = melhores.iter().sum::<f64>() / melhores.len() as f64;
    let mut ordenados = melhores.clone();
    ordenados.sort_by(f64::total_cmp);
    let p99 = ordenados[(ordenados.len() as f64 * 0.99) as usize];
    let pior = *ordenados.last().unwrap();
    println!(
        "abertura: {} quadros, primeiro {primeiro:.2} ms (aquece as fontes, atrás do papel), média {media:.2} ms, 99% abaixo de {p99:.2} ms, pior {pior:.2} ms (perfil de teste, sem otimização)",
        passadas[0].len()
    );
    assert!(media < 1000.0 / 60.0, "a média passou de um quadro de 60 fps: {media:.2} ms");
    assert!(pior < 2.0 * 1000.0 / 60.0, "um quadro da abertura engasga em toda passada: {pior:.2} ms");
}
