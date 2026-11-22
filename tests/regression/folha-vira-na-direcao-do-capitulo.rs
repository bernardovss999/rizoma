//! Motor de movimento (v0.1.6, `HISTORIA.md`): trocar de tela vira a página. Para um capítulo adiante, o conteúdo
//! entra da direita; voltando, da esquerda; aparece em fade, sobe uns pixels e assenta em 0,42 s, e aí para de pedir
//! quadro. Na conversa, trocar de thread vira a página para a frente; a primeira vez que a área aparece, não vira.

use super::animador_converge_e_para_de_repintar::quadro;
use super::*;
use crate::desktop::Page;
use eframe::egui::{self, Id};
use std::time::Duration;

#[test]
fn capitulos_seguem_a_ordem_da_historia() {
    let ordem = [Page::Home, Page::Graph, Page::Auto, Page::Apps, Page::Memory, Page::Settings].map(capitulo);
    assert!(ordem.windows(2).all(|w| w[0] < w[1]), "{ordem:?}");
    assert_eq!(capitulo(Page::Home), 1, "o Início é o capítulo I");
    assert_eq!(capitulo(Page::Memory), 7, "a Memória é o capítulo VII, o arquivo");
}

#[test]
fn virar_para_a_frente_vem_da_direita_e_voltar_vem_da_esquerda() {
    let ctx = egui::Context::default();
    let mut folhas = Vec::new();
    quadro(&ctx, 0.0, true, |c| {
        virar(c, capitulo(Page::Home), capitulo(Page::Memory));
        0.0
    });
    for n in 0..=30 {
        let t = n as f64 / 60.0;
        let (_, pedido) = quadro(&ctx, t, true, |c| {
            folhas.push(folha(c));
            0.0
        });
        if n == 30 {
            assert!(pedido > Duration::from_secs(1), "assentada, não pede quadro: {pedido:?}");
        }
    }
    let primeira = folhas[0];
    assert!(primeira.dx > 0.8 * folha::DESLOCAMENTO && primeira.alfa < 0.05, "começa à direita e transparente: {primeira:?}");
    assert!(folhas.windows(2).all(|w| w[1].dx <= w[0].dx + 1e-4 && w[1].alfa >= w[0].alfa - 1e-4 && w[1].dy <= w[0].dy + 1e-4), "assenta sem voltar");
    assert_eq!(*folhas.last().unwrap(), Folha::ASSENTADA, "em 0,5 s está assentada");
    let (dx, _) = quadro(&ctx, 1.0, true, |c| {
        virar(c, capitulo(Page::Memory), capitulo(Page::Home));
        folha(c).dx
    });
    assert!(dx < -0.8 * folha::DESLOCAMENTO, "voltando, vem da esquerda: {dx}");
}

#[test]
fn trocar_de_conversa_vira_a_pagina_e_a_primeira_vez_nao() {
    let ctx = egui::Context::default();
    let id = Id::new("conversa-teste");
    let (dx, _) = quadro(&ctx, 0.0, true, |c| folha_por_chave(c, id, 1).dx);
    assert_eq!(dx, 0.0, "a primeira conversa aberta não vira a página");
    let (dx, pedido) = quadro(&ctx, 0.5, true, |c| folha_por_chave(c, id, 2).dx);
    assert!(dx > 0.8 * folha::DESLOCAMENTO, "outra conversa: vira para a frente ({dx})");
    assert_eq!(pedido, Duration::ZERO);
    let (dx, _) = quadro(&ctx, 1.2, true, |c| folha_por_chave(c, id, 2).dx);
    assert_eq!(dx, 0.0, "assentou");
}
