//! "Perguntar a várias IAs" na janela (lógica em `src/t3/varias_ias.rs`): o botão do compositor, o envio em paralelo
//! (uma conversa por agente, cada uma no executor local de turnos) e as abas no topo da conversa do grupo.

use super::*;
use crate::t3::varias_ias;
use eframe::egui::{Popup, RectAlign};

impl Desktop {
    /// Os agentes de código instalados (destinos que aceitam o mesmo pedido).
    fn cli_labels(&self) -> Vec<String> {
        self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect()
    }

    /// Botão "Várias IAs" no compositor (só em conversa nova): escolhe de 2 a 3 agentes.
    pub(super) fn many_button(&mut self, ui: &mut Ui) {
        let labels = self.cli_labels();
        if labels.len() < 2 {
            return;
        }
        let chosen = varias_ias::targets(&self.t3.varias, &labels).len();
        let text = varias_ias::button_label(chosen);
        let (fill, ink) = many_colors(chosen);
        let pill = ui.add(egui::Button::new(bold(&text, 12.5, ink)).fill(fill).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(18))
            .on_hover_text("Perguntar a várias IAs: o mesmo pedido vai em paralelo para 2 ou 3 agentes, cada um na sua conversa.");
        Popup::menu(&pill).align(RectAlign::TOP_END).gap(6.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(240.0);
            ui.label(bold("Perguntar a várias IAs", 12.5, c_muted()));
            for label in &labels {
                let on = self.t3.varias.contains(label);
                if ui.selectable_label(on, label.as_str()).clicked() && !varias_ias::toggle(&mut self.t3.varias, label) {
                    self.notice(format!("No máximo {} agentes por pedido.", varias_ias::MAX), true);
                }
            }
            ui.label(RichText::new("Escolha de 2 a 3. Cada um responde na sua conversa; as abas mostram as respostas lado a lado.").size(12.0).color(c_muted()));
            if !self.t3.varias.is_empty() && small_btn(ui, "Só um agente").clicked() {
                self.t3.varias.clear();
                ui.close();
            }
        });
    }

    /// Se a escolha vale, envia o pedido para todos e devolve `true`; senão o envio normal segue.
    pub(super) fn send_many(&mut self, ctx: &egui::Context) -> bool {
        if self.current.is_some() {
            return false;
        }
        let targets = varias_ias::targets(&self.t3.varias, &self.cli_labels());
        if targets.is_empty() || self.composer.trim().is_empty() {
            return false;
        }
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let group = varias_ias::new_group(nanos);
        let (text, contexts, images) = (self.composer.clone(), self.contexts.clone(), self.ag.images.clone());
        let (target, model) = (self.target.clone(), self.t3.model.clone());
        let mut first = None;
        for label in targets {
            self.current = None;
            self.t3.new_worktree = false;
            self.target = Some(Target::Cli { label: label.clone() });
            // O modelo escolhido por último neste agente (padrões), senão o padrão que ele declara.
            self.t3.model = self.padroes().models.get(&label).cloned().unwrap_or_default();
            self.composer = text.clone();
            self.contexts = contexts.clone();
            self.ag.images = images.clone();
            self.send(ctx);
            if let Some(id) = self.current.clone()
                && let Some(i) = self.thread_index(&id)
            {
                self.threads[i].group = group.clone();
                first.get_or_insert(id);
            }
        }
        self.target = target;
        self.t3.model = model;
        self.t3.varias.clear();
        if let Some(id) = first {
            self.open_thread(&id);
        }
        self.save_threads();
        true
    }

    /// Abas no topo de uma conversa do grupo: cada agente com o estado dele; "Continuar com esta" arquiva as outras.
    pub(super) fn group_tabs(&mut self, ui: &mut Ui, index: usize) {
        let group = self.threads[index].group.clone();
        let members = varias_ias::members(&self.threads, &group, |t| t.group.as_str());
        if members.len() < 2 {
            return;
        }
        let mut open = None;
        let mut keep = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.label(RichText::new("Mesmo pedido em").size(12.5).color(c_muted()));
            for &i in &members {
                let thread = &self.threads[i];
                let state = if self.runs.contains_key(&thread.id) || thread.running() {
                    "rodando"
                } else if thread.messages.last().is_some_and(|m| m.ok == Some(false)) {
                    "com erro"
                } else {
                    "pronta"
                };
                let text = format!("{} · {state}", thread.target.label());
                if chip(ui, &text, i == index).clicked() && i != index {
                    open = Some(thread.id.clone());
                }
            }
            if small_btn(ui, "Continuar com esta").on_hover_text("Arquiva as outras respostas deste pedido e segue só nesta conversa.").clicked() {
                keep = true;
            }
        });
        ui.add_space(6.0);
        if let Some(id) = open {
            self.open_thread(&id);
        }
        if keep {
            for &i in &members {
                if i != index {
                    self.threads[i].archived = true;
                }
                self.threads[i].group.clear();
            }
            self.save_threads();
            self.notice("As outras respostas foram arquivadas. A conversa segue só aqui.", false);
        }
    }
}

/// Fundo e texto do botão "Várias IAs". O fundo era `Color32::WHITE` fixo com o texto do tema: no escuro o texto
/// claro ficava quase invisível sobre o branco. Agora o fundo acompanha o tema (e o texto sobre a menta é escuro).
fn many_colors(chosen: usize) -> (Color32, Color32) {
    if chosen >= 2 { (c_destaque(), c_sobre_destaque()) } else { (c_card(), c_ink()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    /// Bug visto na captura do escuro: o botão "Várias IAs" tinha fundo branco fixo e texto claro (quase ilegível).
    #[test]
    fn botao_varias_ias_tem_contraste_nos_dois_temas() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        for dark in [false, true] {
            crate::tema::definir_escuro(dark);
            for chosen in [0, 1, 2, 3] {
                let (fill, ink) = many_colors(chosen);
                let (a, b) = (luminance(fill).max(luminance(ink)), luminance(fill).min(luminance(ink)));
                let ratio = (a + 0.05) / (b + 0.05);
                assert!(ratio >= 4.5, "contraste {ratio:.1} com {chosen} escolhidas (escuro={dark})");
            }
        }
        crate::tema::definir_escuro(false);
    }
}
