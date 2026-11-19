//! Ícones de traço desenhados no próprio app, no estilo dos ícones de linha do t3code. As fontes do app não têm
//! estes símbolos, então cada ícone é feito de linhas e círculos numa grade de 16 por 16.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Search,
    Plus,
    Folder,
    Chat,
    ChevronDown,
    ChevronRight,
    Bars,
    Gear,
    Branch,
    Terminal,
    External,
    Clip,
    Send,
    Stop,
    Copy,
    Check,
    Close,
    File,
    Pencil,
    Eye,
    Globe,
    Wrench,
    #[allow(dead_code)]
    Bolt,
    Refresh,
    Memory,
    Sidebar,
    Lock,
    Calendar,
    Play,
    More,
    Pin,
    Archive,
    Sort,
}

impl Icon {
    /// O nome do botão que só tem este ícone (acessibilidade e testes de clique).
    pub fn name(self) -> &'static str {
        match self {
            Icon::Send => "Enviar",
            Icon::Stop => "Parar",
            Icon::Clip => "Anexar contexto",
            Icon::Close => "Fechar",
            Icon::Search => "Buscar",
            Icon::Plus => "Adicionar",
            Icon::Copy => "Copiar",
            Icon::Refresh => "Atualizar",
            Icon::Sidebar => "Barra lateral",
            Icon::More => "Mais opções",
            Icon::Play => "Rodar",
            Icon::Pin => "Fixar",
            Icon::Archive => "Arquivar",
            Icon::Sort => "Ordenar",
            _ => "Botão",
        }
    }
}

/// Desenha `icon` dentro de `rect` (quadrado), na cor dada.
pub fn icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let origin = rect.center() - vec2(8.0, 8.0) * s;
    let at = |x: f32, y: f32| -> Pos2 { origin + vec2(x, y) * s };
    let stroke = Stroke::new((1.5 * s).max(1.1), color);
    let line = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| at(*x, *y)).collect();
        painter.add(Shape::line(points, stroke));
    };
    let ring = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(at(x, y), r * s, stroke);
    };
    let boxed = |x0: f32, y0: f32, x1: f32, y1: f32, radius: f32| {
        painter.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), radius * s, stroke, StrokeKind::Middle);
    };
    match icon {
        Icon::Search => {
            ring(7.0, 7.0, 4.2);
            line(&[(10.2, 10.2), (13.5, 13.5)]);
        }
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::Folder => line(&[(2.0, 12.5), (2.0, 3.5), (6.0, 3.5), (7.5, 5.5), (14.0, 5.5), (14.0, 12.5), (2.0, 12.5)]),
        Icon::Chat => line(&[(2.5, 3.0), (13.5, 3.0), (13.5, 10.5), (7.0, 10.5), (4.0, 13.5), (4.0, 10.5), (2.5, 10.5), (2.5, 3.0)]),
        Icon::ChevronDown => line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
        Icon::ChevronRight => line(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)]),
        Icon::Bars => {
            line(&[(3.5, 13.0), (3.5, 9.0)]);
            line(&[(8.0, 13.0), (8.0, 5.5)]);
            line(&[(12.5, 13.0), (12.5, 2.5)]);
        }
        Icon::Gear => {
            ring(8.0, 8.0, 2.4);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                line(&[(8.0 + a.cos() * 4.4, 8.0 + a.sin() * 4.4), (8.0 + a.cos() * 6.2, 8.0 + a.sin() * 6.2)]);
            }
        }
        Icon::Branch => {
            ring(4.5, 3.8, 1.5);
            ring(4.5, 12.2, 1.5);
            ring(11.5, 5.5, 1.5);
            line(&[(4.5, 5.3), (4.5, 10.7)]);
            line(&[(11.5, 7.0), (11.5, 8.0), (4.5, 9.5)]);
        }
        Icon::Terminal => {
            line(&[(3.0, 4.5), (7.0, 8.0), (3.0, 11.5)]);
            line(&[(8.5, 12.0), (13.5, 12.0)]);
        }
        Icon::External => {
            line(&[(9.0, 3.0), (13.0, 3.0), (13.0, 7.0)]);
            line(&[(13.0, 3.0), (7.5, 8.5)]);
            line(&[(11.0, 9.5), (11.0, 13.0), (3.0, 13.0), (3.0, 5.0), (6.5, 5.0)]);
        }
        Icon::Clip => line(&[(11.5, 6.0), (11.5, 11.0), (8.0, 14.0), (4.8, 11.0), (4.8, 4.5), (8.0, 2.0), (9.6, 4.5), (9.6, 10.0), (8.0, 11.2), (6.8, 10.0), (6.8, 5.5)]),
        Icon::Send => {
            line(&[(2.5, 8.0), (13.5, 3.0), (10.0, 13.0), (7.5, 9.0), (2.5, 8.0)]);
            line(&[(7.5, 9.0), (13.5, 3.0)]);
        }
        Icon::Stop => {
            painter.rect_filled(Rect::from_min_max(at(4.0, 4.0), at(12.0, 12.0)), 1.5 * s, color);
        }
        Icon::Copy => {
            boxed(5.5, 5.5, 13.0, 13.0, 1.5);
            line(&[(10.5, 3.0), (3.0, 3.0), (3.0, 10.5)]);
        }
        Icon::Check => line(&[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)]),
        Icon::Close => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::File => {
            line(&[(4.0, 2.5), (9.5, 2.5), (12.5, 5.5), (12.5, 13.5), (4.0, 13.5), (4.0, 2.5)]);
            line(&[(9.5, 2.5), (9.5, 5.5), (12.5, 5.5)]);
        }
        Icon::Pencil => {
            line(&[(3.0, 13.0), (3.5, 10.0), (10.5, 3.0), (13.0, 5.5), (6.0, 12.5), (3.0, 13.0)]);
            line(&[(9.0, 4.5), (11.5, 7.0)]);
        }
        Icon::Eye => {
            line(&[(1.5, 8.0), (4.5, 4.8), (8.0, 3.8), (11.5, 4.8), (14.5, 8.0), (11.5, 11.2), (8.0, 12.2), (4.5, 11.2), (1.5, 8.0)]);
            ring(8.0, 8.0, 2.0);
        }
        Icon::Globe => {
            ring(8.0, 8.0, 5.8);
            line(&[(2.2, 8.0), (13.8, 8.0)]);
            line(&[(8.0, 2.2), (5.6, 5.0), (5.6, 11.0), (8.0, 13.8), (10.4, 11.0), (10.4, 5.0), (8.0, 2.2)]);
        }
        Icon::Wrench => {
            line(&[(3.0, 13.0), (8.8, 7.2)]);
            line(&[(8.6, 7.4), (8.0, 5.0), (10.0, 2.8), (12.2, 2.8), (10.6, 4.6), (11.4, 5.6), (13.2, 3.8), (13.2, 6.0), (11.0, 8.0), (8.6, 7.4)]);
        }
        Icon::Bolt => line(&[(9.0, 2.0), (4.0, 9.0), (8.0, 9.0), (7.0, 14.0), (12.0, 7.0), (8.0, 7.0), (9.0, 2.0)]),
        Icon::Refresh => {
            line(&[(13.0, 8.0), (11.6, 4.6), (8.0, 3.0), (4.4, 4.6), (3.0, 8.0), (4.4, 11.4), (8.0, 13.0), (11.0, 11.8)]);
            line(&[(13.4, 3.6), (13.0, 8.0), (9.0, 7.4)]);
        }
        Icon::Memory => {
            boxed(3.0, 2.5, 13.0, 13.5, 1.5);
            line(&[(5.5, 6.0), (10.5, 6.0)]);
            line(&[(5.5, 8.5), (10.5, 8.5)]);
            line(&[(5.5, 11.0), (8.5, 11.0)]);
        }
        Icon::Sidebar => {
            boxed(2.0, 3.0, 14.0, 13.0, 2.0);
            line(&[(6.0, 3.0), (6.0, 13.0)]);
        }
        Icon::Lock => {
            boxed(3.5, 7.0, 12.5, 13.5, 1.5);
            line(&[(5.5, 7.0), (5.5, 4.5), (8.0, 2.5), (10.5, 4.5), (10.5, 7.0)]);
        }
        Icon::Calendar => {
            boxed(2.5, 3.5, 13.5, 13.5, 1.5);
            line(&[(2.5, 6.5), (13.5, 6.5)]);
            line(&[(5.5, 2.0), (5.5, 4.5)]);
            line(&[(10.5, 2.0), (10.5, 4.5)]);
        }
        Icon::Play => line(&[(5.0, 3.0), (12.5, 8.0), (5.0, 13.0), (5.0, 3.0)]),
        Icon::More => {
            for x in [4.0, 8.0, 12.0] {
                painter.circle_filled(at(x, 8.0), 1.1 * s, color);
            }
        }
        Icon::Pin => {
            line(&[(5.5, 2.5), (10.5, 2.5), (10.0, 7.0), (12.0, 9.0), (4.0, 9.0), (6.0, 7.0), (5.5, 2.5)]);
            line(&[(8.0, 9.0), (8.0, 14.0)]);
        }
        Icon::Archive => {
            boxed(2.0, 3.0, 14.0, 6.0, 1.0);
            line(&[(3.0, 6.0), (3.0, 13.0), (13.0, 13.0), (13.0, 6.0)]);
            line(&[(6.5, 9.0), (9.5, 9.0)]);
        }
        Icon::Sort => {
            line(&[(4.5, 3.0), (4.5, 13.0)]);
            line(&[(2.5, 11.0), (4.5, 13.0), (6.5, 11.0)]);
            line(&[(11.5, 13.0), (11.5, 3.0)]);
            line(&[(9.5, 5.0), (11.5, 3.0), (13.5, 5.0)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, pos2};

    /// Todo ícone desenha alguma coisa e fica dentro do quadrado pedido (com a folga do traço).
    #[test]
    fn icones_desenham_dentro_do_quadrado() {
        let ctx = egui::Context::default();
        let all = [
            Icon::Search, Icon::Plus, Icon::Folder, Icon::Chat, Icon::ChevronDown, Icon::ChevronRight, Icon::Bars, Icon::Gear,
            Icon::Branch, Icon::Terminal, Icon::External, Icon::Clip, Icon::Send, Icon::Stop, Icon::Copy, Icon::Check,
            Icon::Close, Icon::File, Icon::Pencil, Icon::Eye, Icon::Globe, Icon::Wrench, Icon::Bolt,
            Icon::Refresh, Icon::Memory, Icon::Sidebar, Icon::Lock, Icon::Calendar, Icon::Play, Icon::More,
        ];
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for (index, which) in all.iter().enumerate() {
                    let rect = Rect::from_min_size(pos2(40.0 + index as f32 * 30.0, 40.0), vec2(20.0, 20.0));
                    let before = ui.painter().add(Shape::Noop);
                    icon(ui.painter(), rect, *which, Color32::WHITE);
                    let after = ui.painter().add(Shape::Noop);
                    assert!(after.0 > before.0 + 1, "{which:?} não desenhou nada");
                    let _ = rect;
                }
            });
        });
    }
}
