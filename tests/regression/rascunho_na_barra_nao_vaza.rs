// Bug v0.2.2: a prévia "Rascunho · …" na barra lateral era desenhada sem limite de largura, invadindo o botão × (e a dica de salto com Ctrl) e vazando a borda do cartão.
use crate::desktop::Desktop;
use crate::desktop::estilo::largura;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

fn achatar(shapes: impl IntoIterator<Item = egui::Shape>) -> Vec<egui::Shape> {
    fn achata(shape: egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(v) => v.into_iter().for_each(|s| achata(s, out)),
            outra => out.push(outra),
        }
    }
    let mut out = Vec::new();
    shapes.into_iter().for_each(|s| achata(s, &mut out));
    out
}

fn verificar_rascunho(largura_barra: f32, ctrl: bool) {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app.t3.side.prefs.sidebar_width = largura_barra;
        app.current = None;
        app.composer = "https://github.com/T3Tools/t3code-repositorio-com-caminho-muito-longo/pull/12345".into();
        app
    });
    h.run_steps(4);
    if ctrl {
        h.input_mut().modifiers = egui::Modifiers::COMMAND;
        h.run_steps(2);
    }

    let descartar = h.get_by_label("Descartar rascunho").rect();
    let cartao_dir = h.get_by_label("Nova thread").rect().right();
    let formas = achatar(h.output().shapes.iter().map(|c| c.shape.clone()));
    let texto = formas
        .iter()
        .find_map(|s| match s {
            egui::Shape::Text(t) if t.galley.text().starts_with("Rascunho · ") => Some(t),
            _ => None,
        })
        .expect("texto do rascunho desenhado na barra lateral");

    let rect_texto = texto.visual_bounding_rect();
    assert_eq!(texto.galley.rows.len(), 1, "rascunho deve ficar em uma linha (largura={largura_barra}, ctrl={ctrl})");
    let ultimo_glifo = texto.galley.rows.first().and_then(|r| r.glyphs.last()).map(|g| g.chr);
    assert_eq!(
        ultimo_glifo,
        Some('…'),
        "URL longa deve ser cortada com reticências (largura={largura_barra}, ctrl={ctrl}, ultimo_glifo={ultimo_glifo:?})"
    );
    assert!(
        rect_texto.right() <= cartao_dir,
        "rascunho vazou a borda do cartão: texto.right={} > cartao.right={} (largura={largura_barra}, ctrl={ctrl})",
        rect_texto.right(),
        cartao_dir
    );
    assert!(
        rect_texto.right() <= descartar.left(),
        "rascunho invadiu o botão ×: texto.right={} > descartar.left={} (largura={largura_barra}, ctrl={ctrl})",
        rect_texto.right(),
        descartar.left()
    );
    if ctrl {
        // Com Ctrl apertado, o selo "1" (20 px) fica centralizado em close.left() - 16.0, então a borda esquerda é close.left() - 26.0.
        let limite_kbd = descartar.left() - 26.0;
        assert!(
            rect_texto.right() <= limite_kbd,
            "rascunho invadiu a dica de atalho '1': texto.right={} > kbd.left={} (largura={largura_barra})",
            rect_texto.right(),
            limite_kbd
        );
    }
}

#[test]
fn rascunho_longo_nao_vaza_na_largura_minima_nem_na_padrao() {
    for largura_barra in [largura::BARRA_LATERAL_MIN, largura::BARRA_LATERAL] {
        verificar_rascunho(largura_barra, false);
        verificar_rascunho(largura_barra, true);
    }
}
