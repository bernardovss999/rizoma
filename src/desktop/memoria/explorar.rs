//! A tela sem busca: o que é cada fonte, notas recentes e exploração por pasta, tag e data.

use super::*;

impl Desktop {
    /// Sem busca: três passos curtos e as notas mexidas por último.
    pub(in crate::desktop) fn memoria_empty(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        ui.label(display("Como usar", tipo::TITULO_SECAO, c_ink()));
        ui.add_space(espaco::XS);
        let steps = [
            ("1", "Procure", "Digite uma palavra ou uma frase. A busca olha nas duas fontes ao mesmo tempo."),
            ("2", "Leia", "Clique num resultado para ler a nota aqui, sem sair da página."),
            ("3", "Use", "“Anexar à conversa” leva a nota para o próximo pedido, no Início."),
        ];
        if ui.available_width() >= 640.0 {
            ui.columns(3, |cols| {
                for (col, (n, title, text)) in cols.iter_mut().zip(steps) {
                    card_equal(col, "mem-passo", |ui| step(ui, n, title, text));
                }
            });
        } else {
            for (n, title, text) in steps {
                card(ui, |ui| step(ui, n, title, text));
                ui.add_space(4.0);
            }
        }
        ui.add_space(espaco::L);
        ui.label(display("Notas mexidas por último", tipo::TITULO_SECAO, c_ink()));
        let mut recent: Vec<&crate::acervo::Doc> = docs.iter().filter(|d| !matches!(d.kind.as_str(), "registro" | "fonte-importada")).collect();
        recent.sort_by(|a, b| b.mtime.cmp(&a.mtime));
        if recent.is_empty() {
            let text = if self.acervo.is_none() && self.acervo_error.is_empty() { "Lendo o índice do vault…" } else { "Quando o índice do vault estiver pronto, as notas mais recentes aparecem aqui." };
            ui.label(RichText::new(text).color(c_muted()));
        }
        let mut open = None;
        for doc in recent.into_iter().take(6) {
            let title = if doc.title.is_empty() { doc.name() } else { &doc.title };
            ui.horizontal(|ui| {
                ui.label(RichText::new(doc.date()).size(12.5).color(c_muted()));
                let link = ui.add(egui::Label::new(bold(title, 14.0, c_ink())).truncate().sense(Sense::click()));
                if link.on_hover_text(&doc.path).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    open = Some(doc.path.clone());
                }
            });
        }
        if let Some(path) = open {
            self.read_vault_path(ui.ctx(), path);
        }
    }

    /// Explorar o vault por pasta, tag e data: o que a página antiga mostrava de cara, agora recolhido.
    pub(in crate::desktop) fn memoria_explore(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        egui::CollapsingHeader::new(bold("Explorar o vault por pasta, tag e data", 15.0, c_ink())).id_salt("mem-explorar").default_open(false).show(ui, |ui| {
            if docs.is_empty() {
                let text = if self.acervo_error.is_empty() { "Lendo o índice do vault…".to_owned() } else { self.acervo_error.clone() };
                ui.label(RichText::new(text).color(c_muted()));
                return;
            }
            self.memoria_filters(ui, docs);
            ui.add_space(6.0);
            self.memoria_groups(ui, docs);
        });
    }

    pub(in crate::desktop) fn memoria_filters(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        if chip(ui, "Esconder registros de sessão e fontes importadas", self.acervo_filter.only_notes)
            .on_hover_text("Registros e fontes importadas são a maior parte do vault.")
            .clicked()
        {
            self.acervo_filter.only_notes = !self.acervo_filter.only_notes;
            self.acervo_show = 40;
        }
        ui.add_space(4.0);
        ui.label(bold("Pasta", 13.0, c_muted()));
        let base = Filter { top: None, ..self.acervo_filter.clone() };
        let mut areas = counts(docs.iter().filter(|d| base.accepts(d)), |d| vec![d.top().to_owned()]);
        let total: usize = areas.iter().map(|a| a.1).sum();
        areas.sort_by(|a, b| a.0.cmp(&b.0));
        ui.horizontal_wrapped(|ui| {
            if chip(ui, &format!("Todas · {total}"), self.acervo_filter.top.is_none()).clicked() {
                self.acervo_filter.top = None;
            }
            for (top, count) in areas {
                let on = self.acervo_filter.top.as_deref() == Some(top.as_str());
                if chip(ui, &format!("{} · {count}", area_name(&top)), on).on_hover_text(&top).clicked() {
                    self.acervo_filter.top = if on { None } else { Some(top) };
                    self.acervo_show = 40;
                }
            }
        });
        ui.label(bold("Categoria", 13.0, c_muted()));
        let base = Filter { kind: None, ..self.acervo_filter.clone() };
        ui.horizontal_wrapped(|ui| {
            for (kind, count) in counts(docs.iter().filter(|d| base.accepts(d)), |d| vec![d.kind.clone()]) {
                let on = self.acervo_filter.kind.as_deref() == Some(kind.as_str());
                if chip(ui, &format!("{} · {count}", kind_name(&kind)), on).clicked() {
                    self.acervo_filter.kind = if on { None } else { Some(kind) };
                    self.acervo_show = 40;
                }
            }
        });
        ui.label(bold("Tags mais usadas", 13.0, c_muted()));
        let base = Filter { tag: None, ..self.acervo_filter.clone() };
        let tags = counts(docs.iter().filter(|d| base.accepts(d)), |d| d.tags.clone());
        ui.horizontal_wrapped(|ui| {
            for (tag_name, count) in tags.into_iter().take(24) {
                let on = self.acervo_filter.tag.as_deref() == Some(tag_name.as_str());
                if ui.selectable_label(on, format!("#{tag_name} {count}")).clicked() {
                    self.acervo_filter.tag = if on { None } else { Some(tag_name) };
                    self.acervo_show = 40;
                }
            }
        });
        let clean = Filter { only_notes: self.acervo_filter.only_notes, text: self.acervo_filter.text.clone(), ..Default::default() };
        if self.acervo_filter != clean && small_btn(ui, "Limpar filtros").clicked() {
            self.acervo_filter = clean;
        }
    }

    pub(in crate::desktop) fn memoria_groups(&mut self, ui: &mut Ui, docs: &[crate::acervo::Doc]) {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Agrupar por", 13.0, c_muted()));
            for (group, label) in [(Group::Folder, "Pasta"), (Group::Kind, "Categoria"), (Group::Type, "Tipo de nota"), (Group::Tag, "Tag"), (Group::Month, "Mês")] {
                if chip(ui, label, self.acervo_group == group).clicked() {
                    self.acervo_group = group;
                    self.acervo_show = 40;
                }
            }
        });
        let groups = grouped(docs, &self.acervo_filter, self.acervo_group);
        let shown: usize = docs.iter().filter(|d| self.acervo_filter.accepts(d)).count();
        ui.label(RichText::new(format!("{shown} notas · {} grupos", groups.len())).size(13.0).color(c_muted()));
        ui.add_space(4.0);
        let group = self.acervo_group;
        let limit = self.acervo_show;
        let mut open = None;
        let mut more = false;
        for (index, (key, items)) in groups.iter().enumerate().take(80) {
            egui::CollapsingHeader::new(bold(format!("{}  ·  {}", group_label(group, key), items.len()), 15.0, c_ink()))
                .id_salt(("acervo-grupo", group as u8, key))
                .default_open(index < 1)
                .show(ui, |ui| {
                    for doc in items.iter().take(limit) {
                        Frame::new().inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let title = if doc.title.is_empty() { doc.name() } else { &doc.title };
                                if ui.link(bold(title, 14.0, c_ink())).on_hover_text(&doc.path).clicked() {
                                    open = Some(doc.path.clone());
                                }
                                ui.label(RichText::new(format!("{} · {}", doc.date(), human_size(doc.size))).size(12.0).color(c_muted()));
                                for t in doc.tags.iter().take(3) {
                                    ui.label(RichText::new(format!("#{t}")).size(12.0).color(c_destaque_texto()));
                                }
                            });
                            if group != Group::Folder {
                                ui.label(RichText::new(doc.folder()).size(11.5).color(c_muted()));
                            }
                        });
                    }
                    if items.len() > limit && small_btn(ui, format!("Mostrar mais ({} restantes)", items.len() - limit)).clicked() {
                        more = true;
                    }
                });
        }
        if groups.len() > 80 {
            ui.label(RichText::new(format!("Mais {} grupos. Use os filtros para reduzir.", groups.len() - 80)).size(12.5).color(c_muted()));
        }
        if more {
            self.acervo_show += 60;
        }
        if let Some(path) = open {
            self.read_vault_path(ui.ctx(), path);
        }
    }
}
