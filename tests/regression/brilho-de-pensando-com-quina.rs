//! Bug (v0.1.5): o brilho de "Pensando", "Trabalhando há…" e o ponto de "trabalhando" da barra lateral era
//! `0.55 + 0.45·|sin(ωt)|`: uma quina a cada meio período (a luz batia no fundo e voltava de repente), redesenhado a
//! 16 fps (60 ms). Agora é um cosseno liso, redesenhado a 30 fps enquanto está na tela. O teste mede o salto da
//! derivada da fórmula antiga (reproduz o defeito) e exige que o brilho novo não tenha salto.

use super::*;
use std::f32::consts::TAU;

/// O maior salto entre derivadas vizinhas de `f` em [0, 4] s, amostrada a cada milissegundo.
fn maior_salto_da_derivada(f: impl Fn(f64) -> f32) -> f32 {
    let h = 0.001;
    let derivadas: Vec<f32> = (0..4000).map(|i| (f(i as f64 * h + h) - f(i as f64 * h)) / h as f32).collect();
    derivadas.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn brilho_vivo_e_liso_sem_quina() {
    let antigo = |t: f64| 0.55 + 0.45 * ((t * 2.6) as f32).sin().abs();
    assert!(maior_salto_da_derivada(antigo) > 1.0, "a fórmula antiga tem quina (salto de {})", maior_salto_da_derivada(antigo));
    let novo = |t: f64| brilho(t, 1.2, 0.55);
    assert!(maior_salto_da_derivada(novo) < 0.05, "o brilho novo é liso (salto de {})", maior_salto_da_derivada(novo));
    for i in 0..2000 {
        let v = novo(i as f64 * 0.003);
        assert!((0.55 - 1e-5..=1.0 + 1e-5).contains(&v), "fica entre 0,55 e 1: {v}");
    }
    // A onda é lisa também na volta do período.
    assert!((onda(0.0, 1.8) - onda(1.8, 1.8)).abs() < 1e-4 && (onda(0.9, 1.8) - 1.0).abs() < 1e-4);
    assert!((onda(0.45, 1.8) - (0.5 - 0.5 * (TAU * 0.25).cos())).abs() < 1e-4);
    assert!(QUADRO_VIVO.as_millis() <= 34, "os sinais vivos redesenham a 30 fps ou mais");
}
