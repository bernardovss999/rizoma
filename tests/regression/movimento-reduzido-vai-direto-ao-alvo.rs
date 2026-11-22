//! Motor de movimento (v0.1.6): com movimento reduzido (Configurações › Aparência › "Reduzir movimento",
//! `RIZOMA_SEM_ANIMACAO` ou o Windows pedindo menos movimento), tudo vai direto ao alvo e nada pede quadro: animador,
//! mola, virada de página, brilho, respiração e rolagem (a roda volta a ser a do egui).

use super::animador_converge_e_para_de_repintar::quadro;
use super::*;
use eframe::egui::{self, Event, Id, MouseWheelUnit, RawInput, Rect, ScrollArea, pos2, vec2};
use std::time::Duration;

#[test]
fn com_movimento_reduzido_tudo_vai_direto_ao_alvo_sem_pedir_quadro() {
    let ctx = egui::Context::default();
    let (a, b) = (Id::new("reduzido-a"), Id::new("reduzido-b"));
    quadro(&ctx, 0.0, false, |c| animar(c, a, 0.0, 0.4, Curva::Mola) + animar_mola(c, b, 0.0, 12.0, 0.5));
    let (v, pedido) = quadro(&ctx, 0.016, false, |c| animar(c, a, 80.0, 0.4, Curva::Mola));
    assert_eq!(v, 80.0, "transição direto ao alvo");
    assert_ne!(pedido, Duration::ZERO, "sem pedir quadro");
    let (v, pedido) = quadro(&ctx, 0.032, false, |c| animar_mola(c, b, -3.0, 12.0, 0.5));
    assert_eq!(v, -3.0, "mola direto ao alvo");
    assert_ne!(pedido, Duration::ZERO);
    let (dx, pedido) = quadro(&ctx, 0.048, false, |c| {
        virar(c, 1, 7);
        let f = folha(c);
        assert_eq!(f, Folha::ASSENTADA, "a folha já está assentada");
        f.dx
    });
    assert_eq!(dx, 0.0);
    assert_ne!(pedido, Duration::ZERO, "virar a página sem animação não pede quadro");
    let (brilho, pedido) = quadro(&ctx, 0.064, false, |c| brilho_vivo(c, 1.2, 0.55) + respiro(c, Id::new("respiro"), 1.0, true));
    assert_eq!(brilho, 1.0, "rótulo vivo aceso e parado, pílula sem respirar");
    assert_ne!(pedido, Duration::ZERO);
}

#[test]
fn com_movimento_reduzido_a_roda_salta_como_o_egui() {
    let ctx = egui::Context::default();
    let tela = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
    let mut desenhos = Vec::new();
    for n in 0..40 {
        let t = n as f64 / 60.0;
        let mut eventos = vec![Event::PointerMoved(pos2(200.0, 150.0))];
        if n == 3 {
            eventos.push(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -400.0), modifiers: Default::default() });
        }
        let mut desenhado = 0.0;
        let _ = ctx.run(RawInput { time: Some(t), screen_rect: Some(tela), predicted_dt: 1.0 / 60.0, events: eventos, ..Default::default() }, |ctx| {
            crate::motion::store(ctx, crate::motion::Motion { on: false, now: t, ..Default::default() });
            egui::CentralPanel::default().show(ctx, |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).suave(ui, "teste-reduzido").show_viewport(ui, |ui, viewport| {
                    desenhado = viewport.min.y;
                    for i in 0..600 {
                        ui.label(format!("linha {i}"));
                    }
                });
            });
        });
        desenhos.push(desenhado);
    }
    // A roda do egui (com a suavização curta dele, ~0,1 s) chega aos 400 px em poucos quadros; o deslize longo do Lenis
    // (que levaria mais de 1 s) não entra.
    let chegou = desenhos.iter().position(|y| (*y - 400.0).abs() < 1.0).expect("chegou aos 400 px");
    assert!(chegou <= 3 + 30, "a roda com movimento reduzido demorou {chegou} quadros (o deslize levaria ~70)");
}

#[test]
fn preferencia_junta_variavel_sistema_e_chave_e_acerta_o_tempo_do_egui() {
    assert!(!Preferencia::default().reduzido());
    assert!(Preferencia { usuario: true, ..Default::default() }.reduzido(), "a chave Reduzir movimento");
    assert!(Preferencia { sistema: true, ..Default::default() }.reduzido(), "o Windows pedindo menos movimento");
    assert!(Preferencia { sem_animacao: true, ..Default::default() }.reduzido(), "RIZOMA_SEM_ANIMACAO");
    let ctx = egui::Context::default();
    assert!(preferencia(&ctx, true, false));
    assert!((ctx.style().animation_time - 0.2).abs() < 1e-6, "menus e recolhíveis do egui no ritmo de 0,2 s");
    assert!(!preferencia(&ctx, true, true), "a chave desliga o movimento");
    assert_eq!(ctx.style().animation_time, 0.0, "e as animações do egui também");
    assert!(!preferencia(&ctx, false, false), "sem animação no app, nada mexe");
    assert!(preferencia(&ctx, true, false) && ctx.style().animation_time > 0.0, "religar volta tudo");
}

#[test]
fn chave_reduzir_movimento_comeca_desligada_e_sobrevive_a_fechar_e_abrir() {
    assert!(!crate::padroes::Padroes::default().reduzir_movimento);
    let antigo: crate::padroes::Padroes = serde_json::from_str(r#"{"theme":"dark","abertura":true}"#).unwrap();
    assert!(!antigo.reduzir_movimento, "arquivo antigo sem o campo: movimento ligado");
    let ligado: crate::padroes::Padroes = serde_json::from_str(r#"{"reduzir_movimento":true}"#).unwrap();
    assert!(ligado.normalized().reduzir_movimento, "a escolha fica gravada");
}
