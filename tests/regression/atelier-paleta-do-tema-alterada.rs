//! Regressão v0.1.6: o quadro comum não pode trazer cor própria nem mexer na paleta gravada em `tema.rs`; papel, grão,
//! título, legenda do capítulo, pílula e faixa saem dos papéis do tema, sem roxo-rosa nem o azul royal do vídeo.

use super::testes::*;
use super::*;
use crate::tema::{CLARA, ESCURA, Paleta, papeis};

#[test]
fn regressao_v016_paleta_do_tema_intacta() {
    let rgb = Color32::from_rgb;
    // As duas paletas valor por valor, como estão gravadas em `tema.rs` desde a v0.1.5 (cores do site da Sett).
    assert_eq!(CLARA, Paleta { paper: rgb(251, 250, 247), card: Color32::WHITE, bright: Color32::WHITE, line: rgb(223, 225, 223), ink: rgb(26, 44, 53), muted: rgb(74, 93, 102) });
    assert_eq!(ESCURA, Paleta { paper: rgb(8, 13, 16), card: rgb(12, 20, 24), bright: rgb(22, 37, 45), line: rgb(49, 53, 55), ink: rgb(237, 239, 238), muted: rgb(181, 196, 201) });
    let (claro, escuro) = (papeis(false), papeis(true));
    assert_eq!((claro.destaque, claro.sobre_destaque, claro.destaque_texto, claro.foco), (rgb(114, 245, 235), rgb(26, 44, 53), rgb(23, 123, 105), rgb(23, 123, 105)));
    assert_eq!((escuro.destaque, escuro.sobre_destaque, escuro.destaque_texto, escuro.foco), (rgb(114, 245, 235), rgb(26, 44, 53), rgb(114, 245, 235), rgb(114, 245, 235)));
    // O quadro só lê os papéis: cada cor dele é um papel do tema.
    for e in [false, true] {
        let (p, c) = (papeis(e), cores_do_tema(e));
        assert_eq!(
            (c.papel, c.tinta, c.suave, c.gravura, c.pilula, c.sobre_pilula, c.foco),
            (p.fundo, p.texto, p.texto_2, p.destaque_texto, p.destaque, p.sobre_destaque, p.foco),
            "escuro={e}"
        );
        assert_eq!(c.papel, if e { ESCURA.paper } else { CLARA.paper }, "o papel da folha é o fundo do tema");
    }
}

#[test]
fn tudo_que_o_quadro_pinta_sai_da_paleta() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    for escuro in [false, true] {
        crate::tema::definir_escuro(escuro);
        let c = cores();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        carregar_agora(&ctx);
        let saida = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 600.0))), ..Default::default() }, |ctx| {
            virar_pagina(ctx, Momento { agora: 0.0, pagina: Portal, por_cima: None, conversa: None, trabalhando: false, rodando: false, gesto: false });
            folha(ctx);
            egui::TopBottomPanel::bottom("rodape").show_separator_line(false).frame(sobre_o_papel()).show(ctx, |ui| legenda(ui, 0.0));
            egui::TopBottomPanel::bottom("faixa").exact_height(48.0).show_separator_line(false).frame(sobre_o_papel()).show(ctx, |ui| faixa(ui, 0.0, 7));
            egui::CentralPanel::default().frame(sobre_o_papel()).show(ctx, |ui| {
                cabecalho(ui, "Uso", "contas, bots e ferramentas");
                pilula(ui, "Buscar");
                pintar_titulo(ui.painter(), egui::pos2(500.0, 300.0), Align2::CENTER_CENTER, &[("Em que vamos ", false), ("trabalhar", true), ("?", false)], TITULO, 1.0);
            });
        });
        let todas = formas(&saida.shapes);
        let grao = id_da_textura(&ctx, Imagem::Grao).expect("o grão está embutido em assets/entrada");
        let tela = ctx.screen_rect();
        assert!(
            todas.iter().any(|f| matches!(f, Shape::Mesh(m) if m.texture_id == grao && m.calc_bounds().contains_rect(tela.shrink(0.5)))),
            "o papel tem o grão de ponta a ponta ({escuro})"
        );
        let trechos = trechos(&todas);
        assert!(trechos.iter().any(|t| t.texto == "VI" && t.cor == c.gravura), "a legenda do capítulo foi pintada ({escuro}): {trechos:?}");
        let base = [c.papel, c.tinta, c.suave, c.gravura, c.pilula, c.sobre_pilula, c.foco];
        let mut fora = Vec::new();
        for forma in &todas {
            for cor in cores_da_forma(forma) {
                if cor.a() == 0 {
                    continue;
                }
                if !base.iter().any(|b| e_da_cor(cor, *b)) || roxo_ou_rosa(cor) || azul_royal(cor) {
                    fora.push(cor);
                }
            }
        }
        assert!(fora.is_empty(), "cores fora da paleta do tema (escuro={escuro}): {fora:?}");
    }
    crate::tema::definir_escuro(false);
}
