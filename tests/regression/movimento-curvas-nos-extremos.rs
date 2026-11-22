//! Motor de movimento (v0.1.6): as curvas começam em 0 e terminam em 1, a mola passa do alvo só o esperado (~9 %), o
//! ease-out sobe sem voltar, trocar o alvo no meio não dá salto e a mola física chega ao mesmo lugar em qualquer taxa
//! de quadros.

use super::*;

const TODAS: [Curva; 5] = [Curva::Linear, Curva::Sai, Curva::EntraSai, Curva::Mola, Curva::Gaveta];

#[test]
fn curvas_comecam_em_zero_terminam_em_um_e_prendem_as_pontas() {
    for curva in TODAS {
        assert!(curva.em(0.0).abs() < 1e-4, "{curva:?} em 0: {}", curva.em(0.0));
        assert!((curva.em(1.0) - 1.0).abs() < 1e-4, "{curva:?} em 1: {}", curva.em(1.0));
        assert!(curva.em(-2.0).abs() < 1e-4, "{curva:?} abaixo de 0 fica em 0");
        assert!((curva.em(3.0) - 1.0).abs() < 1e-4, "{curva:?} acima de 1 fica em 1");
    }
}

#[test]
fn mola_passa_do_alvo_so_o_esperado_e_volta() {
    let amostras: Vec<f32> = (0..=1000).map(|i| mola(i as f32 / 1000.0)).collect();
    let pico = amostras.iter().copied().fold(f32::MIN, f32::max);
    // `cubic-bezier(0.175, 0.885, 0.32, 1.275)`: o pico fica perto de 1,087.
    assert!(pico > 1.05 && pico < 1.12, "pico da mola: {pico}");
    let passa = amostras.iter().position(|v| *v > 1.0).expect("a mola passa do alvo");
    assert!(passa < 700, "passa do alvo antes de 70 % do tempo ({passa})");
    assert!(amostras.iter().all(|v| *v > -0.01), "não recua abaixo do começo");
    assert!((amostras[1000] - 1.0).abs() < 1e-4, "e volta ao alvo no fim");
}

#[test]
fn ease_out_sobe_sem_voltar_e_assenta_e_o_ease_in_out_e_simetrico() {
    let mut antes = 0.0;
    for i in 1..=400 {
        let v = sai(i as f32 / 400.0);
        assert!(v >= antes - 1e-6 && v <= 1.0 + 1e-6, "ease-out monótono e sem passar do alvo em {i}: {v}");
        antes = v;
    }
    assert!(sai(0.5) > 0.6, "sai rápido: {}", sai(0.5));
    assert!(sai(1.0) - sai(0.98) < 0.01, "assenta devagar no fim");
    for i in 0..=40 {
        let t = i as f32 / 40.0;
        assert!((entra_sai(t) + entra_sai(1.0 - t) - 1.0).abs() < 2e-3, "ease-in-out simétrico em {t}");
    }
    assert!(entra_sai(0.1) < 0.05 && entra_sai(0.9) > 0.95, "começa e termina devagar");
}

#[test]
fn transicao_troca_de_alvo_sem_salto() {
    let mut t = Transicao::parada(0.0);
    t.mirar(100.0, 0.0, 0.4, Curva::Mola);
    let meio = t.valor(0.2);
    assert!(meio > 0.0 && meio < 110.0);
    t.mirar(-50.0, 0.2, 0.4, Curva::Sai);
    assert!((t.valor(0.2) - meio).abs() < 1e-3, "o alvo novo parte do valor de agora");
    assert!((t.valor(0.6) + 50.0).abs() < 1e-4 && t.terminou(0.6), "e chega no tempo");
    // O mesmo alvo não reinicia a transição.
    let mut u = Transicao::parada(0.0);
    u.mirar(10.0, 0.0, 1.0, Curva::Linear);
    u.mirar(10.0, 0.5, 1.0, Curva::Linear);
    assert!((u.valor(0.5) - 5.0).abs() < 1e-4);
}

#[test]
fn mola_fisica_chega_ao_mesmo_lugar_a_30_60_e_144_fps() {
    for (omega, zeta) in [(12.0, 0.4), (9.0, 1.0), (6.0, 1.6)] {
        // 0,5 s é um número inteiro de quadros nas três taxas.
        let fim: Vec<(f32, f32)> = [30.0_f32, 60.0, 144.0]
            .iter()
            .map(|fps| {
                let mut m = Mola::nova(0.0, omega, zeta);
                m.alvo = 100.0;
                for _ in 0..(0.5 * fps).round() as usize {
                    m.avancar(1.0 / fps);
                }
                (m.x, m.v)
            })
            .collect();
        for f in &fim[1..] {
            assert!((f.0 - fim[0].0).abs() < 1e-2 && (f.1 - fim[0].1).abs() < 1e-1, "ω {omega} ζ {zeta}: {fim:?}");
        }
    }
    let mut balanca = Mola::nova(0.0, 12.0, 0.4);
    balanca.alvo = 1.0;
    let mut pico = 0.0_f32;
    for _ in 0..120 {
        balanca.avancar(1.0 / 60.0);
        pico = pico.max(balanca.x);
    }
    assert!(pico > 1.1, "ζ < 1 passa do alvo: {pico}");
    let mut critica = Mola::nova(0.0, 12.0, 1.0);
    critica.alvo = 1.0;
    for _ in 0..180 {
        critica.avancar(1.0 / 60.0);
        assert!(critica.x <= 1.0 + 1e-4, "ζ = 1 não passa do alvo: {}", critica.x);
    }
    assert!(critica.parada() && critica.x == 1.0, "assenta exatamente no alvo e para");
}
