//! Bots e automações: a seção Agentes (os agentes do Rizoma). As rotinas ficam em `rotinas_pagina.rs` (v0.2.1).

use super::*;

impl Desktop {
    /// As rotinas (a lista e o detalhe desenham sem a rolagem da página; ver `rotinas_pagina.rs`).
    pub(in crate::desktop) fn automations(&mut self, ui: &mut Ui) {
        // A gravura do capítulo V (as mãos) vai para o espaço livre do fim do detalhe e do vazio.
        super::super::pagina::guardar_placa(ui.ctx(), Some(gravuras::Placa::Maos));
        self.rotinas_pagina(ui);
    }

    /// Os agentes do Rizoma: um CLI com modelo e instruções próprios.
    pub(in crate::desktop) fn agentes_do_rizoma(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            super::super::pagina::secao(ui, "Agentes do Rizoma");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.t3.agent_draft
                    && super::super::pagina::botao_texto(ui, Some(Icon::Plus), "Novo agente", false).on_hover_text("Um agente do Rizoma com CLI, modelo e instruções próprios.").clicked()
                {
                    self.t3.agent_draft = true;
                    if self.t3.agent_cli.is_empty() {
                        self.t3.agent_cli = "Claude Code".into();
                    }
                }
            });
        });
        if self.t3.agent_draft {
            self.agent_card(ui);
        }
    }
}
