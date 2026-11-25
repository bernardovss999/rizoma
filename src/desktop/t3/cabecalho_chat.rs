//! O cabeçalho da conversa (`chat/ChatHeader.tsx`): botão da barra lateral, menu "Abrir em" e ações do cabeçalho.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ChatHeader.tsx).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn sidebar_toggle(&mut self, ui: &mut Ui) {
        if !self.t3.side_open {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            icon(ui.painter(), rect.shrink(6.0), Icon::Sidebar, if response.hovered() { c_ink() } else { c_muted() });
            if response.on_hover_text("Mostrar a barra lateral (Ctrl+B)").clicked() {
                self.t3.side_open = true;
            }
        }
        // v0.2.1: sem as setas de voltar/avançar no cabeçalho (o Bernardo: "barrinha sem sentido"). Alt+← e Alt+→
        // continuam andando no histórico de visões.
    }

    /// Voltar e avançar do cabeçalho (`WorkspacePageHeader.tsx`, `navigationHistory.ts`): setas de 30 px, apagadas sem destino.
    #[allow(dead_code)]
    fn nav_buttons(&mut self, ui: &mut Ui) {
        for forward in [false, true] {
            let enabled = if forward { self.t3.side.nav.can_forward() } else { self.t3.side.nav.can_back() };
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            let color = if !enabled { c_muted().gamma_multiply(0.4) } else if response.hovered() { c_ink() } else { c_muted() };
            let (c, d) = (rect.center(), 5.5_f32);
            let dir = if forward { 1.0 } else { -1.0 };
            let stroke = Stroke::new(1.6_f32, color);
            let p = ui.painter();
            p.line_segment([pos2(c.x - dir * d, c.y), pos2(c.x + dir * d, c.y)], stroke);
            p.line_segment([pos2(c.x + dir * d, c.y), pos2(c.x + dir * (d - 4.5), c.y - 4.5)], stroke);
            p.line_segment([pos2(c.x + dir * d, c.y), pos2(c.x + dir * (d - 4.5), c.y + 4.5)], stroke);
            let tip = if forward { format!("Avançar ({})", self.t3.keys.label_for("navigation.forward")) } else { format!("Voltar ({})", self.t3.keys.label_for("navigation.back")) };
            if labeled(response.on_hover_text(tip), if forward { "Ir para a visão seguinte" } else { "Ir para a visão anterior" }).clicked() && enabled {
                self.nav_step(forward);
            }
        }
    }

    /// O conteúdo do menu "Abrir em" (terminal com o CLI, Claude interativo, Explorador, caminho da pasta).
    pub(in crate::desktop) fn open_in_menu(&mut self, ui: &mut Ui, thread: &Thread) {
        ui.set_min_width(250.0);
        let opened = match &thread.target {
            Target::Cli { label } | Target::Agent { cli: label, .. } => Some(label.clone()),
            Target::Bot { .. } => None,
        };
        if let Some(label) = opened
            && let Some(Harness { delivery: harness::Delivery::Cli { exe, style }, .. }) = self.harnesses.iter().find(|h| h.label == label).cloned()
        {
            // Com texto no compositor, o terminal abre a sessão interativa já com o pedido.
            let request = self.composer.trim().to_owned();
            let text = if request.is_empty() { format!("Terminal com {label}") } else { format!("Terminal com {label}, já com o pedido") };
            if ui.button(text).clicked() {
                let dir = std::path::PathBuf::from(&thread.cwd);
                let prompt = (!request.is_empty()).then(|| crate::threads::prompt_with(&request, &self.contexts, &crate::t3::composer::mentions(&request), &thread.project));
                // Abrir processo com a pasta no Drive pode demorar: fora da thread da janela.
                let ok = format!("{label} abriu num terminal novo.");
                self.background(ui.ctx(), move || {
                    match &prompt {
                        None => harness::open_cli(&exe, &dir),
                        Some(prompt) => harness::launch_cli(&exe, style, prompt, &dir),
                    }
                    .map_err(|e| e.to_string())
                }, move |d, result| match result {
                    Ok(()) => d.notice(ok, false),
                    Err(error) => d.notice(error, true),
                });
                ui.close();
            }
        }
        // A mesma conversa no Claude interativo: você digita no TUI de verdade, na mesma sessão.
        if let (Target::Cli { label } | Target::Agent { cli: label, .. }, Some(session)) = (&thread.target, &thread.session)
            && label == "Claude Code"
            && let Some(exe) = self.claude_exe()
            && ui.button("Continuar esta conversa no Claude interativo (TUI)")
                .on_hover_text("Abre o Claude Code num terminal com --resume desta sessão e a conta da thread. Em medições publicadas (futin/claude-agents-dashboard#143), o uso interativo consumiu menos da janela de 5 horas por token que o headless.")
                .clicked()
        {
            let env = self.account_env(&thread);
            let (dir, session) = (std::path::PathBuf::from(&thread.cwd), session.clone());
            self.background(ui.ctx(), move || harness::resume_cli(&exe, &dir, &session, &env).map_err(|e| e.to_string()), |d, result| match result {
                Ok(()) => d.notice("O Claude interativo abriu num terminal novo, na mesma sessão.", false),
                Err(error) => d.notice(error, true),
            });
            ui.close();
        }
        if ui.button("Explorador de arquivos").clicked() {
            let _ = std::process::Command::new("explorer.exe").arg(&thread.cwd).spawn();
            ui.close();
        }
        if !thread.worktree_from.is_empty() {
            ui.label(bold("Worktree Git", 12.5, c_destaque_texto())).on_hover_text(&thread.worktree_from);
        }
        if ui.button("Copiar o caminho da pasta").clicked() {
            ui.ctx().copy_text(thread.cwd.clone());
            ui.close();
        }
    }

    /// Faz uma ação do cabeçalho da conversa (pílula ou item do menu "…").
    pub(in crate::desktop) fn header_action(&mut self, ctx: &egui::Context, index: usize, action: HeaderAction) {
        match action {
            HeaderAction::Diff => self.run_action(ctx, Action::ToggleDiff),
            HeaderAction::Terminal => self.run_action(ctx, Action::ToggleTerminal),
            HeaderAction::Git => self.open_git(ctx, index),
            HeaderAction::Preview => self.open_preview(ctx, index),
            HeaderAction::Interactive => self.open_interactive_preview(ctx, index),
            HeaderAction::Capture => self.open_capture(ctx, index),
            HeaderAction::OpenIn => {}
        }
    }

    /// Botões do cabeçalho da conversa, como no `ChatHeader` do T3 Code: as ações principais em pílula (Diff, Terminal,
    /// Commit e PR, Abrir em, nessa prioridade) e o resto no menu "…". Com pouca largura, as pílulas que não cabem
    /// também vão para o menu, e o título nunca fica coberto. `room` é a largura que os botões podem ocupar.
    pub(in crate::desktop) fn chat_buttons(&mut self, ui: &mut Ui, index: usize, thread: &Thread, room: f32) {
        ui.spacing_mut().item_spacing = vec2(HEADER_GAP, 6.0);
        let bot = matches!(thread.target, Target::Bot { .. });
        let diff_label = if thread.adds + thread.dels > 0 { format!("Diff  +{} −{}", thread.adds, thread.dels) } else { "Diff".to_owned() };
        let actions = HeaderAction::for_thread(bot);
        let widths: Vec<f32> = actions.pills.iter().map(|a| pill_width(ui, if *a == HeaderAction::Diff { &diff_label } else { a.label() })).collect();
        let shown = header_fit(room, &widths);
        let overflow: Vec<HeaderAction> = actions.pills[shown..].iter().rev().chain(actions.menu.iter()).copied().collect();
        // Da direita para a esquerda: "…" na ponta, depois Diff, Terminal, Commit e PR, Abrir em.
        if !overflow.is_empty() {
            let more = more_button(ui);
            Popup::menu(&more).align(RectAlign::BOTTOM_END).gap(6.0).show(|ui| {
                ui.set_min_width(220.0);
                for action in &overflow {
                    if *action == HeaderAction::OpenIn {
                        ui.menu_button("Abrir em", |ui| self.open_in_menu(ui, thread));
                    } else if ui.button(action.label()).on_hover_text(action.hint()).clicked() {
                        self.header_action(ui.ctx(), index, *action);
                        ui.close();
                    }
                }
            });
        }
        for action in &actions.pills[..shown] {
            let active = match action {
                HeaderAction::Diff => self.t3.diff_open,
                HeaderAction::Terminal => self.t3.term_open,
                HeaderAction::Git => self.ag.overlay == Some(super::agentico::Overlay::Git),
                _ => false,
            };
            let label = if *action == HeaderAction::Diff { diff_label.as_str() } else { action.label() };
            let response = pill_button(ui, action.icon(), label, active).on_hover_text(action.hint());
            if *action == HeaderAction::OpenIn {
                Popup::menu(&response).align(RectAlign::BOTTOM_END).gap(6.0).show(|ui| {
                    ui.set_min_width(250.0);
                    self.open_in_menu(ui, thread);
                });
            } else if response.clicked() {
                self.header_action(ui.ctx(), index, *action);
            }
        }
        self.botao_automacoes_da_conversa(ui, &thread.id);
    }
}
