//! O painel de diff (`DiffPanel.tsx`): arquivos alterados do turno ou da conversa, com o diff ao vivo.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/DiffPanel.tsx).

use super::*;

impl Desktop {
    /// O diff de uma resposta e o total dele, lidos uma vez por versão do texto (não a cada quadro).
    pub(in crate::desktop) fn parsed_diff_total(&mut self, key: &str, text: &str) -> (Arc<Vec<FileDiff>>, diff::Stat) {
        if let Some((len, files, total)) = self.t3.parsed.get(key)
            && *len == text.len()
        {
            return (files.clone(), *total);
        }
        let parsed = diff::parse_all(text);
        self.t3.parsed.insert(key.to_owned(), (text.len(), parsed.files.clone(), parsed.total));
        (parsed.files, parsed.total)
    }

    pub(in crate::desktop) fn t3_diff(&mut self, ui: &mut Ui, index: usize) {
        let thread = &self.threads[index];
        let cwd = thread.cwd.clone();
        let latest = thread.messages.iter().enumerate().rev().find(|(_, message)| message.ok.is_some() && (!message.checkpoint.is_empty() || !message.diff.is_empty()));
        let (position, saved) = latest.map_or((0, ""), |(i, message)| (i + 1, message.diff.as_str()));
        let key = if self.t3.diff.live { format!("{}|pasta", thread.id) } else { format!("{}|turno|{position}|{}", thread.id, saved.len()) };
        if self.t3.diff.key != key {
            self.t3.diff.key = key;
            self.t3.diff.note.clear();
            self.t3.diff.rx = None;
            self.t3.diff.set(diff::Parsed::default());
            if self.t3.diff.live {
                self.refresh_live_diff(ui.ctx(), &cwd);
            } else {
                // O diff guardado pode ser grande: é lido fora da thread da janela.
                let (sender, receiver) = mpsc::channel();
                let (text, wake) = (saved.to_owned(), ui.ctx().clone());
                thread::spawn(move || {
                    let _ = sender.send(Some(diff::parse_all(&text)));
                    wake.request_repaint();
                });
                self.t3.diff.rx = Some(receiver);
                self.t3.diff.loading = true;
            }
        }
        if let Some(rx) = &self.t3.diff.rx
            && let Ok(answer) = rx.try_recv()
        {
            self.t3.diff.rx = None;
            self.t3.diff.loading = false;
            match answer {
                Some(parsed) => self.t3.diff.set(parsed),
                None => self.t3.diff.note = "Esta pasta não é um repositório git.".into(),
            }
        }
        let files = self.t3.diff.files.clone();
        let total = self.t3.diff.total;
        ui.horizontal(|ui| {
            ui.label(display("Alterações", 23.0, c_ink()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                icon(ui.painter(), rect.shrink(7.0), Icon::Close, if response.hovered() { c_ink() } else { c_muted() });
                if response.on_hover_text("Fechar (Ctrl+D)").clicked() {
                    self.t3.diff_open = false;
                }
                if self.t3.diff.live {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    icon(ui.painter(), rect.shrink(6.0), Icon::Refresh, if response.hovered() { c_ink() } else { c_muted() });
                    if response.on_hover_text("Atualizar o diff").clicked() {
                        self.refresh_live_diff(ui.ctx(), &cwd);
                    }
                }
                if !total.is_zero() {
                    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(10, 3)).show(ui, |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| stat_text(ui, total.additions, total.deletions, 14.0));
                    });
                }
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if chip(ui, "Última resposta", !self.t3.diff.live && !self.t3.commits.open).clicked() {
                self.t3.diff.live = false;
                self.t3.commits.open = false;
            }
            if chip(ui, "Pasta agora", self.t3.diff.live && !self.t3.commits.open).on_hover_text("O que mudou na pasta em relação ao último commit do git.").clicked() {
                self.t3.diff.live = true;
                self.t3.commits.open = false;
            }
            if chip(ui, "Commits", self.t3.commits.open).on_hover_text("Um commit de cada vez, ou cole um link de commit.").clicked() {
                self.t3.commits.open = true;
            }
            if self.t3.diff.loading {
                ui.spinner();
            }
        });
        ui.add_space(4.0);
        if self.t3_commits_view(ui, &cwd) {
            return;
        }
        if files.is_empty() {
            let text = if self.t3.diff.loading {
                "Lendo as alterações…"
            } else if !self.t3.diff.note.is_empty() {
                self.t3.diff.note.as_str()
            } else if self.t3.diff.live {
                "Nenhuma alteração na pasta em relação ao último commit."
            } else {
                "Esta thread ainda não tem diff. Ele aparece quando o agente edita arquivos numa pasta com git."
            };
            ui.add(egui::Label::new(RichText::new(text).size(13.5).color(c_muted())).wrap());
            return;
        }
        let picked = self.t3.diff.picked.clone().filter(|p| files.iter().any(|f| f.path() == p)).unwrap_or_else(|| files[0].path().to_owned());
        // Árvore de arquivos.
        let rows = self.t3.diff.rows.clone();
        let visible: Vec<diff::TreeRow> = diff::visible_rows(&rows, &self.t3.diff.collapsed).into_iter().cloned().collect();
        egui::ScrollArea::vertical().id_salt("t3-arvore").max_height((ui.available_height() * 0.32).max(90.0)).show(ui, |ui| {
            for row in &visible {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
                let selected = !row.is_dir && row.path == picked;
                if selected {
                    ui.painter().rect_filled(rect, 8, MINT.gamma_multiply(0.45));
                } else if hover > 0.0 {
                    ui.painter().rect_filled(rect, 8, c_ink().gamma_multiply(0.05 * hover));
                }
                let mut x = rect.left() + 8.0 + row.depth as f32 * 14.0;
                if row.is_dir {
                    let closed = self.t3.diff.collapsed.contains(&row.path);
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(11.0)), if closed { Icon::ChevronRight } else { Icon::ChevronDown }, c_muted());
                    x += 16.0;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(14.0)), Icon::Folder, c_muted());
                    if response.clicked() {
                        if closed {
                            self.t3.diff.collapsed.remove(&row.path);
                        } else {
                            self.t3.diff.collapsed.insert(row.path.clone());
                        }
                    }
                } else {
                    x += 16.0;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(14.0)), Icon::File, c_ink());
                    if response.clicked() {
                        self.t3.diff.picked = Some(row.path.clone());
                    }
                }
                ui.painter().text(pos2(x + 20.0, rect.center().y), Align2::LEFT_CENTER, &row.name, if row.is_dir { FontId::monospace(12.0) } else { FontId::monospace(13.0) }, c_ink());
                if let Some(stat) = &row.stat {
                    let del = ui.painter().text(pos2(rect.right() - 6.0, rect.center().y), Align2::RIGHT_CENTER, format!("−{}", stat.deletions), FontId::monospace(11.5), crate::tema::c_del_fg());
                    ui.painter().text(pos2(del.left() - 7.0, rect.center().y), Align2::RIGHT_CENTER, format!("+{}", stat.additions), FontId::monospace(11.5), crate::tema::c_add_fg());
                }
            }
        });
        ui.add_space(6.0);
        // O diff do arquivo escolhido, empilhado (uma coluna), como o padrão do t3code.
        let Some(file) = files.iter().find(|f| f.path() == picked) else {
            return;
        };
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            Frame::new().inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icon(ui.painter(), r, Icon::File, c_ink());
                    ui.add(egui::Label::new(bold(file.path(), 14.0, c_ink())).truncate());
                });
            });
            if file.binary {
                ui.label(RichText::new("   Arquivo binário: sem prévia.").size(13.0).color(c_muted()));
            }
            egui::ScrollArea::both().id_salt(("t3-diff-linhas", &picked)).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let mono = FontId::monospace(12.5);
                let mut shown = 0;
                for hunk in &file.hunks {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(600.0), 22.0), Sense::hover());
                    ui.painter().rect_filled(rect, 0, c_ink().gamma_multiply(0.04));
                    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, &hunk.header, FontId::monospace(11.5), c_muted());
                    for line in &hunk.lines {
                        shown += 1;
                        if shown > 3000 {
                            break;
                        }
                        let galley = ui.painter().layout_no_wrap(line.text.clone(), mono.clone(), c_ink());
                        let (rect, _) = ui.allocate_exact_size(vec2((galley.size().x + 92.0).max(ui.available_width()), 20.0), Sense::hover());
                        let (bg, sign, color) = match line.kind {
                            LineKind::Add => (crate::tema::c_add_bg(), "+", crate::tema::c_add_fg()),
                            LineKind::Del => (crate::tema::c_del_bg(), "−", crate::tema::c_del_fg()),
                            LineKind::Context => (Color32::TRANSPARENT, "", c_muted()),
                        };
                        if bg != Color32::TRANSPARENT {
                            ui.painter().rect_filled(rect, 0, bg);
                        }
                        let number = line.new_no.or(line.old_no).map(|n| n.to_string()).unwrap_or_default();
                        ui.painter().text(pos2(rect.left() + 46.0, rect.center().y), Align2::RIGHT_CENTER, number, FontId::monospace(11.5), c_muted());
                        ui.painter().text(pos2(rect.left() + 60.0, rect.center().y), Align2::CENTER_CENTER, sign, mono.clone(), color);
                        ui.painter().galley(pos2(rect.left() + 76.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
                    }
                }
                if shown > 3000 {
                    ui.label(RichText::new("   Diff longo: mostrando as primeiras 3.000 linhas.").size(12.5).color(c_muted()));
                }
            });
        });
    }

    pub(in crate::desktop) fn refresh_live_diff(&mut self, ctx: &egui::Context, cwd: &str) {
        let (sender, receiver) = mpsc::channel();
        let (path, wake) = (PathBuf::from(cwd), ctx.clone());
        thread::spawn(move || {
            let _ = sender.send(crate::sessions::git_diff(&path).map(|text| diff::parse_all(&text)));
            wake.request_repaint();
        });
        self.t3.diff.rx = Some(receiver);
        self.t3.diff.loading = true;
    }
}
