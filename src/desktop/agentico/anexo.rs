//! A janela de anexo de contexto (arquivos da pasta da conversa).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ComposerCommandMenu.tsx).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn files_for(&mut self, ctx: &egui::Context, cwd: &str) -> Option<Arc<Vec<String>>> {
        if let Some(files) = self.ag.files.get(cwd) {
            return Some(files.clone());
        }
        if !cwd.is_empty() && self.ag.files_loading.insert(cwd.to_owned()) {
            let (sender, key, wake) = (self.sender(), cwd.to_owned(), ctx.clone());
            thread::spawn(move || {
                let files = composer::index_files(std::path::Path::new(&key));
                let _ = sender.send(UsageMsg::Files(key, files));
                wake.request_repaint();
            });
        }
        None
    }

    pub(in crate::desktop) fn work_cwd(&self) -> String {
        self.current.as_ref().and_then(|id| self.threads.iter().find(|t| &t.id == id)).map(|t| t.cwd.clone()).unwrap_or_else(|| self.cwd.clone())
    }

    pub(in crate::desktop) fn attach_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (i, label) in ["Arquivos", "Obsidian", "AI Memory", "Imagem"].into_iter().enumerate() {
                if chip(ui, label, self.ag.attach_tab == i as u8).clicked() {
                    self.ag.attach_tab = i as u8;
                }
            }
        });
        ui.add_space(8.0);
        if self.ag.attach_tab != 3 {
            // Campo de busca com a lupa, em moldura própria; clicar na lupa ou na margem foca o campo (T3 #33110).
            let linha_busca = Id::new("anexo-linha-de-busca");
            let focar = crate::desktop::clique_na_linha_de_busca(ui, linha_busca);
            let enter = Frame::new().fill(c_bright()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(10).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                    icon(ui.painter(), r, Icon::Search, c_muted());
                    let edit = ui.add(egui::TextEdit::singleline(&mut self.ag.attach_query).frame(false).hint_text("Buscar arquivo, nota ou memória… (@)").desired_width(f32::INFINITY));
                    if focar || self.ag.overlay_at > ctx.input(|i| i.time) - 0.05 {
                        edit.request_focus();
                    }
                    edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                })
                .inner
            });
            crate::desktop::guardar_linha_de_busca(ui, linha_busca, enter.response.rect);
            if enter.inner && self.ag.attach_tab != 0 {
                self.search_scoped(&ctx, self.ag.attach_query.clone(), self.ag.attach_tab);
            }
        }
        ui.add_space(4.0);
        match self.ag.attach_tab {
            0 => {
                let cwd = self.work_cwd();
                match self.files_for(&ctx, &cwd) {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(format!("Lendo os arquivos de {}…", short_path(&cwd))).size(13.0).color(c_muted()));
                        });
                    }
                    Some(files) => {
                        let picks: Vec<String> = composer::rank_files(&files, &self.ag.attach_query, 30).into_iter().map(str::to_string).collect();
                        if picks.is_empty() {
                            ui.label(RichText::new("Nada com esse nome nesta pasta.").size(13.0).color(c_muted()));
                        }
                        for path in picks {
                            let (name, folder) = match path.rsplit_once('/') {
                                Some((dir, name)) => (name.to_string(), dir.to_string()),
                                None => (path.clone(), short_path(&cwd)),
                            };
                            if result_row(ui, Icon::File, &name, &folder).clicked() {
                                self.attach_file(&ctx, &cwd, &path);
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{} arquivos em {}", files.len(), short_path(&cwd))).size(11.5).color(c_muted()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add(egui::Label::new(RichText::new("Outro arquivo do computador…").size(12.5).color(crate::tema::c_link()).underline()).sense(Sense::click())).clicked() {
                                    self.pick_file_as_context(&ctx);
                                }
                            });
                        });
                    }
                }
            }
            1 | 2 => {
                let scope = self.ag.attach_tab;
                let mut shown = 0;
                let mut selected_hit = None;
                if let Some(hits) = &self.hits {
                    for (source, hit) in hits.iter().filter(|(source, _)| matches!((source, scope), (Source::Vault, 1) | (Source::Memory(_), 2))).take(20) {
                        shown += 1;
                        let place = hit.path.rsplit_once('/').map(|(d, _)| d.replace('/', " / ")).unwrap_or_else(|| if scope == 1 { "Obsidian".into() } else { "AI Memory".into() });
                        if result_row(ui, if scope == 1 { Icon::File } else { Icon::Memory }, &hit.title, &place).on_hover_text(&hit.path).clicked() {
                            selected_hit = Some((source.clone(), hit.clone()));
                        }
                    }
                }
                if let Some((source, hit)) = selected_hit {
                    self.t3.clip = true;
                    self.read(&ctx, source, hit);
                }
                let mut selected_path = None;
                if scope == 1
                    && let Some(docs) = &self.acervo
                {
                    let q = self.ag.attach_query.to_lowercase();
                    let limit = if shown > 0 { 5 } else { 12 };
                    for doc in docs.iter().filter(|d| q.is_empty() || d.title.to_lowercase().contains(&q) || d.path.to_lowercase().contains(&q)).take(limit) {
                        let title = if doc.title.is_empty() { &doc.path } else { &doc.title };
                        let place = doc.path.rsplit_once('/').map(|(d, _)| d.replace('/', " / ")).unwrap_or_default();
                        if result_row(ui, Icon::File, title, &place).on_hover_text(&doc.path).clicked() {
                            selected_path = Some(doc.path.clone());
                        }
                        shown += 1;
                    }
                }
                if let Some(path) = selected_path {
                    self.t3.clip = true;
                    self.read_vault_path(&ctx, path);
                }
                if shown == 0 {
                    ui.label(RichText::new("Digite e tecle Enter para buscar.").size(13.0).color(c_muted()));
                }
            }
            _ => {
                ui.label(RichText::new("A imagem vai junto com a próxima mensagem. No Codex ela entra como imagem do pedido; nos outros CLIs, o caminho vai no pedido para o agente abrir.").size(12.5).color(c_muted()));
                ui.add_space(4.0);
                if mint_button(ui, Icon::Plus, "Escolher imagem").clicked() {
                    self.pick_in_background(&ctx, super::segundo_plano::Dialog::Image, |d, path| {
                        if !d.ag.images.contains(&path) {
                            d.ag.images.push(path);
                        }
                    });
                }
                ui.add_space(6.0);
                if mint_button(ui, Icon::Eye, "Capturar uma janela").clicked() && !self.ag.janela_ocupada {
                    self.ag.janela_ocupada = true;
                    self.background(&ctx, crate::t3::captura_janela::listar, |d, result| {
                        d.ag.janela_ocupada = false;
                        match result {
                            Ok(lista) => d.ag.janelas = Some(lista),
                            Err(erro) => d.notice(erro, true),
                        }
                    });
                }
                let mut escolhida = None;
                if let Some(lista) = &self.ag.janelas {
                    if lista.is_empty() {
                        ui.label(RichText::new("Nenhuma janela com título aberta.").size(13.0).color(c_muted()));
                    }
                    for janela in lista.iter().take(12) {
                        if result_row(ui, Icon::Eye, &janela.titulo, &janela.processo).clicked() {
                            escolhida = Some(janela.clone());
                        }
                    }
                }
                if let Some(janela) = escolhida {
                    self.ag.janela_ocupada = true;
                    let pasta = std::env::temp_dir().join("rizoma-capturas");
                    let carimbo = crate::local::now_stamp();
                    self.background(&ctx, move || crate::t3::captura_janela::capturar(&janela, &pasta, &carimbo), |d, result| {
                        d.ag.janela_ocupada = false;
                        match result {
                            Ok(path) => {
                                d.ag.janelas = None;
                                if !d.ag.images.contains(&path) {
                                    d.ag.images.push(path);
                                }
                                d.notice("Janela capturada: vai com a próxima mensagem.", false);
                            }
                            Err(erro) => d.notice(erro, true),
                        }
                    });
                }
            }
        }
        if !self.contexts.is_empty() || !self.ag.images.is_empty() {
            ui.add_space(6.0);
            ui.label(bold("Vai com a próxima mensagem", 12.0, c_muted()));
            self.context_chips(ui);
        }
    }

    pub(in crate::desktop) fn attach_file(&mut self, ctx: &egui::Context, cwd: &str, rel: &str) {
        let full = std::path::Path::new(cwd).join(rel);
        self.attach_file_in_background(ctx, full.display().to_string());
    }
}
