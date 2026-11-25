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
        // Barra lateral, terminal e diff deslizam ao abrir e fechar com o conteúdo à vista (v0.1.6, `movimento::gaveta`;
        // o `show_animated_inside` do egui mostrava um painel vazio durante a animação).
        // Largura do t3code (256 px). O máximo acompanha a janela: na mínima (860 px) a barra não passa de ~30% e a
        // conversa fica com o resto (antes 284 px fixos, um terço da janela).
        let janela = ui.ctx().screen_rect().width();
        let faixa_da_barra = largura::BARRA_LATERAL_MIN..=largura_maxima_da_barra(janela);
        let guardada = self.t3.side.prefs.sidebar_width;
        let largura_inicial = if guardada > 0.0 { guardada.clamp(*faixa_da_barra.start(), *faixa_da_barra.end()) } else { largura::BARRA_LATERAL };
        let barra = egui::SidePanel::left("t3-barra")
            .resizable(true)
            .show_separator_line(false)
            .default_width(largura_inicial)
            .width_range(faixa_da_barra.clone())
            .frame(Frame::new().fill(crate::tema::c_sidebar()).inner_margin(Margin { left: espaco::M as i8, right: espaco::M as i8, top: espaco::M as i8, bottom: espaco::S as i8 }));
        self.forja_sincronizar(); // ENCAIXE v021-bugs
        let na_forja = self.tela_da_forja().is_some();
        let barra_aberta = self.t3.side_open && !sidebar_yields_to_diff(ui.ctx().screen_rect().width(), self.t3.diff_open && current.is_some() && !na_forja);
        movimento::gaveta_lateral(ui, barra, Id::new("t3-barra"), movimento::Lado::Esquerda, barra_aberta, largura_inicial, faixa_da_barra, |ui| self.t3_sidebar(ui));
        if barra_aberta && !ui.ctx().input(|i| i.pointer.any_down()) {
            if let Some(estado) = egui::containers::panel::PanelState::load(ui.ctx(), Id::new("t3-barra")) {
                let largura = estado.rect.width();
                if crate::t3::navegacao::width_changed(self.t3.side.prefs.sidebar_width, largura) {
                    self.t3.side.prefs.sidebar_width = largura;
                    self.save_nav_prefs();
                }
            }
        }
        // ENCAIXE v021-bugs: as telas de PRs e issues ocupam a área da conversa (sem terminal nem painel direito).
        if self.tela_da_forja().is_some() {
            egui::CentralPanel::default().frame(Frame::new().fill(c_paper())).show_inside(ui, |ui| self.forja_pagina(ui));
            self.t3_palette(ui.ctx());
            self.overlay_ui(ui.ctx(), area);
            return;
        }
        // O terminal nunca come o lugar do cabeçalho e do compositor (≈ 300 px): em 860×620 ele cobria o enviar.
        let limit = (ui.available_height() * 0.7).min(ui.available_height() - 300.0);
        self.t3.term_height = self.t3.term_height.min(limit).max(120.0);
        let terminal = egui::TopBottomPanel::bottom("t3-terminal")
            .resizable(false)
            .show_separator_line(false)
            .exact_height(self.t3.term_height)
            .frame(Frame::new().fill(crate::tema::c_sidebar()).inner_margin(Margin { left: 18, right: 14, top: 10, bottom: 10 }));
        let altura_do_terminal = self.t3.term_height;
        movimento::gaveta_de_baixo(ui, terminal, Id::new("t3-terminal"), altura_do_terminal, self.t3.term_open, |ui| self.t3_terminal_abas(ui, &cwd));
        let (diff_min, diff_max) = diff_width_range(ui.available_width());
        let diff = egui::SidePanel::right("t3-diff")
            .resizable(true)
            .default_width(470.0f32.clamp(diff_min, diff_max))
            .width_range(diff_min..=diff_max)
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin { left: 16, right: 14, top: 14, bottom: 8 }));
        movimento::gaveta_lateral(ui, diff, Id::new("t3-diff"), movimento::Lado::Direita, self.t3.diff_open && current.is_some(), 470.0f32.clamp(diff_min, diff_max), diff_min..=diff_max, |ui| {
            if let Some(index) = current {
                self.t3_painel_direito(ui, index);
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

/// O máximo da barra lateral numa janela de `janela` px: 30% dela, entre o mínimo e o máximo da biblioteca. O egui
/// encaixa a largura guardada nessa faixa a cada quadro, então a barra encolhe sozinha quando a janela encolhe.
pub(in crate::desktop) fn largura_maxima_da_barra(janela: f32) -> f32 {
    (janela * 0.30).clamp(largura::BARRA_LATERAL_MIN, largura::BARRA_LATERAL_MAX)
}

#[cfg(test)]
mod testes_da_barra {
    use super::*;

    #[test]
    fn barra_lateral_cede_espaco_na_janela_minima() {
        let minima = largura_maxima_da_barra(860.0);
        assert!(minima >= largura::BARRA_LATERAL, "o padrão do T3 cabe na janela mínima: {minima}");
        assert!(860.0 - minima >= 600.0, "a conversa fica com pelo menos 600 px na janela mínima: {minima}");
        assert_eq!(largura_maxima_da_barra(1920.0), largura::BARRA_LATERAL_MAX, "janela grande: o máximo de sempre");
        assert_eq!(largura_maxima_da_barra(300.0), largura::BARRA_LATERAL_MIN, "nunca abaixo do mínimo");
    }
}
