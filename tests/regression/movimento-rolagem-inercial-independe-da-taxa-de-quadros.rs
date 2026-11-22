//! Motor de movimento (v0.1.6): a rolagem inercial estilo Lenis anda ~10 % do caminho por quadro a 60 fps e chega ao
//! mesmo lugar a 30, 60 ou 144 fps (a fração é `1 - exp(-k·dt)`). Na área do egui, a roda vira deslize (não salta) e,
//! assentada, a área para de pedir quadro.

use super::*;
use eframe::egui::{self, Event, MouseWheelUnit, RawInput, Rect, ScrollArea, ViewportId, pos2, vec2};
use std::time::Duration;

#[test]
fn inercia_chega_ao_mesmo_lugar_a_30_60_e_144_fps() {
    for k in [K_RODA, K_SEGUIR] {
        let lugar = |fps: f32, segundos: f32| {
            let mut i = Inercia { atual: 0.0, alvo: 1000.0 };
            for _ in 0..(segundos * fps).round() as usize {
                i.avancar(1.0 / fps, k);
            }
            i.atual
        };
        // 1/6 s é um número inteiro de quadros nas três taxas.
        for sextos in 1..=3 {
            let s = sextos as f32 / 6.0;
            let (a, b, c) = (lugar(30.0, s), lugar(60.0, s), lugar(144.0, s));
            assert!((a - b).abs() < 0.5 && (b - c).abs() < 0.5, "k {k}, {s} s: {a} {b} {c}");
        }
    }
    let mut um_quadro = Inercia { atual: 0.0, alvo: 100.0 };
    um_quadro.avancar(1.0 / 60.0, K_RODA);
    assert!((um_quadro.atual - 10.0).abs() < 0.2, "o lerp de 0,1 por quadro do Lenis a 60 fps: {}", um_quadro.atual);
    let mut chega = Inercia { atual: 0.0, alvo: 100.0 };
    let mut quadros = 0;
    while chega.avancar(1.0 / 60.0, K_RODA) {
        quadros += 1;
        assert!(quadros < 200, "não chegou");
    }
    assert_eq!(chega.atual, 100.0, "termina exatamente no alvo");
}

#[test]
fn deslize_do_botao_do_meio_anda_o_mesmo_em_qualquer_taxa() {
    let andou = |fps: f32| (0..fps as usize).map(|_| deslize_do_meio(1.0 / fps)).sum::<f32>();
    let (a, b, c) = (andou(30.0), andou(60.0), andou(144.0));
    assert!((a - b).abs() < 1.0 && (b - c).abs() < 1.0, "{a} {b} {c}");
    assert!((b + 1080.0).abs() < 1.0, "1080 px por segundo para baixo (os 18 px por quadro de antes a 60 fps)");
}

/// Uma área de 600 linhas numa janela de 400×300: roda de `delta` aos 0,1 s (o mesmo instante em qualquer taxa) e
/// devolve, quadro a quadro, o deslocamento que cada quadro desenhou e se ele pediu quadro novo.
fn rolar(fps: f32, delta: f32, segundos: f32) -> Vec<(f64, f32, bool)> {
    let ctx = egui::Context::default();
    let tela = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
    let mut saida = Vec::new();
    let quadros = (segundos * fps).round() as usize;
    for n in 0..quadros {
        let t = n as f64 / fps as f64;
        // O ponteiro entra uma vez e fica; a roda gira aos 0,1 s. Sem outro evento (o egui repinta depois de qualquer
        // evento, e o que se mede aqui é se a rolagem para de pedir quadro sozinha).
        let roda = n == (0.1 * fps).round() as usize;
        let mut eventos = Vec::new();
        if n == 0 || roda {
            eventos.push(Event::PointerMoved(pos2(200.0, 150.0)));
        }
        if roda {
            eventos.push(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -delta), modifiers: Default::default() });
        }
        let mut desenhado = 0.0;
        let out = ctx.run(RawInput { time: Some(t), screen_rect: Some(tela), predicted_dt: 1.0 / fps, events: eventos, ..Default::default() }, |ctx| {
            crate::motion::store(ctx, crate::motion::Motion { on: true, now: t, ..Default::default() });
            egui::CentralPanel::default().show(ctx, |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).suave(ui, "teste-rolagem").show_viewport(ui, |ui, viewport| {
                    desenhado = viewport.min.y;
                    for i in 0..600 {
                        ui.label(format!("linha {i}"));
                    }
                });
            });
        });
        let pede = out.viewport_output.get(&ViewportId::ROOT).is_some_and(|v| v.repaint_delay == Duration::ZERO);
        saida.push((t, desenhado, pede));
    }
    saida
}

#[test]
fn roda_vira_deslize_que_chega_ao_mesmo_lugar_em_qualquer_taxa() {
    let lentos = rolar(30.0, 600.0, 3.0);
    let rapidos = rolar(120.0, 600.0, 3.0);
    let fim = |v: &Vec<(f64, f32, bool)>| v.last().unwrap().1;
    assert!((fim(&lentos) - 600.0).abs() < 1.0 && (fim(&rapidos) - 600.0).abs() < 1.0, "chega aos 600 px: {} {}", fim(&lentos), fim(&rapidos));
    // Desliza: nenhum quadro salta mais que um terço do caminho, e o caminho sobe sem voltar.
    for v in [&lentos, &rapidos] {
        let maior_salto = v.windows(2).map(|w| w[1].1 - w[0].1).fold(0.0_f32, f32::max);
        assert!(maior_salto < 200.0, "saltou {maior_salto} px num quadro");
        assert!(v.windows(2).all(|w| w[1].1 >= w[0].1 - 0.01), "o deslize não volta");
    }
    // O mesmo caminho no tempo (com um quadro de folga do egui), a 30 e a 120 fps.
    let em = |v: &Vec<(f64, f32, bool)>, t: f64| v.iter().find(|q| q.0 >= t).unwrap().1;
    for t in [0.4, 0.6, 1.0] {
        let (a, b) = (em(&lentos, t), em(&rapidos, t));
        assert!((a - b).abs() < 0.12 * 600.0, "em {t} s: {a} a 30 fps × {b} a 120 fps");
    }
    // Assentou: os últimos quadros não pedem quadro novo.
    assert!(!lentos.last().unwrap().2 && !rapidos.last().unwrap().2, "parado, a rolagem não pede quadro");
}
