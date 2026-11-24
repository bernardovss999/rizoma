// A barra de limite listra a parte que volta no reinício, com listras de 1 px em ladrilho de 7 px inteiros (T3 #30407).
use crate::desktop::listras_recarga::{fracao, tracos, PERIODO};
use crate::t3::limits::Window;
use eframe::egui::{self, pos2, vec2, Rect, Shape};

#[test]
fn tracos_ficam_na_grade_de_7_px_em_qualquer_posicao() {
    for x0 in [0.0_f32, 3.3, 10.7, 123.45] {
        let rect = Rect::from_min_size(pos2(x0, 25.6), vec2(173.9, 8.0));
        let t = tracos(rect);
        assert!(t.len() >= (rect.width() / PERIODO) as usize, "cobre a barra: {}", t.len());
        for par in t.windows(2) {
            let (a, b) = (par[0][0], par[1][0]);
            assert!((b.x - a.x - PERIODO).abs() < 1e-3, "espaçamento igual");
            assert_eq!(a.y, rect.bottom());
        }
        for [pe, topo] in &t {
            // A soma x + y é múltiplo inteiro de 7: a mesma fase do ladrilho em qualquer lugar da tela.
            let s = pe.x + pe.y;
            assert!((s / PERIODO - (s / PERIODO).round()).abs() < 1e-3, "{s}");
            assert!(((topo.x + topo.y) - s).abs() < 1e-3, "diagonal de 135°");
        }
    }
    assert!(tracos(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 8.0))).is_empty());
}

#[test]
fn faixa_so_com_reinicio_e_uso() {
    assert_eq!(fracao(40.0, 40.0, false), 0.0);
    assert_eq!(fracao(0.0, 10.0, true), 0.0);
    assert_eq!(fracao(40.0, 25.0, true), 0.25);
    assert_eq!(fracao(40.0, 90.0, true), 0.40);
}

fn listras_desenhadas(resets_at: Option<i64>) -> Vec<(f32, Rect)> {
    let ctx = egui::Context::default();
    crate::desktop::install_fonts(&ctx);
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.allocate_ui(vec2(300.0, 100.0), |ui| {
                let w = Window { id: "five_hour".into(), label: "5 horas".into(), used: 60.0, resets_at, minutes: Some(300) };
                crate::desktop::extras::limit_row(ui, &w, 0, crate::tema::c_sucesso());
            });
        });
    });
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::LineSegment { points, stroke } if stroke.width == 1.0 && (points[1].x - points[0].x) > 0.0 && (points[0].y - points[1].y) > 0.0 => Some((points[0].x + points[0].y, c.clip_rect)),
            _ => None,
        })
        .collect()
}

#[test]
fn barra_com_reinicio_desenha_listras_iguais_recortadas_no_usado() {
    let listras = listras_desenhadas(Some(10_000));
    assert!(listras.len() >= 20, "listras na parte usada: {}", listras.len());
    let recorte = listras[0].1;
    assert!(listras.iter().all(|(_, r)| *r == recorte), "todas recortadas na mesma faixa");
    assert!((recorte.height() - 8.0).abs() < 0.5, "a altura da barra: {recorte:?}");
    for par in listras.windows(2) {
        assert!((par[1].0 - par[0].0 - PERIODO).abs() < 1e-3, "mesmo período: {} → {}", par[0].0, par[1].0);
    }
    assert!(listras_desenhadas(None).is_empty(), "sem reinício conhecido, sem listras");
}
