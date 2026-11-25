//! A caixa de busca única e o estado de cada fonte (Vault e AI Memory).

use super::*;

impl Desktop {
    /// A caixa de busca no desenho do T3 (campo de 36 px com a lupa dentro, fundo um degrau acima do papel). Enter
    /// procura também no texto completo; a fonte (Tudo, Obsidian, AI Memory) fica no segmentado da barra da página.
    /// v0.2.1: sem o botão branco "Buscar", sem os chips "Procurar em" repetidos e sem a frase explicando a busca
    /// (ela foi para a dica do campo).
    pub(in crate::desktop) fn memoria_search(&mut self, ui: &mut Ui) {
        let largura = ui.available_width();
        let (caixa, _) = ui.allocate_exact_size(vec2(largura, 36.0), Sense::hover());
        let foco_id = ui.id().with("memoria-busca");
        let focado = ui.memory(|m| m.has_focus(foco_id));
        ui.painter().rect_filled(caixa, raio::CONTROLE, mix(c_paper(), c_ink(), 0.04));
        ui.painter().rect_stroke(caixa, raio::CONTROLE, Stroke::new(1.0_f32, if focado { c_muted().gamma_multiply(0.7) } else { c_line() }), StrokeKind::Inside);
        icon(ui.painter(), Rect::from_center_size(pos2(caixa.left() + 18.0, caixa.center().y), Vec2::splat(icone::PADRAO - 1.0)), Icon::Search, c_muted());
        let campo = Rect::from_min_max(pos2(caixa.left() + 36.0, caixa.top()), pos2(caixa.right() - 80.0, caixa.bottom()));
        let edit = ui.put(
            campo,
            egui::TextEdit::singleline(&mut self.query)
                .id(foco_id)
                .frame(false)
                .font(FontId::proportional(tipo::CORPO))
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(0, 8))
                .hint_text("Buscar notas e memórias")
                .desired_width(campo.width()),
        );
        let dica = self.semantic_line();
        let edit = edit.on_hover_text(format!("{dica} Enter busca também dentro do texto completo."));
        if edit.changed() {
            self.acervo_filter.text = self.query.clone();
            self.acervo_show = 40;
            // O resultado do texto completo era de outra busca.
            self.hits = None;
        }
        // A tecla à direita, como o atalho da busca do T3.
        let tecla = Rect::from_min_size(pos2(caixa.right() - 62.0, caixa.center().y - 10.0), vec2(52.0, 20.0));
        ui.painter().rect_stroke(tecla, raio::SELO, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
        ui.painter().text(tecla.center(), Align2::CENTER_CENTER, "Enter", font(tipo::SELO, "dm"), c_muted());
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter && !self.query.trim().is_empty() {
            let query = self.query.clone();
            self.search(ui.ctx(), query);
        }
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
        let _ = full;
        // v0.2.1: uma linha só, sempre (antes, dois cartões grandes explicando o que é cada fonte): o estado de cada
        // uma à esquerda e as ações à direita, como a barra de ferramentas de uma lista do T3.
        let mut new_note = false;
        let mut new_memory = false;
        let mut new_project = false;
        let mut open_card = false;
        let projects = self.projects.clone();
        let mut chosen = self.project.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            let ponto = |ui: &mut Ui, ok: bool| {
                let (r, _) = ui.allocate_exact_size(vec2(8.0, altura::CONTROLE), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.0, if ok { c_sucesso() } else { c_perigo() });
            };
            ponto(ui, obsidian_ok);
            ui.label(RichText::new(format!("Obsidian · {}", obsidian_state.replace("Conectado · ", ""))).size(tipo::SECUNDARIO).color(c_muted()));
            ui.add_space(espaco::S);
            ponto(ui, true);
            ui.label(RichText::new("AI Memory").size(tipo::SECUNDARIO).color(c_muted())).on_hover_text(&memory_state);
            let label = projects.iter().find(|p| p.id == chosen).map(|p| p.title.clone()).unwrap_or_else(|| chosen.clone());
            egui::ComboBox::from_id_salt("mem-projeto").selected_text(RichText::new(label).size(tipo::SECUNDARIO)).width(150.0).show_ui(ui, |ui| {
                for p in &projects {
                    ui.selectable_value(&mut chosen, p.id.clone(), &p.title);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if super::super::pagina::botao_texto(ui, Some(Icon::Plus), "Projeto", false).clicked() {
                    new_project = true;
                }
                if super::super::pagina::botao_texto(ui, Some(Icon::Plus), "Memória", false).on_hover_text("Guarda uma memória no projeto escolhido.").clicked() {
                    new_memory = true;
                }
                if super::super::pagina::botao_texto(ui, Some(Icon::Plus), "Nota", false).on_hover_text("Cria uma nota na entrada do vault.").clicked() {
                    new_note = true;
                }
                if super::super::pagina::botao_texto(ui, None, "Ficha", false).on_hover_text("Abre a ficha do projeto escolhido.").clicked() {
                    open_card = true;
                }
            });
        });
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
