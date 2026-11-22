//! Comportamento (v0.1.6, `MorphingText` do campo de chat): o seletor do compositor que troca de rótulo (outro modelo,
//! outro agente) anda a largura na mola e o nome novo entra com fade e zoom, em vez de pular de largura num quadro. A
//! troca de modo (com nome ↔ só ícone, janela estreita) continua direta.

use crate::desktop::icones::Icon;
use crate::desktop::t3::{Lead, NIVEL_COMPACTO, seletor};
use eframe::egui::{Id, Rect, vec2};
use egui_kittest::Harness;

/// Quadro em que o rótulo troca (os anteriores mostram o antigo).
const TROCA: u32 = 6;

#[test]
fn seletor_anda_a_largura_quando_o_rotulo_troca() {
    let logos = crate::ecosystem::Logos::new();
    let mut h = Harness::builder().with_size(vec2(600.0, 120.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        move |ui, estado: &mut (u32, Vec<(u32, f32)>, u8)| {
            if estado.0 == 0 {
                // As fontes do app valem a partir do quadro seguinte: o primeiro quadro só as instala.
                crate::desktop::install_fonts(ui.ctx());
                estado.0 += 1;
                return;
            }
            crate::motion::store(ui.ctx(), crate::motion::Motion { on: true, now: ui.input(|i| i.time), ..Default::default() });
            ui.data_mut(|d| d.insert_temp(Id::new(NIVEL_COMPACTO), estado.2));
            let rotulo = if estado.0 < TROCA { "Opus 5.5" } else { "Sonnet 5 · padrão do Claude" };
            let r: Rect = seletor(ui, &logos, Lead::Icon(Icon::Cpu), rotulo, 2).rect;
            estado.1.push((estado.0, r.width()));
            estado.0 += 1;
        },
        (0, Vec::new(), 0),
    );
    for _ in 0..45 {
        h.step();
    }
    let medidas = h.state().1.clone();
    let largura_em = |quadro: u32| medidas.iter().find(|(q, _)| *q == quadro).map(|(_, w)| *w).expect("quadro medido");
    let (antes, depois) = (largura_em(TROCA - 1), medidas.last().unwrap().1);
    assert!(depois > antes + 40.0, "o rótulo novo é mais largo: {antes} → {depois}");
    assert!(largura_em(TROCA + 1) < depois - 20.0, "a largura anda, não pula: {medidas:?}");
    let pico = medidas.iter().map(|(_, w)| *w).fold(f32::MIN, f32::max);
    assert!(pico > depois, "passa um fio do alvo (mola): pico {pico}, alvo {depois}");
    // Só ícone (janela estreita): direto, sem deslizar.
    h.state_mut().2 = 2;
    h.step();
    let compacto = h.state().1.last().unwrap().1;
    assert!(compacto < 50.0, "virou só ícone no mesmo quadro: {compacto}");
}
