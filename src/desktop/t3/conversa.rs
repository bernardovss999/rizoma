//! A conversa aberta (`chat/ChatView.tsx`): coluna da linha do tempo, aprovação pendente e menu de verificação.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ChatView.tsx).

use super::*;

impl Desktop {
    /// A thread sem as mensagens: o que o quadro precisa (título, alvo, pasta, contadores) sem copiar a conversa
    /// inteira (textos, diffs e ferramentas) a cada quadro.
    pub(in crate::desktop) fn cabecalho_da_thread(&mut self, index: usize) -> Thread {
        let mensagens = std::mem::take(&mut self.threads[index].messages);
        let cabecalho = self.threads[index].clone();
        self.threads[index].messages = mensagens;
        cabecalho
    }

    /// O índice da conversa aberta, conferido agora. O índice que chega foi calculado no começo do quadro; se a lista
    /// mudou no meio dele (barra lateral, painel, carga em segundo plano), ele pode apontar para fora da lista ou para
    /// outra conversa. Bug da v0.1.4 à v0.2.0: "index out of bounds: the len is 8 but the index is 8" ao abrir o Início.
    pub(in crate::desktop) fn indice_aberto(&self, index: usize) -> Option<usize> {
        match (self.threads.get(index), self.current.as_deref()) {
            (Some(t), Some(id)) if t.id == id => Some(index),
            _ => self.current_index(),
        }
    }

    pub(in crate::desktop) fn t3_chat(&mut self, ui: &mut Ui, index: usize) {
        let Some(index) = self.indice_aberto(index) else { return self.t3_draft(ui) };
        let thread = self.cabecalho_da_thread(index);
        let git = self.t3.git.get(&thread.cwd).cloned().flatten();
        // Cabeçalho do t3code (`ChatHeader`): título de 15 px, linha de contexto cinza e borda fina embaixo.
        egui::TopBottomPanel::top("t3-cabecalho")
            .show_separator_line(true)
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin { left: (espaco::XL - espaco::XS) as i8, right: espaco::L as i8, top: espaco::S as i8, bottom: espaco::LINHA as i8 }))
            .show_inside(ui, |ui| {
                // Uma linha só, como no T3: o título fica com pelo menos `HEADER_TITLE_MIN` e os botões que não cabem
                // vão para o menu "…".
                ui.horizontal(|ui| {
                    self.sidebar_toggle(ui);
                    let room = (ui.available_width() - HEADER_TITLE_MIN).max(0.0);
                    let right = ui.max_rect().right();
                    let top = ui.cursor().min.y;
                    // Os botões primeiro (da direita para a esquerda), para o título saber quanto sobra.
                    let row = Rect::from_min_max(pos2(right - room, top), pos2(right, top + 46.0));
                    // Filho solto (não ocupa lugar na linha): o título continua começando à esquerda.
                    let mut strip = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)));
                    self.chat_buttons(&mut strip, index, &thread, room);
                    let buttons = strip.min_rect();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let title_room = (buttons.left() - ui.cursor().min.x - 16.0).max(80.0);
                        ui.set_max_width(title_room);
                        // Título da conversa: o degrau de leitura em negrito (fora do teto de `bold`, que é dos cartões).
                        ui.add(egui::Label::new(RichText::new(&thread.title).font(font(tipo::LEITURA, "dm-bold")).color(c_ink())).truncate());
                        let project = self.projects.iter().find(|p| p.id == thread.project).map(|p| p.title.clone()).unwrap_or_else(|| crate::threads::rotulo_do_projeto(&thread.project).to_owned());
                        // `WorkspaceBreadcrumb.tsx`: o projeto é um link que mostra a barra lateral com o grupo aberto.
                        let mut parts: Vec<String> = Vec::new();
                        match &thread.target {
                            Target::Cli { .. } | Target::Agent { .. } => {
                                if let Some(branch) = git.as_ref().and_then(|g| g.branch.clone()) {
                                    parts.push(branch);
                                } else if let Some(name) = std::path::Path::new(&thread.cwd).file_name() {
                                    parts.push(name.to_string_lossy().into_owned());
                                }
                                if let Target::Agent { cli, .. } = &thread.target {
                                    parts.push(format!("agente · {cli}"));
                                }
                            }
                            Target::Bot { .. } => parts.push("bot externo (removido)".into()),
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let link = ui.add(egui::Label::new(RichText::new(&project).size(tipo::META).color(c_muted())).sense(Sense::click()));
                            if labeled(link.on_hover_text("Mostrar o projeto na barra lateral").on_hover_cursor(egui::CursorIcon::PointingHand), &project).clicked() {
                                self.t3.side_open = true;
                                self.t3.collapsed.remove(&thread.project);
                            }
                            if !parts.is_empty() {
                                ui.label(RichText::new(format!("›  {}", parts.join("  ·  "))).size(tipo::META).color(c_muted()));
                            }
                        });
                    });
                });
            });
        egui::TopBottomPanel::bottom("t3-compositor")
            .show_separator_line(false)
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin { left: 0, right: 0, top: espaco::XS as i8, bottom: (espaco::M + espaco::XXS) as i8 }))
            .show_inside(ui, |ui| {
                let full = ui.available_width();
                let lane = (full - 40.0).min(LANE);
                ui.horizontal(|ui| {
                    ui.add_space(((full - lane) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(lane);
                        self.capture_hint(ui, index);
                        self.estado_banners(ui, index);
                        self.approval_ui(ui, index);
                        self.queue_ui(ui, index);
                        self.t3_composer(ui, Some(index));
                    });
                });
                ui.data_mut(|d| d.insert_temp(super::fade_lista::id_altura(), ui.min_rect().height()));
            });
        // v0.1.6: abrir outra conversa vira a página (a mesma folha, outro capítulo da conversa).
        let folha = movimento::folha_por_chave(ui.ctx(), Id::new("t3-folha-da-conversa"), Id::new(&thread.id).value());
        egui::CentralPanel::default().frame(Frame::new().fill(c_paper())).show_inside(ui, |ui| {
            ui.multiply_opacity(folha.alfa);
            movimento::deslocar(ui, folha.dx, |ui| self.t3_timeline(ui, index));
        });
    }

    // ------------------------------------------------------------------------------------------------------------
    // Compositor
    // ------------------------------------------------------------------------------------------------------------

    pub(in crate::desktop) fn stop_run(&mut self, index: usize) {
        self.t3.estado.anotar_parada(&self.threads[index].id);
        self.t3.cadeias.remove(&self.threads[index].id); // Parar encerra também a cadeia entre as IAs
        let thread = &self.threads[index];
        if let Some(session) = self.runs.get(&thread.id).and_then(|run| run.session.as_ref()) {
            session.cancel();
            return;
        }
        self.runs.remove(&thread.id);
        self.cb.bg.abrindo.remove(&thread.id);
        if let Some(message) = self.threads[index].messages.last_mut() {
            message.ok = Some(false);
            let note = "Parado por você.";
            if !message.text.is_empty() {
                message.text.push_str("\n\n");
            }
            message.text.push_str(note);
        }
        self.save_threads();
    }

    pub(in crate::desktop) fn approval_ui(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let Some(session) = self.runs.get(&id).and_then(|run| run.session.as_ref()) else { return; };
        let Some(approval) = session.approval() else {
            if self.runs.get(&id).is_some_and(|run| run.verifying) {
                ui.label(bold("Verificando o resultado…", tipo::SECUNDARIO, c_destaque_texto()));
            }
            return;
        };
        let mut decision = None;
        // Pedido de aprovação como o `ComposerPendingApprovalActions` do t3code: cartão acima do compositor, o comando
        // em mono e a ação principal destacada (antes os dois botões tinham o mesmo peso).
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CARTAO).inner_margin(margem(espaco::L, espaco::M)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(bold(format!("Autorizar {}?", approval.tool), tipo::CORPO, c_ink()));
            egui::ScrollArea::vertical().id_salt((&id, &approval.id)).max_height(140.0).show(ui, |ui| {
                ui.label(RichText::new(&approval.detail).monospace().size(tipo::MONO));
            });
            ui.horizontal(|ui| {
                if primary(ui, "Autorizar uma vez").clicked() { decision = Some(true); }
                if secondary(ui, "Recusar").clicked() { decision = Some(false); }
            });
        });
        ui.add_space(espaco::S);
        if let Some(decision) = decision
            && let Err(error) = session.decide(&approval.id, decision)
        { self.notice(error, true); }
    }

    pub(in crate::desktop) fn verification_menu(&mut self, ui: &mut Ui, index: Option<usize>, running: bool) {
        let id = index.map(|i| self.threads[i].id.clone()).unwrap_or_default();
        let active = index.map(|i| &self.threads[i].verify_command).unwrap_or(&self.t3.new_verify_command).clone();
        let label = if active.is_empty() { "Configurar verificação" } else { "Comando de verificação" };
        ui.menu_button(label, |ui| {
            ui.set_min_width(330.0);
            ui.label("Executa na pasta da conversa antes de concluir. O comando pode ler a resposta pelo stdin.");
            if self.t3.verify_edit.as_ref().is_none_or(|(owner, _)| owner != &id) {
                let command = if active.is_empty() { String::new() } else { serde_json::to_string(&active).unwrap_or_default() };
                self.t3.verify_edit = Some((id, command));
            }
            let (_, draft) = self.t3.verify_edit.as_mut().expect("editor inicializado");
            ui.add_enabled(!running, egui::TextEdit::singleline(draft).margin(Margin::symmetric(10, 7)).desired_width(330.0)
                .hint_text("[\"cargo\",\"test\",\"--locked\"]"));
            let parsed = crate::verify::parse_command(draft);
            if let Err(error) = &parsed { ui.label(error); }
            if ui.add_enabled(!running && parsed.is_ok(), egui::Button::new("Salvar")).clicked()
                && let Ok(command) = parsed
            {
                if let Some(index) = index {
                    self.threads[index].verify_command = command;
                    self.save_threads();
                } else {
                    self.t3.new_verify_command = command;
                }
                ui.close();
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/conversa-com-indice-velho-derruba-o-app.rs"]
mod conversa_com_indice_velho_derruba_o_app;
