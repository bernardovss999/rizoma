//! A nota lida ao lado, com as ações (anexar, abrir no Obsidian, guardar no AI Memory).

use super::*;
use crate::desktop::visual;
use crate::tema::c_visual;

impl Desktop {
    /// A nota lida, com as ações que levam a algum lugar.
    pub(in crate::desktop) fn memoria_preview(&mut self, ui: &mut Ui, selected: Selected, back: bool) {
        let v = c_visual();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            if back {
                if visual::chip(ui, None, "Voltar").clicked() {
                    self.selected = None;
                }
            } else if visual::chip(ui, Some(Icon::Close), "Fechar nota").clicked() {
                self.selected = None;
            }
            origin_tag(ui, &selected.source);
            if self.pending.is_some() {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                visual::giro(ui.painter(), r.center(), 6.0, v.texto_2);
            }
        });
        ui.add_space(10.0);
        visual::cartao(ui, |ui| {
            ui.label(RichText::new(&selected.note.title).font(font(20.0, "dm-bold")).color(v.texto));
            ui.add(egui::Label::new(RichText::new(selected.source.link(&selected.note)).font(visual::mono(12.5)).color(v.texto_2)).truncate());
            ui.add_space(6.0);
            visual::divisor(ui);
            ui.add_space(6.0);
            let body = strip_frontmatter(&selected.note.text);
            egui::ScrollArea::vertical().id_salt(("mem-nota", &selected.note.path)).max_height(360.0).show(ui, |ui| {
                ui.label(RichText::new(if body.trim().is_empty() { "Esta nota está vazia." } else { body }).font(font(15.0, "dm")).color(v.texto));
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            if visual::botao_principal(ui, Some(Icon::ArrowUpRight), "Anexar à conversa").on_hover_text("Leva esta nota para o Início como contexto do próximo pedido.").clicked() {
                self.take_note(selected.clone());
            }
            match &selected.source {
                Source::Vault => {
                    if visual::botao_secundario(ui, Some(Icon::External), "Abrir no Obsidian").clicked() {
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
                    if visual::botao_secundario(ui, None, "Guardar no AI Memory").on_hover_text("Copia esta nota como memória de um projeto, para as IAs lembrarem.").clicked() {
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
                    if visual::botao_secundario(ui, None, "Copiar para o Obsidian").on_hover_text("Cria um rascunho na entrada do vault.").clicked() {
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
        ui.label(RichText::new("Anexar não muda a nota: a conversa recebe uma cópia do texto.").font(font(12.5, "dm")).color(v.texto_3));
    }
}
