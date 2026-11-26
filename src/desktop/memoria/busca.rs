//! A caixa de busca única e o estado de cada fonte (Vault e AI Memory).

use super::*;
use crate::desktop::visual;
use crate::tema::c_visual;

impl Desktop {
    /// A caixa de busca do vídeo (q_081–083): 44 px, raio 12, fundo de campo sem contorno, a lupa em cinza, a busca em
    /// 18 px e, à direita, "Memória · 5 resultados" (ou a tecla Enter antes de buscar). Enter procura também no texto
    /// completo; a fonte (Tudo, Obsidian, AI Memory) fica no segmentado da barra da página. `resultados` = quantos a
    /// busca atual mostra (`None` sem busca).
    pub(in crate::desktop) fn memoria_search(&mut self, ui: &mut Ui, resultados: Option<usize>) {
        let v = c_visual();
        let largura = ui.available_width();
        let (caixa, _) = ui.allocate_exact_size(vec2(largura, 44.0), Sense::hover());
        let foco_id = ui.id().with("memoria-busca");
        let focado = ui.memory(|m| m.has_focus(foco_id));
        let foco = motion::toggle(ui.ctx(), foco_id.with("anel"), focado, estado::TRANSICAO);
        ui.painter().rect_filled(caixa, 12, v.campo);
        if foco > 0.0 {
            ui.painter().rect_stroke(caixa, 12, Stroke::new(1.0_f32, v.campo_contorno.gamma_multiply(foco)), StrokeKind::Inside);
        }
        icon(ui.painter(), Rect::from_center_size(pos2(caixa.left() + 22.0, caixa.center().y), Vec2::splat(17.0)), Icon::Search, v.texto_2);
        // À direita: a contagem (ou a tecla Enter) e o ✕ que limpa a busca.
        let carregando = self.pending.is_some();
        let direita_txt = match resultados {
            Some(1) => "Memória · 1 resultado".to_owned(),
            Some(n) => format!("Memória · {n} resultados"),
            None => String::new(),
        };
        let mut x_direita = caixa.right() - 16.0;
        let mut limpar = false;
        if resultados.is_some() {
            let x = Rect::from_center_size(pos2(x_direita - 10.0, caixa.center().y), Vec2::splat(24.0));
            let r = ui.interact(x, foco_id.with("limpar"), Sense::click());
            let h = motion::toggle(ui.ctx(), r.id.with("h"), r.hovered(), estado::TRANSICAO);
            ui.painter().circle_filled(x.center(), 12.0, v.elevado.gamma_multiply(h));
            icon(ui.painter(), Rect::from_center_size(x.center(), Vec2::splat(14.0)), Icon::Close, mix(v.texto_3, v.texto, h));
            limpar = labeled(r.on_hover_text("Limpar busca"), "Limpar busca").clicked();
            x_direita -= 34.0;
        }
        if !direita_txt.is_empty() {
            let r = ui.painter().text(pos2(x_direita, caixa.center().y), Align2::RIGHT_CENTER, &direita_txt, font(13.5, "dm"), v.texto_2);
            x_direita = r.left() - 10.0;
            if carregando {
                visual::giro(ui.painter(), pos2(x_direita - 6.0, caixa.center().y), 6.0, v.texto_2);
                x_direita -= 20.0;
            }
        } else {
            let tecla = Rect::from_min_size(pos2(x_direita - 46.0, caixa.center().y - 11.0), vec2(46.0, 22.0));
            visual::pintar_tecla(ui.painter(), tecla, "Enter");
            x_direita = tecla.left() - 10.0;
        }
        let campo = Rect::from_min_max(pos2(caixa.left() + 42.0, caixa.top()), pos2(x_direita, caixa.bottom()));
        let edit = ui.put(
            campo,
            egui::TextEdit::singleline(&mut self.query)
                .id(foco_id)
                .frame(false)
                .font(font(18.0, "dm"))
                .text_color(v.texto)
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(0, 8))
                .hint_text(RichText::new("Buscar notas e memórias").font(font(18.0, "dm")).color(v.placeholder))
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
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter && !self.query.trim().is_empty() {
            let query = self.query.clone();
            self.search(ui.ctx(), query);
        }
        if limpar {
            self.query.clear();
            self.acervo_filter.text.clear();
            self.hits = None;
        }
    }

    /// O estado de cada fonte numa linha, com as ações à direita (a barra de ferramentas da lista). O estado se diz pela
    /// forma: ponto branco = ligado, anel = ainda não.
    pub(in crate::desktop) fn memoria_sources(&mut self, ui: &mut Ui, notes: usize, full: bool) {
        let v = c_visual();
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
        let mut new_note = false;
        let mut new_memory = false;
        let mut new_project = false;
        let mut open_card = false;
        let projects = self.projects.clone();
        let mut chosen = self.project.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::S;
            let ponto = |ui: &mut Ui, ok: bool| {
                let (r, _) = ui.allocate_exact_size(vec2(8.0, visual::medida::CHIP), Sense::hover());
                if ok {
                    ui.painter().circle_filled(r.center(), 3.0, v.texto);
                } else {
                    ui.painter().circle_stroke(r.center(), 3.0, Stroke::new(1.2_f32, v.texto_3));
                }
            };
            ponto(ui, obsidian_ok);
            ui.label(RichText::new(format!("Obsidian · {}", obsidian_state.replace("Conectado · ", ""))).font(font(12.5, "dm")).color(v.texto_2));
            ui.add_space(espaco::S);
            ponto(ui, self.engine_version.is_some());
            ui.label(RichText::new("AI Memory").font(font(12.5, "dm")).color(v.texto_2)).on_hover_text(&memory_state);
            let label = projects.iter().find(|p| p.id == chosen).map(|p| p.title.clone()).unwrap_or_else(|| chosen.clone());
            egui::ComboBox::from_id_salt("mem-projeto").selected_text(RichText::new(label).font(font(12.5, "dm"))).width(150.0).show_ui(ui, |ui| {
                for p in &projects {
                    ui.selectable_value(&mut chosen, p.id.clone(), &p.title);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = espaco::S;
                if visual::chip(ui, Some(Icon::Plus), "Projeto").clicked() {
                    new_project = true;
                }
                if visual::chip(ui, Some(Icon::Plus), "Memória").on_hover_text("Guarda uma memória no projeto escolhido.").clicked() {
                    new_memory = true;
                }
                if visual::chip(ui, Some(Icon::Plus), "Nota").on_hover_text("Cria uma nota na entrada do vault.").clicked() {
                    new_note = true;
                }
                if visual::chip(ui, None, "Ficha").on_hover_text("Abre a ficha do projeto escolhido.").clicked() {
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
