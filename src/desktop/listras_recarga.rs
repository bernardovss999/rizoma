//! A faixa listrada de recarga na barra de limite de uso (`UsageLimitsPooled.tsx`, T3 #30407).
//!
//! O T3 listra a parte da barra que volta no próximo reinício. Com o gradiente a 45° solto, o período era 5√2 px e
//! algumas listras saíam mais finas na rasterização; a correção pôs a listra num ladrilho de 7 × 7 px inteiros. Aqui
//! as listras são traços de 1 px na diagonal `/`, com os pontos de partida numa grade de 7 px alinhada ao pixel da
//! tela: todas têm a mesma largura e o mesmo espaçamento, em qualquer posição e largura da barra.

use eframe::egui::{self, pos2, Color32, Pos2, Rect, Stroke};

/// O lado do ladrilho (px), como o `backgroundSize: "7px 7px"` do T3.
pub(in crate::desktop) const PERIODO: f32 = 7.0;

/// Os traços que listram `rect`: retas `x + y = k·7` (a diagonal de 135° do T3), com `k` inteiro na grade da tela.
/// Cada traço vai do pé ao topo do retângulo; o recorte fica com quem desenha.
pub(in crate::desktop) fn tracos(rect: Rect) -> Vec<[Pos2; 2]> {
    if !(rect.width() > 0.0 && rect.height() > 0.0) {
        return Vec::new();
    }
    let primeiro = ((rect.left() + rect.top()) / PERIODO).floor() as i64;
    let ultimo = ((rect.right() + rect.bottom()) / PERIODO).ceil() as i64;
    (primeiro..=ultimo)
        .map(|k| {
            let s = k as f32 * PERIODO;
            [pos2(s - rect.bottom(), rect.bottom()), pos2(s - rect.top(), rect.top())]
        })
        .collect()
}

/// A largura da faixa: o que falta da barra, até o quanto volta na recarga (`min(100 − restante, recarga)`), e só
/// com reinício conhecido.
pub(in crate::desktop) fn fracao(usado: f64, recarga: f64, tem_reinicio: bool) -> f32 {
    if !tem_reinicio || usado <= 0.0 || recarga <= 0.0 {
        return 0.0;
    }
    (usado.min(recarga).clamp(0.0, 100.0) / 100.0) as f32
}

/// Desenha as listras em `rect`, recortadas nele.
pub(in crate::desktop) fn desenhar(painter: &egui::Painter, rect: Rect, cor: Color32) {
    let recortado = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    for [a, b] in tracos(rect) {
        recortado.line_segment([a, b], Stroke::new(1.0_f32, cor));
    }
}
