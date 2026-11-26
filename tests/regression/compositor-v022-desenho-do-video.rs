//! v0.2.2: o compositor tem de seguir o vídeo (q_017–023): placeholder "Peça qualquer coisa aos seus agentes…",
//! chip do agente com logo e seta, chip ligado branco, enviar em círculo branco e microfone em botão redondo escuro.

use super::*;

fn formas(f: impl FnOnce(&mut Ui)) -> Vec<egui::Shape> {
    fn achata(shape: egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(v) => v.into_iter().for_each(|s| achata(s, out)),
            outra => out.push(outra),
        }
    }
    let ctx = egui::Context::default();
    let mut f = Some(f);
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), ..Default::default() };
    // As fontes do app (a família `medio` dos chips) entram numa passada antes do desenho.
    crate::desktop::install_fonts(&ctx);
    let _ = ctx.run(raw.clone(), |_| {});
    let saida = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(f) = f.take() {
                f(ui);
            }
        });
    });
    let mut out = Vec::new();
    for clipped in saida.shapes {
        achata(clipped.shape, &mut out);
    }
    out
}

#[test]
fn compositor_v022_placeholder_e_o_do_video() {
    assert_eq!(dica_do_compositor(None, true), "Peça qualquer coisa aos seus agentes…");
    assert!(dica_do_compositor(Some("Claude Code"), true).starts_with("Claude Code está trabalhando"));
}

#[test]
fn compositor_v022_chip_do_agente_tem_logo_nome_e_seta() {
    // 6 + logo 22 + 8 + nome + 6 + seta 13 + 10 (a conta do `visual::chip_agente`): a seta voltou (o vídeo tem chevron).
    assert_eq!(largura_chip_do_agente(80.0, false), 6.0 + 22.0 + 8.0 + 80.0 + 6.0 + 13.0 + 10.0);
    assert!(largura_chip_do_agente(80.0, true) < 40.0);
}

#[test]
fn compositor_v022_enviar_e_circulo_branco_com_icone_preto() {
    let formas = formas(|ui| {
        botao_redondo(ui, Icon::ArrowUp, REDONDO, true, false, true);
    });
    assert!(
        formas.iter().any(|s| matches!(s, egui::Shape::Circle(c) if c.fill == crate::desktop::visual::cores().principal && (c.radius - REDONDO / 2.0).abs() < 0.6)),
        "o enviar é um círculo cheio na cor principal (branco no escuro)"
    );
}

#[test]
fn compositor_v022_microfone_e_redondo_escuro_com_contorno() {
    let formas = formas(|ui| {
        botao_redondo(ui, Icon::Mic, REDONDO, false, false, true);
    });
    assert!(formas.iter().any(|s| matches!(s, egui::Shape::Circle(c) if c.fill == c_elevado())), "fundo elevado");
    assert!(formas.iter().any(|s| matches!(s, egui::Shape::Circle(c) if c.stroke.width > 0.0)), "contorno fino");
}

#[test]
fn compositor_v022_chip_ligado_e_pilula_branca() {
    let formas = formas(|ui| {
        // O primeiro quadro já nasce ligado (a animação parte do valor pedido).
        chip_varias(ui, "Várias IAs · 3", true);
    });
    assert!(
        formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == crate::desktop::visual::cores().principal && (r.rect.height() - CHIP_ALTURA).abs() < 1.0)),
        "o chip ligado é a pílula branca do vídeo"
    );
}
