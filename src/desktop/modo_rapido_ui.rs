//! O interruptor "Modo rápido" no seletor de modelo (o descritor booleano `fastMode` do T3, #33588): aparece só para
//! os modelos do Claude que oferecem (`contratos::modo_rapido`) e vale para todo o Rizoma, gravado em `padroes.json`.

use super::*;

impl Desktop {
    /// Linha "Modo rápido" com a chave, depois do esforço. `modelo` vazio = o padrão do CLI.
    pub(super) fn linha_modo_rapido(&mut self, ui: &mut Ui, cli: &str, modelo: &str) {
        if cli != "Claude Code" || !crate::contratos::modo_rapido::claude_oferece(modelo) {
            return;
        }
        let mut p = self.padroes();
        let mut ligado = p.extras.modo_rapido;
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Modo rápido").size(13.0).color(c_ink()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if super::ajustes::chave(ui, &mut ligado, "Modo rápido").changed() {
                    p.extras.modo_rapido = ligado;
                    self.save_padroes(p.clone());
                }
            });
        });
        ui.label(RichText::new("Respostas mais rápidas do Claude, com mais gasto de uso.").size(12.0).color(c_muted()));
    }
}
