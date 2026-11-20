//! A nota lida ao lado, com as ações (anexar, abrir no Obsidian, guardar no AI Memory).

use super::*;

impl Desktop {
    /// A nota lida, com as ações que levam a algum lugar.
    pub(in crate::desktop) fn memoria_preview(&mut self, ui: &mut Ui, selected: Selected, back: bool) {
        ui.horizontal_wrapped(|ui| {
            if back {
                if small_btn(ui, "Voltar").clicked() {
                    self.selected = None;
                }
            } else if small_btn(ui, "Fechar nota").clicked() {
                self.selected = None;
            }
            origin_tag(ui, &selected.source);
            if self.pending.is_some() {
                ui.spinner();
            }
        });
        ui.add_space(4.0);
        card(ui, |ui| {
            ui.label(bold(&selected.note.title, 20.0, c_ink()));
            ui.add(egui::Label::new(RichText::new(selected.source.link(&selected.note)).size(12.5).color(c_muted())).truncate());
            ui.separator();
            let body = strip_frontmatter(&selected.note.text);
            egui::ScrollArea::vertical().id_salt(("mem-nota", &selected.note.path)).max_height(360.0).show(ui, |ui| {
                ui.label(RichText::new(if body.trim().is_empty() { "Esta nota está vazia." } else { body }).size(15.0));
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Anexar à conversa").on_hover_text("Leva esta nota para o Início como contexto do próximo pedido.").clicked() {
                self.take_note(selected.clone());
            }
            match &selected.source {
                Source::Vault => {
                    if secondary(ui, "Abrir no Obsidian").clicked() {
                        match self.local.clone() {
                            // `open_note` confere o caminho no vault (Drive): fora da thread da janela.
                            Some(local) => {
                                let path = selected.note.path.clone();
                                self.background(ui.ctx(), move || local.open_note(&path).map_err(|e| e.to_string()), |d, result| {
                                    if let Err(error) = result {
                                        d.notice(error, true);
                                    }
                                });
                            }
                            None => self.notice("Rizoma indisponível.", true),
                        }
                    }
                    if secondary(ui, "Guardar no AI Memory").on_hover_text("Copia esta nota como memória de um projeto, para as IAs lembrarem.").clicked() {
                        self.draft = Some(Draft {
                            memory: true,
                            memory_project: None,
                            title: selected.note.title.clone(),
                            body: strip_frontmatter(&selected.note.text).to_owned(),
                            source: selected.source.link(&selected.note),
                        });
                    }
                }
                Source::Memory(_) => {
                    if secondary(ui, "Copiar para o Obsidian").on_hover_text("Cria um rascunho na entrada do vault.").clicked() {
                        self.draft = Some(Draft {
                            memory: false,
                            memory_project: None,
                            title: selected.note.title.clone(),
                            body: selected.note.text.clone(),
                            source: selected.source.link(&selected.note),
                        });
                    }
                }
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Anexar não muda a nota: a conversa recebe uma cópia do texto.").size(12.0).color(c_muted()));
    }
}
