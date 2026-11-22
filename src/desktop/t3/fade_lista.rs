//! Cabeçalho com fade no topo da lista e rodapé que cresce com o compositor
//! (`MessagesTimeline`: máscara `topbar-scroll-fade` e `composerInset`).

use super::*;

pub(in crate::desktop) const ALTURA_CABECALHO: f32 = 24.0;
pub(in crate::desktop) fn id_altura() -> egui::Id {
    egui::Id::new("t3-altura-do-compositor")
}

/// Folga mínima de 12 px, mais o que o compositor passar de uma linha (88 px), até 120 px.
/// O painel de baixo já reserva a altura inteira; este extra acompanha o crescimento.
pub(in crate::desktop) fn espaco_rodape(altura_compositor: f32) -> f32 {
    const BASE: f32 = 88.0;
    const FOLGA: f32 = 12.0;
    const TETO: f32 = 120.0;
    FOLGA + (altura_compositor - BASE).max(0.0).min(TETO)
}

pub(in crate::desktop) fn pintar_topo(ui: &Ui) {
    let clip = ui.clip_rect();
    let papel = c_paper();
    const FAIXAS: usize = 8;
    let faixa = ALTURA_CABECALHO / FAIXAS as f32;
    for i in 0..FAIXAS {
        let t = 1.0 - i as f32 / (FAIXAS as f32 - 1.0);
        let y = clip.top() + i as f32 * faixa;
        let rect = Rect::from_min_size(pos2(clip.left(), y), vec2(clip.width(), faixa + 0.6));
        ui.painter().rect_filled(rect, 0.0, papel.gamma_multiply(t * t));
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/fade-e-rodape-do-compositor.rs"]
mod fade_e_rodape;
