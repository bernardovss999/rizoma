//! O Início e os títulos dos projetos na barra lateral (`Sidebar.tsx`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/Sidebar.tsx).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn home(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        self.t3_shortcuts(ui.ctx());
        self.keys_window(ui.ctx());
        let current = self.current_index();
        let cwd = current.map(|i| self.threads[i].cwd.clone()).unwrap_or_else(|| self.cwd.clone());
        self.poll_git(ui.ctx(), &cwd);
        // Barra lateral, terminal e diff deslizam ao abrir e fechar (a duração vem de `style.animation_time`).
        egui::SidePanel::left("t3-barra")
            .resizable(true)
            .show_separator_line(false)
            .default_width(284.0)
            .width_range(236.0..=380.0)
            .frame(Frame::new().fill(crate::tema::c_sidebar()).inner_margin(Margin { left: 14, right: 12, top: 16, bottom: 8 }))
            .show_animated_inside(ui, self.t3.side_open && !sidebar_yields_to_diff(ui.ctx().screen_rect().width(), self.t3.diff_open && current.is_some()), |ui| self.t3_sidebar(ui));
        // O terminal nunca come o lugar do cabeçalho e do compositor (≈ 300 px): em 860×620 ele cobria o enviar.
        let limit = (ui.available_height() * 0.7).min(ui.available_height() - 300.0);
        self.t3.term_height = self.t3.term_height.min(limit).max(120.0);
        egui::TopBottomPanel::bottom("t3-terminal")
            .resizable(false)
            .show_separator_line(false)
            .exact_height(self.t3.term_height)
            .frame(Frame::new().fill(crate::tema::c_sidebar()).inner_margin(Margin { left: 18, right: 14, top: 10, bottom: 10 }))
            .show_animated_inside(ui, self.t3.term_open, |ui| self.t3_terminal_abas(ui, &cwd));
        let (diff_min, diff_max) = diff_width_range(ui.available_width());
        egui::SidePanel::right("t3-diff")
            .resizable(true)
            .default_width(470.0f32.clamp(diff_min, diff_max))
            .width_range(diff_min..=diff_max)
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin { left: 16, right: 14, top: 14, bottom: 8 }))
            .show_animated_inside(ui, self.t3.diff_open && current.is_some(), |ui| {
                if let Some(index) = current {
                    self.t3_diff(ui, index);
                }
            });
        egui::CentralPanel::default().frame(Frame::new().fill(c_paper())).show_inside(ui, |ui| match current {
            Some(index) => self.t3_chat(ui, index),
            None => self.t3_draft(ui),
        });
        self.t3_palette(ui.ctx());
        self.overlay_ui(ui.ctx(), area);
    }

    // ------------------------------------------------------------------------------------------------------------
    // Barra lateral
    // ------------------------------------------------------------------------------------------------------------

    pub(in crate::desktop) fn poll_project_titles(&mut self, ctx: &egui::Context) {
        if self.t3.project_titles_loaded {
            return;
        }
        self.t3.project_titles_loaded = true;
        let Some(local) = &self.local else { return };
        let path = local.data_path("projetos-nomes.json");
        self.t3.project_title_busy = true;
        self.cb.bg.spawn(ctx, move || crate::projetos::load_titles(&path), Self::finish_project_titles);
    }

    pub(in crate::desktop) fn finish_project_titles(&mut self, result: std::result::Result<crate::projetos::Titles, String>) {
        self.t3.project_title_busy = false;
        match result {
            Ok(titles) => {
                self.t3.project_titles = titles;
                self.apply_project_titles();
            }
            Err(error) => self.notice(format!("Não foi possível carregar ou salvar os nomes dos projetos: {error}"), true),
        }
    }

    pub(in crate::desktop) fn apply_project_titles(&mut self) {
        for project in &mut self.projects {
            if let Some(title) = self.t3.project_titles.get(&project.id) {
                project.title.clone_from(title);
            }
        }
    }
}
