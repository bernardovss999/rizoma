//! A aba Bots e automações: as rotinas do Rizoma e os agentes.

use super::*;

impl Desktop {
    /// As duas seções da aba "Bots e automações": o que era "Automações" e o que era "Modelos".
    pub(in crate::desktop) fn bots_sections(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if chip(ui, "Rotinas", self.page == Page::Auto).clicked() {
                self.page = Page::Auto;
            }
            if chip(ui, "Modelos e ferramentas", self.page == Page::Graph).clicked() {
                self.page = Page::Graph;
            }
        });
        ui.add_space(espaco::LINHA);
    }

    pub(in crate::desktop) fn automations(&mut self, ui: &mut Ui) {
        masthead_placa(ui, "Bots e", "automações", "Crie, rode e acompanhe.", gravuras::Placa::Maos);
        content(ui, |ui| {
            self.bots_sections(ui);
            // 1. O que está acontecendo: rodando agora, quantas ligadas e o que falhou.
            self.automation_status_strip(ui);
            ui.add_space(espaco::M);
            // 2. As rotinas do Rizoma (criar, rodar, pausar, editar).
            self.agenda_area(ui);
            ui.add_space(espaco::XL);
            self.issues_section(ui);
            ui.add_space(espaco::XL);
            // 3. Os agentes.
            self.automation_details(ui);
        });
    }

    /// Faixa do topo: quantas rotinas rodam agora, quantas estão ligadas e quantas falharam na última vez.
    fn automation_status_strip(&mut self, ui: &mut Ui) {
        let running_local = self.agenda.active.len();
        let list = self.agenda_path().map(|p| self.agenda.list(&p)).unwrap_or_default();
        let active = list.iter().filter(|a| a.enabled).count();
        let failing = list.iter().filter(|a| a.last_status == crate::agenda::Estado::Failed).count();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let running = if running_local == 0 { "Nada rodando agora".to_owned() } else { format!("{running_local} rodando agora") };
            ui.label(RichText::new(running).size(tipo::CONTROLE).color(if running_local > 0 { c_destaque_texto() } else { c_muted() }));
            ui.label(RichText::new("·").color(c_muted()));
            ui.label(RichText::new(format!("{active} de {} rotinas ativas", list.len())).size(tipo::CONTROLE).color(c_muted()));
            ui.label(RichText::new("·").color(c_muted()));
            let fail_text = match failing {
                0 => "nenhuma falha".to_owned(),
                n => format!("{n} com falha"),
            };
            ui.label(RichText::new(fail_text).size(tipo::CONTROLE).color(if failing > 0 { c_perigo() } else { c_muted() }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                live_badge(ui, self);
            });
        });
    }

    /// Os agentes do Rizoma.
    fn automation_details(&mut self, ui: &mut Ui) {
        ui.label(display("Agentes do Rizoma", tipo::TITULO_SECAO, c_ink()));
        if !self.t3.agent_draft && secondary(ui, "Novo agente do Rizoma").on_hover_text("Um agente do Rizoma com CLI, modelo e instruções próprios.").clicked() {
            self.t3.agent_draft = true;
            if self.t3.agent_cli.is_empty() {
                self.t3.agent_cli = "Claude Code".into();
            }
        }
        if self.t3.agent_draft {
            self.agent_card(ui);
        }
    }
}
