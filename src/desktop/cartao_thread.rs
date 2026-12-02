//! O cartão da conversa que a barra lateral mostra no hover, também nos chips de conversa da conversa (`t3-thread://`):
//! título, projeto e agente, ramo e a última mensagem (T3 #38895, `ThreadChipHoverCard.tsx`).
//!
//! O markdown não enxerga as conversas: o chip em hover pede o cartão pelo id (`PEDIDO`) e a linha do tempo, que tem
//! as conversas, responde no quadro seguinte (`atender`), guardando o cartão no contexto do egui.

use crate::threads::Thread;
use eframe::egui::{self, Id, Ui};

const PEDIDO: &str = "cartao-thread-pedido";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::desktop) struct Cartao {
    pub titulo: String,
    /// `projeto  ·  agente`, como a linha da barra lateral.
    pub origem: String,
    pub ramo: String,
    /// A última mensagem com texto, numa linha só e cortada em 160 caracteres.
    pub previa: String,
}

fn id_do_cartao(thread: &str) -> Id {
    Id::new(("cartao-thread", thread))
}

/// O cartão de uma conversa, com os mesmos campos do hover da barra lateral.
pub(in crate::desktop) fn cartao_de(thread: &Thread) -> Cartao {
    let previa = thread
        .messages
        .iter()
        .rev()
        .find(|m| !m.text.trim().is_empty())
        .map(|m| m.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect())
        .unwrap_or_default();
    Cartao {
        titulo: thread.title.clone(),
        origem: format!("{}  ·  {}", crate::threads::rotulo_do_projeto(&thread.project), thread.target.label()),
        ramo: thread.worktree_from.trim().to_owned(),
        previa,
    }
}

/// Responde ao chip que pediu um cartão no quadro anterior.
pub(in crate::desktop) fn atender(ctx: &egui::Context, threads: &[Thread]) {
    let Some(pedido) = ctx.data_mut(|d| d.remove_temp::<String>(Id::new(PEDIDO))) else { return };
    if let Some(t) = threads.iter().find(|t| t.id == pedido) {
        let cartao = cartao_de(t);
        ctx.data_mut(|d| d.insert_temp(id_do_cartao(&pedido), cartao));
    }
}

/// O cartão já respondido para a conversa, se houver.
pub(in crate::desktop) fn guardado(ctx: &egui::Context, thread: &str) -> Option<Cartao> {
    ctx.data(|d| d.get_temp::<Cartao>(id_do_cartao(thread)))
}

/// O conteúdo do cartão (o mesmo arranjo do hover da barra lateral).
pub(in crate::desktop) fn desenhar(ui: &mut Ui, cartao: &Cartao) {
    use super::*;
    ui.set_max_width(280.0);
    ui.label(bold(&cartao.titulo, 13.5, c_ink()));
    ui.label(RichText::new(&cartao.origem).size(tipo::META).color(c_muted()));
    if !cartao.ramo.is_empty() {
        ui.label(RichText::new(format!("Ramo: {}", cartao.ramo)).size(tipo::META).color(c_muted()));
    }
    if !cartao.previa.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(&cartao.previa).size(tipo::META).color(c_ink()));
    }
}

/// O hover do chip: o cartão da conversa quando já veio; senão pede e mostra a dica simples.
pub(in crate::desktop) fn no_chip(response: egui::Response, thread: &str, dica: &str) -> egui::Response {
    if !response.hovered() {
        return response;
    }
    match guardado(&response.ctx, thread) {
        Some(cartao) => response.on_hover_ui(|ui| desenhar(ui, &cartao)),
        None => {
            response.ctx.data_mut(|d| d.insert_temp(Id::new(PEDIDO), thread.to_owned()));
            response.on_hover_text(dica)
        }
    }
}
