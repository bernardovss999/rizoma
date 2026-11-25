//! O painel ao lado do grafo de ferramentas: conta, uso e modelos da ferramenta escolhida.

use super::*;

impl Desktop {
    /// O painel ao lado do grafo de ferramentas: conta, uso e modelos.
    pub(in crate::desktop) fn pick_panel(&mut self, ui: &mut Ui, eco: &Ecosystem) {
        let Some(pick) = self.eco_pick.clone() else {
            return;
        };
        let fontes = self.fontes.clone().unwrap_or_default();
        let mut close = false;
        Frame::new()
            .fill(c_card())
            .stroke(Stroke::new(1.0_f32, c_destaque_texto().gamma_multiply(0.7)))
            .corner_radius(CONTROL_RADIUS)
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                egui::ScrollArea::vertical().id_salt("pick-panel").max_height(760.0).show(ui, |ui| match &pick {
                    Pick::Harness(label) => {
                        let node = eco.harnesses.iter().find(|h| &h.label == label).cloned();
                        ui.horizontal(|ui| {
                            let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            crate::ecosystem::draw_logo(ui.painter(), &self.logos, crate::ecosystem::harness_logo(label), tile, 1.0);
                            ui.vertical(|ui| {
                                ui.label(display(label, tipo::TITULO_SECAO, c_ink()));
                                if let Some(node) = &node {
                                    ui.label(RichText::new(&node.note).size(tipo::CONTROLE).color(c_muted()));
                                }
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            if inicio::provider_of(label).is_some() && primary(ui, "Conversar no Início").clicked() {
                                self.talk_to(Target::Cli { label: label.clone() });
                            }
                            if secondary(ui, "Abrir").clicked() {
                                self.open_harness(&ui.ctx().clone(), label);
                            }
                            if secondary(ui, "Fechar").clicked() {
                                close = true;
                            }
                        });
                        ui.separator();
                        let runtime = harness::runtime_of(label);
                        ui.label(bold("Conta e assinatura", tipo::CORPO, c_ink()));
                        self.subscription_block(ui, &fontes, label, runtime);
                        ui.separator();
                        ui.label(bold("Modelos", tipo::CORPO, c_ink()));
                        let links: Vec<_> = eco.edges.iter().filter(|e| eco.harnesses.get(e.harness).is_some_and(|h| &h.label == label)).collect();
                        if links.is_empty() {
                            ui.label(RichText::new("Sem modelo fixado: usa o padrão da conta ou escolhe dentro do app.").size(tipo::CONTROLE).color(c_muted()));
                        }
                        for edge in links {
                            let model = &eco.models[edge.model];
                            ui.label(RichText::new(format!("{} · {} ({})", model.name, model.vendor, edge.label)).size(tipo::CORPO));
                        }
                    }
                    Pick::Model(id) => {
                        let model = eco.models.iter().find(|m| &m.id == id).cloned();
                        let Some(model) = model else {
                            ui.label("Modelo fora do grafo atual.");
                            return;
                        };
                        ui.horizontal(|ui| {
                            let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            crate::ecosystem::draw_logo(ui.painter(), &self.logos, model.logo, tile, 1.0);
                            ui.vertical(|ui| {
                                ui.label(display(&model.name, tipo::TITULO_SECAO, c_ink()));
                                ui.label(RichText::new(format!("{} · {}", model.vendor, model.id)).size(tipo::CONTROLE).color(c_muted()));
                            });
                        });
                        if secondary(ui, "Fechar").clicked() {
                            close = true;
                        }
                        ui.separator();
                        ui.label(bold("Quem usa", tipo::CORPO, c_ink()));
                        for edge in eco.edges.iter().filter(|e| e.model == eco.models.iter().position(|m| m.id == model.id).unwrap_or(usize::MAX)) {
                            ui.label(RichText::new(format!("{} ({})", eco.harnesses[edge.harness].label, edge.label)).size(tipo::CORPO));
                        }
                    }
                });
            });
        if close {
            self.eco_pick = None;
        }
    }
}
