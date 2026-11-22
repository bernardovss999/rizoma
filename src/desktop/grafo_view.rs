//! A visão do grafo de ferramentas (a seção Modelos da aba Bots e automações).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn graph_page(&mut self, ui: &mut Ui) {
        masthead_placa(ui, "Bots e", "automações", "Clique numa ferramenta ou num modelo: conta, uso e os bots ligados a ele.", gravuras::Placa::Rede);
        content(ui, |ui| {
            self.bots_sections(ui);
            ui.horizontal_wrapped(|ui| live_badge(ui, self));
            ui.add_space(8.0);
            self.ecosystem_view(ui);
        });
    }

    pub(in crate::desktop) fn ecosystem_view(&mut self, ui: &mut Ui) {
        let Some(eco) = self.eco.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Lendo ferramentas, modelos e bots…");
            });
            return;
        };
        if let Some(warning) = &eco.warning {
            ui.label(RichText::new(warning).size(13.0).color(c_muted()));
        }
        let width = ui.available_width();
        let side = if self.eco_pick.is_some() { (width * 0.36).clamp(340.0, 470.0) } else { 0.0 };
        let mut picked = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width - side - if side > 0.0 { 14.0 } else { 0.0 });
                if !eco.harnesses.is_empty() {
                    picked = ecosystem::show(ui, &eco, &self.logos, self.eco_at, self.eco_pick.as_ref());
                }
            });
            if side > 0.0 {
                ui.vertical(|ui| {
                    ui.set_width(side);
                    self.pick_panel(ui, &eco);
                });
            }
        });
        if let Some(pick) = picked {
            self.eco_pick = if self.eco_pick.as_ref() == Some(&pick) { None } else { Some(pick) };
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Fontes, lidas ao vivo e só para leitura: bots, rotinas e uso do openbot.db · modelo dos CLIs do arquivo de configuração de cada um · plano e uso do Claude e do Codex dos arquivos que eles mesmos guardam · “padrão da conta” = sem modelo fixado no arquivo.",
            )
            .size(12.5)
            .color(c_muted()),
        );
    }
}
