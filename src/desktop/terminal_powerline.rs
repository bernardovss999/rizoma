//! Separadores Powerline (U+E0B0 a U+E0BF) desenhados a partir das bordas da própria célula, como o Ghostty: as fontes
//! encolhem ou recuam esses glifos de uso privado e deixam fresta onde deviam encostar na célula vizinha (T3 #24888).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/terminal/ghostty/renderer.ts`
//! (`POWERLINE_SHAPES`, `drawPowerlineShape`).

use eframe::egui::{self, pos2, Color32, Pos2, Rect, Shape, Stroke};

/// Espessura do traço dos separadores finos (`POWERLINE_LINE_WIDTH`).
const LARGURA_DO_TRACO: f32 = 1.0;
/// Pontos do meio arco: suaves o bastante na altura de uma linha de terminal.
const PASSOS_DO_ARCO: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::desktop) enum Forma {
    /// Polígono cheio, em frações da célula (0..1).
    Cheia(&'static [(f32, f32)]),
    /// Linha aberta, em frações da célula.
    Traco(&'static [(f32, f32)]),
    /// Meia elipse com a borda reta à esquerda (`plano_a_esquerda`) ou à direita.
    Arco { plano_a_esquerda: bool, cheio: bool },
}

/// `POWERLINE_SHAPES`: a forma do glifo, ou `None` se não é separador Powerline.
pub(in crate::desktop) fn forma(texto: &str) -> Option<Forma> {
    use Forma::*;
    let mut chars = texto.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(match c {
        '\u{e0b0}' => Cheia(&[(0.0, 0.0), (1.0, 0.5), (0.0, 1.0)]),
        '\u{e0b1}' => Traco(&[(0.0, 0.0), (1.0, 0.5), (0.0, 1.0)]),
        '\u{e0b2}' => Cheia(&[(1.0, 0.0), (0.0, 0.5), (1.0, 1.0)]),
        '\u{e0b3}' => Traco(&[(1.0, 0.0), (0.0, 0.5), (1.0, 1.0)]),
        '\u{e0b4}' => Arco { plano_a_esquerda: true, cheio: true },
        '\u{e0b5}' => Arco { plano_a_esquerda: true, cheio: false },
        '\u{e0b6}' => Arco { plano_a_esquerda: false, cheio: true },
        '\u{e0b7}' => Arco { plano_a_esquerda: false, cheio: false },
        '\u{e0b8}' => Cheia(&[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        '\u{e0b9}' => Traco(&[(0.0, 0.0), (1.0, 1.0)]),
        '\u{e0ba}' => Cheia(&[(1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        '\u{e0bb}' => Traco(&[(1.0, 0.0), (0.0, 1.0)]),
        '\u{e0bc}' => Cheia(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]),
        '\u{e0bd}' => Traco(&[(1.0, 0.0), (0.0, 1.0)]),
        '\u{e0be}' => Cheia(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]),
        '\u{e0bf}' => Traco(&[(0.0, 0.0), (1.0, 1.0)]),
        _ => return None,
    })
}

fn ponto(celula: Rect, (x, y): (f32, f32)) -> Pos2 {
    pos2(celula.left() + x * celula.width(), celula.top() + y * celula.height())
}

/// `drawPowerlineShape`: as formas que cobrem a célula. O arco cheio passa um pouco da borda reta (`emenda`) para o
/// antisserrilhado não deixar um fio entre ele e o segmento que fecha.
pub(in crate::desktop) fn formas(celula: Rect, forma: Forma, cor: Color32, emenda: f32) -> Vec<Shape> {
    match forma {
        Forma::Cheia(pontos) => vec![Shape::convex_polygon(pontos.iter().map(|p| ponto(celula, *p)).collect(), cor, Stroke::NONE)],
        Forma::Traco(pontos) => vec![Shape::line(pontos.iter().map(|p| ponto(celula, *p)).collect(), Stroke::new(LARGURA_DO_TRACO, cor))],
        Forma::Arco { plano_a_esquerda, cheio } => {
            let recuo = if cheio { 0.0 } else { LARGURA_DO_TRACO / 2.0 };
            let base = if plano_a_esquerda { celula.left() } else { celula.right() };
            let raio_x = celula.width() - recuo;
            let raio_y = celula.height() / 2.0 - recuo;
            let meio = celula.center().y;
            let lado = if plano_a_esquerda { 1.0 } else { -1.0 };
            let pontos: Vec<Pos2> = (0..=PASSOS_DO_ARCO)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / PASSOS_DO_ARCO as f32;
                    pos2(base + lado * raio_x * a.cos(), meio + raio_y * a.sin())
                })
                .collect();
            if !cheio {
                return vec![Shape::line(pontos, Stroke::new(LARGURA_DO_TRACO, cor))];
            }
            let faixa = if plano_a_esquerda {
                Rect::from_min_max(pos2(base - emenda, celula.top()), pos2(base, celula.bottom()))
            } else {
                Rect::from_min_max(pos2(base, celula.top()), pos2(base + emenda, celula.bottom()))
            };
            vec![Shape::convex_polygon(pontos, cor, Stroke::NONE), Shape::rect_filled(faixa, 0.0, cor)]
        }
    }
}

/// Pinta o separador se `texto` é um; devolve `false` para o texto seguir pelo caminho normal.
pub(in crate::desktop) fn pintar(painter: &egui::Painter, celula: Rect, texto: &str, cor: Color32) -> bool {
    let Some(f) = forma(texto) else { return false };
    painter.with_clip_rect(celula.expand(1.0)).extend(formas(celula, f, cor, 1.0));
    true
}
