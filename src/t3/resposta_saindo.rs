//! T3 #41060 (`deriveMessagesTimelineRows`, `replyIsStreaming`): enquanto a resposta sai (o último evento do
//! turno foi texto), a linha "Pensando…" não aparece junto dela; volta quando o agente chama uma ferramenta.
use crate::t3::atividade::ToolCalls;
use eframe::egui;

fn chave(thread: &str) -> egui::Id {
    egui::Id::new(("resposta-saindo", thread))
}

/// Anota o último evento do turno: `true` para texto da resposta, `false` para ferramenta ou subagente.
pub fn marcar(ctx: &egui::Context, thread: &str, texto: bool) {
    ctx.data_mut(|d| d.insert_temp(chave(thread), texto));
}

pub fn saindo(ctx: &egui::Context, thread: &str) -> bool {
    ctx.data(|d| d.get_temp(chave(thread))).unwrap_or(false)
}

/// A linha "Pensando…" aparece só com o agente trabalhando, sem a resposta saindo.
pub fn mostra_pensando(modo: ToolCalls, live: bool, resposta_saindo: bool) -> bool {
    modo.shows_thinking_label(live) && !(live && resposta_saindo)
}
