//! A caixa de busca única e o estado de cada fonte (Vault e AI Memory).

use super::*;

impl Desktop {
    /// A caixa de busca única, a escolha da fonte e uma linha dizendo como a busca funciona.
    pub(in crate::desktop) fn memoria_search(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let button = 96.0;
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .font(egui::TextStyle::Heading)
                    .margin(Margin::symmetric(12, 9))
                    .hint_text("Buscar uma nota, decisão ou ideia…")
                    // `desired_width` é a área do texto: a margem (12 + 12) entra por fora e passava 7 px da janela.
                    .desired_width((ui.available_width() - button - ui.spacing().item_spacing.x - 24.0).max(120.0)),
            );
            if edit.changed() {
                self.acervo_filter.text = self.query.clone();
                self.acervo_show = 40;
                // O resultado do texto completo era de outra busca.
                self.hits = None;
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            // O botão com a altura do campo (antes 28 px ao lado de um campo de 38, desalinhado).
            ui.spacing_mut().interact_size.y = edit.rect.height();
            if (primary(ui, "Buscar").clicked() || enter) && !self.query.trim().is_empty() {
                let query = self.query.clone();
                self.search(ui.ctx(), query);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Procurar em").size(tipo::CONTROLE).color(c_muted()));
            for (scope, label) in [(0, "Obsidian e AI Memory"), (1, "Só Obsidian"), (2, "Só AI Memory")] {
                if chip(ui, label, self.mem_scope == scope).clicked() {
                    self.mem_scope = scope;
                }
            }
        });
        let how = self.semantic_line();
        ui.label(RichText::new(format!("{how} Enter busca também dentro do texto completo.")).size(tipo::SECUNDARIO).color(c_muted()));
    }

    /// O que é cada fonte e em que estado está, em uma linha. Com busca ou nota aberta, vira uma faixa compacta.
    pub(in crate::desktop) fn memoria_sources(&mut self, ui: &mut Ui, notes: usize, full: bool) {
        let obsidian_ok = self.acervo_error.is_empty() && (self.vault_ready || notes > 0);
        let obsidian_state = if !self.acervo_error.is_empty() {
            "Não consegui ler o índice do vault. Abra o Obsidian uma vez.".to_owned()
        } else if obsidian_ok {
            format!("Conectado · {notes} notas")
        } else {
            "Conferindo o vault…".to_owned()
        };
        let memory_state = match &self.engine_version {
            Some(version) => format!("Ligado (versão {version}) · {} projetos", self.projects.len()),
            None => format!("{} projetos · liga sozinho na primeira busca", self.projects.len()),
        };
        if !full {
            ui.horizontal_wrapped(|ui| {
                origin_tag(ui, &Source::Vault);
                ui.label(RichText::new(&obsidian_state).size(12.5).color(if obsidian_ok { c_muted() } else { c_perigo() }));
                ui.add_space(8.0);
                origin_tag(ui, &Source::Memory(String::new()));
                ui.label(RichText::new(&memory_state).size(12.5).color(c_muted()));
            });
            return;
        }
        let two = ui.available_width() >= 720.0;
        let mut new_note = false;
        let mut new_memory = false;
        let mut new_project = false;
        let mut open_card = false;
        let projects = self.projects.clone();
        let mut chosen = self.project.clone();
        let obsidian = |ui: &mut Ui, new_note: &mut bool| {
            card_equal(ui, "mem-fonte", |ui| {
                ui.horizontal(|ui| {
                    origin_tag(ui, &Source::Vault);
                    ui.label(bold("Seu caderno de notas", 15.0, c_ink()));
                });
                ui.label(RichText::new("As notas que você escreve no Obsidian: ideias, clientes, estudos, registros.").size(13.0).color(c_muted()));
                ui.label(RichText::new(&obsidian_state).size(13.0).color(if obsidian_ok { c_sucesso() } else { c_perigo() }));
                if small_btn(ui, "+ Nota nova").on_hover_text("Cria uma nota na entrada do vault.").clicked() {
                    *new_note = true;
                }
            });
        };
        let memory = |ui: &mut Ui, new_memory: &mut bool, new_project: &mut bool, open_card: &mut bool, chosen: &mut String| {
            card_equal(ui, "mem-fonte", |ui| {
                ui.horizontal(|ui| {
                    origin_tag(ui, &Source::Memory(String::new()));
                    ui.label(bold("O que as IAs guardam", 15.0, c_ink()));
                });
                ui.label(RichText::new("Decisões, regras e fatos de cada projeto, que o Claude e o Codex lembram nas próximas conversas.").size(13.0).color(c_muted()));
                ui.label(RichText::new(&memory_state).size(13.0).color(c_sucesso()));
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Projeto").size(13.0).color(c_muted()));
                    let label = projects.iter().find(|p| p.id == *chosen).map(|p| p.title.clone()).unwrap_or_else(|| chosen.clone());
                    egui::ComboBox::from_id_salt("mem-projeto").selected_text(label).width(190.0).show_ui(ui, |ui| {
                        for p in &projects {
                            ui.selectable_value(chosen, p.id.clone(), &p.title);
                        }
                    });
                    if small_btn(ui, "Ficha").on_hover_text("Abre a ficha do projeto.").clicked() {
                        *open_card = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if small_btn(ui, "+ Memória").on_hover_text("Guarda uma memória no projeto escolhido.").clicked() {
                        *new_memory = true;
                    }
                    if small_btn(ui, "+ Projeto").clicked() {
                        *new_project = true;
                    }
                });
            });
        };
        if two {
            ui.columns(2, |cols| {
                obsidian(&mut cols[0], &mut new_note);
                memory(&mut cols[1], &mut new_memory, &mut new_project, &mut open_card, &mut chosen);
            });
        } else {
            obsidian(ui, &mut new_note);
            ui.add_space(6.0);
            memory(ui, &mut new_memory, &mut new_project, &mut open_card, &mut chosen);
        }
        self.project = chosen;
        if new_note {
            self.draft = Some(Draft::default());
        }
        if new_memory {
            self.draft = Some(Draft { memory: true, ..Default::default() });
        }
        if new_project {
            self.new_project = Some(ProjectDraft::default());
        }
        if open_card {
            let project = self.project.clone();
            self.read(ui.ctx(), Source::Memory(project), ficha());
        }
    }
}
