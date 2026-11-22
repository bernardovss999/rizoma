//! Animações do Rizoma Desktop: curvas, cor intermediária e o estado de movimento de cada quadro.
//!
//! O movimento pode ser desligado com a variável `RIZOMA_SEM_ANIMACAO`. Com a janela fora de foco, os
//! movimentos contínuos (onda, pulso, paisagem) param, para não gastar CPU em segundo plano.

use eframe::egui::{Color32, Context, Id};

pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// `cubic-bezier(x1, y1, x2, y2)` do CSS, resolvida por Newton com reserva por bisseção.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    let bez = |a: f32, b: f32, s: f32| 3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s * s * (1.0 - s) + s.powi(3);
    let dbez = |a: f32, b: f32, s: f32| 3.0 * a * (1.0 - s).powi(2) + 6.0 * (b - a) * s * (1.0 - s) + 3.0 * (1.0 - b) * s * s;
    let mut s = x;
    for _ in 0..8 {
        let err = bez(x1, x2, s) - x;
        let d = dbez(x1, x2, s);
        if err.abs() < 1e-5 || d.abs() < 1e-6 {
            break;
        }
        s = (s - err / d).clamp(0.0, 1.0);
    }
    if (bez(x1, x2, s) - x).abs() > 1e-3 {
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..30 {
            s = (lo + hi) / 2.0;
            if bez(x1, x2, s) < x { lo = s } else { hi = s }
        }
    }
    bez(y1, y2, s)
}

/// A curva das gavetas e painéis do t3code (`--ease-drawer: cubic-bezier(0.32, 0.72, 0, 1)`): sai rápido e assenta
/// devagar, sem passar do alvo.
pub fn ease_drawer(t: f32) -> f32 {
    cubic_bezier(0.32, 0.72, 0.0, 1.0, t)
}

/// Passa um pouco do alvo e volta: usado no selo de “enviado”.
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (c1, c3) = (1.70158_f32, 2.70158_f32);
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Fração de uma animação de `seconds` que começou em `since`.
pub fn progress(now: f64, since: f64, seconds: f32) -> f32 {
    if seconds <= 0.0 {
        return 1.0;
    }
    (((now - since) as f32) / seconds).clamp(0.0, 1.0)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

/// O estado de movimento do quadro atual, lido pelas funções de desenho.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Animações ligadas.
    pub on: bool,
    /// Movimentos contínuos ligados (animações ligadas e janela em foco).
    pub ambient: bool,
    pub now: f64,
    /// Entrada da página atual, de 0 a 1.
    pub enter: f32,
    /// Relógio dos movimentos contínuos, em segundos. Fica parado quando `ambient` é falso.
    pub phase: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            on: false,
            ambient: false,
            now: 0.0,
            enter: 1.0,
            phase: 0.0,
        }
    }
}

/// Onde o `Motion` do quadro fica guardado (o motor de movimento lê junto com o próprio estado, num acesso só).
pub(crate) fn key() -> Id {
    Id::new("rizoma-motion")
}

pub fn store(ctx: &Context, motion: Motion) {
    ctx.data_mut(|data| data.insert_temp(key(), motion));
}

pub fn get(ctx: &Context) -> Motion {
    ctx.data(|data| data.get_temp(key())).unwrap_or_default()
}

/// Transição suave de 0 a 1 para hover e seleção. Sem animações, muda na hora.
pub fn toggle(ctx: &Context, id: Id, value: bool, seconds: f32) -> f32 {
    let seconds = if get(ctx).on { seconds } else { 0.0 };
    ctx.animate_bool_with_time(id, value, seconds)
}

/// O hover do quadro anterior: o botão precisa da cor antes de saber se o ponteiro está sobre ele.
pub fn hovered_before(ctx: &Context, id: Id) -> bool {
    ctx.data(|data| data.get_temp::<bool>(id.with("hover-before")))
        .unwrap_or(false)
}

pub fn remember_hover(ctx: &Context, id: Id, hovered: bool) {
    ctx.data_mut(|data| data.insert_temp(id.with("hover-before"), hovered));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curvas_comecam_em_zero_e_terminam_em_um() {
        for ease in [ease_out_cubic, ease_out_back] {
            assert!(ease(0.0).abs() < 1e-5);
            assert!((ease(1.0) - 1.0).abs() < 1e-5);
            assert!((ease(-3.0)).abs() < 1e-5, "valores abaixo de 0 ficam em 0");
            assert!((ease(9.0) - 1.0).abs() < 1e-5, "valores acima de 1 ficam em 1");
        }
        assert!(ease_out_cubic(0.5) > 0.5, "desacelera no fim");
        assert!((0.0..1.2).contains(&ease_out_back(0.7)) && ease_out_back(0.7) > 1.0, "passa do alvo");
    }

    #[test]
    fn curva_da_gaveta_do_t3code() {
        assert!(ease_drawer(0.0).abs() < 1e-4);
        assert!((ease_drawer(1.0) - 1.0).abs() < 1e-4);
        assert!(ease_drawer(0.25) > 0.5, "sai rápido: {}", ease_drawer(0.25));
        let mut last = 0.0;
        for i in 1..=20 {
            let v = ease_drawer(i as f32 / 20.0);
            assert!(v >= last - 1e-4 && v <= 1.0 + 1e-4, "sobe sem passar do alvo");
            last = v;
        }
        // linear de verdade continua linear
        assert!((cubic_bezier(1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 0.4) - 0.4).abs() < 1e-3);
    }

    #[test]
    fn progresso_e_limitado_e_sem_duracao_termina_na_hora() {
        assert_eq!(progress(10.0, 10.0, 0.5), 0.0);
        assert!((progress(10.25, 10.0, 0.5) - 0.5).abs() < 1e-5);
        assert_eq!(progress(99.0, 10.0, 0.5), 1.0);
        assert_eq!(progress(5.0, 10.0, 0.5), 0.0);
        assert_eq!(progress(10.0, 10.0, 0.0), 1.0);
    }

    #[test]
    fn mistura_de_cores_respeita_as_pontas() {
        let (a, b) = (Color32::from_rgb(0, 100, 200), Color32::from_rgb(200, 100, 0));
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        assert_eq!(mix(a, b, 0.5), Color32::from_rgb(100, 100, 100));
        assert_eq!(mix(a, b, 7.0), b);
    }
}
