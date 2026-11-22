//! Motor de movimento (v0.1.6): mede o tempo por quadro dos animadores. Uma tela do Rizoma usa algumas dezenas; aqui
//! são mil transições e mil molas mexendo ao mesmo tempo, quadro a quadro, e o tempo de cada quadro tem de caber com
//! folga nos 16,7 ms de um quadro a 60 fps (mesmo no perfil de teste, sem otimização).

use super::*;
use eframe::egui::{self, Id, RawInput};
use std::time::Instant;

const ANIMADORES: usize = 1000;
const QUADROS: usize = 90;

/// Média e pior tempo (ms) de `por_quadro` dentro de quadros de 60 fps com o movimento ligado. São três passadas e vale
/// o menor tempo de cada quadro: um custo de verdade se repete no mesmo quadro em todas, um pico de outro teste
/// disputando a CPU (a suíte roda em paralelo) não.
fn medir(mut por_quadro: impl FnMut(&egui::Context, usize)) -> (f64, f64) {
    let mut passadas = Vec::new();
    for _ in 0..3 {
        let ctx = egui::Context::default();
        let mut tempos = Vec::with_capacity(QUADROS);
        for n in 0..QUADROS {
            let t = n as f64 / 60.0;
            let _ = ctx.run(RawInput { time: Some(t), ..Default::default() }, |ctx| {
                crate::motion::store(ctx, crate::motion::Motion { on: true, now: t, ..Default::default() });
                let inicio = Instant::now();
                por_quadro(ctx, n);
                tempos.push(inicio.elapsed().as_secs_f64() * 1000.0);
            });
        }
        passadas.push(tempos);
    }
    // O primeiro quadro cria os estados; a medida é do movimento.
    let melhores: Vec<f64> = (1..QUADROS).map(|i| passadas.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min)).collect();
    (melhores.iter().sum::<f64>() / melhores.len() as f64, melhores.iter().copied().fold(0.0, f64::max))
}

#[test]
fn mil_animadores_cabem_com_folga_num_quadro() {
    let ids: Vec<Id> = (0..ANIMADORES).map(|i| Id::new(("animador-carga", i))).collect();
    let (media_t, pior_t) = medir(|ctx, n| {
        // Alvo novo a cada 20 quadros: sempre há transições no meio do caminho.
        let alvo = (n / 20) as f32 * 10.0;
        for (i, id) in ids.iter().enumerate() {
            std::hint::black_box(animar(ctx, *id, alvo + i as f32, 0.4, Curva::Mola));
        }
    });
    let (media_m, pior_m) = medir(|ctx, n| {
        let alvo = (n / 20) as f32 * 10.0;
        for (i, id) in ids.iter().enumerate() {
            std::hint::black_box(animar_mola(ctx, *id, alvo + i as f32, 14.0, 0.6));
        }
    });
    println!(
        "tempo por quadro de {ANIMADORES} animadores: transição média {media_t:.3} ms (pior {pior_t:.3}), mola média {media_m:.3} ms (pior {pior_m:.3}); por animador {:.2} µs / {:.2} µs",
        media_t * 1000.0 / ANIMADORES as f64,
        media_m * 1000.0 / ANIMADORES as f64,
    );
    assert!(media_t < 8.0 && media_m < 8.0, "mil animadores passaram de 8 ms por quadro: {media_t:.3} / {media_m:.3}");
}
