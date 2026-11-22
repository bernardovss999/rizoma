//! O medidor de contexto e o desfazer de um turno pelo ponto de restauração.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ThreadDetailsUsage.tsx, orchestration-v2/CheckpointService.ts).

use super::*;

impl Desktop {
    /// "Desfazer este turno": volta a pasta ao ponto tirado antes dele (pede confirmação com um segundo clique).
    pub(in crate::desktop) fn revert_button(&mut self, ui: &mut Ui, index: usize, at: usize) {
        let thread = &self.threads[index];
        let Some(message) = thread.messages.get(at) else { return };
        if message.checkpoint.is_empty() || message.reverted || message.ok.is_none() || self.runs.contains_key(&thread.id) {
            return;
        }
        let key = format!("{}#{at}", thread.id);
        let confirming = self.ag.revert_confirm.as_deref() == Some(key.as_str());
        let label = if confirming { "Confirmar: desfazer?" } else { "Desfazer este turno" };
        if super::t3::ghost_button(ui, Icon::Refresh, label).on_hover_text("Volta os arquivos da pasta ao ponto de antes deste turno. Arquivos novos do agente saem; o índice do git não muda.").clicked() {
            if confirming {
                self.ag.revert_confirm = None;
                self.revert_turn(&ui.ctx().clone(), index, at);
            } else {
                self.ag.revert_confirm = Some(key);
            }
        }
    }

    pub(in crate::desktop) fn revert_turn(&mut self, ctx: &egui::Context, index: usize, at: usize) {
        if let Err(msg) = self.threads[index].pode_restaurar_arquivos(&self.threads) {
            self.notice(msg, true);
            return;
        }
        let (id, cwd, point) = {
            let t = &self.threads[index];
            (t.id.clone(), t.cwd.clone(), t.messages[at].checkpoint.clone())
        };
        self.notice("Desfazendo o turno…", false);
        // O git e os arquivos da pasta (Drive) ficam fora da thread da janela.
        self.background(ctx, move || crate::t3::checkpoint::restore(std::path::Path::new(&cwd), &point), move |d, result| {
            let Some(index) = d.thread_index(&id) else { return };
            match result {
                Ok(removed) => {
                    let thread = &mut d.threads[index];
                    if let Some(message) = thread.messages.get_mut(at) {
                        message.reverted = true;
                    }
                    let extra = if removed > 0 { format!(" {removed} arquivo(s) novo(s) do agente saíram.") } else { String::new() };
                    thread.messages.push(Message { role: Role::Note, text: format!("Turno desfeito: a pasta voltou ao ponto de antes dele.{extra}"), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
                    thread.notice_next = "Observação: desfiz as alterações de arquivo do seu turno anterior; a pasta voltou ao estado de antes dele. Confira os arquivos antes de continuar.".into();
                    thread.adds = 0;
                    thread.dels = 0;
                    d.save_threads();
                    d.notice("Turno desfeito.", false);
                }
                Err(error) => d.notice(format!("Não desfiz: {error}"), true),
            }
        });
    }

    /// Anel do contexto em uso, no compositor (o medidor do t3code). Clique abre o Uso.
    pub(in crate::desktop) fn context_ring(&mut self, ui: &mut Ui, index: Option<usize>) {
        let Some(i) = index else { return };
        let Some(last) = self.threads[i].messages.iter().rev().find(|m| m.role == Role::Agent && m.context_used > 0) else { return };
        let window = if last.context_window > 0 { last.context_window } else { limits::default_context_window(&last.model).unwrap_or(0) };
        let Some((pct, tone)) = limits::context_level(last.context_used, window) else { return };
        // Controle fantasma de 28 px (`ComposerControl` do t3code): a camada neutra no hover e o anel no meio.
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(altura::CONTROLE), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
        ui.painter().rect_filled(rect, raio::CONTROLE, camada(estado::HOVER, hover));
        let shown = ui.ctx().animate_value_with_time(response.id.with("v"), pct as f32, if motion::get(ui.ctx()).on { 0.5 } else { 0.0 });
        // Como a barra de uso do T3: neutro até 80%, depois aviso e erro.
        let color = match tone {
            2 => c_perigo(),
            1 => c_aviso(),
            _ => c_ink().gamma_multiply(0.8),
        };
        let c = rect.center();
        ui.painter().circle_stroke(c, 7.0, Stroke::new(2.0_f32, c_muted().gamma_multiply(0.3)));
        let steps = 40;
        let end = shown / 100.0 * std::f32::consts::TAU;
        let points: Vec<egui::Pos2> = (0..=steps).map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + end * k as f32 / steps as f32;
            c + vec2(a.cos(), a.sin()) * 7.0
        }).collect();
        if shown > 0.5 {
            ui.painter().add(egui::Shape::line(points, Stroke::new(2.0_f32, color)));
        }
        let response = response.on_hover_text(format!(
            "Contexto: {:.0}% usado · {} de {} tokens{}",
            pct,
            limits::tokens_short(last.context_used),
            limits::tokens_short(window),
            if tone > 0 { " · perto do limite: o CLI compacta sozinho, ou use /compactar" } else { "" }
        ));
        if response.clicked() {
            self.open_overlay(ui.ctx(), Overlay::Uso);
        }
    }

    /// A entrada de cada mensagem nova: sobe e aparece (as que já estavam na tela ao abrir a thread não animam).
    pub(in crate::desktop) fn appear(&mut self, ui: &mut Ui, thread: &str, key: &str) -> f32 {
        let m = motion::get(ui.ctx());
        if !m.on {
            return 1.0;
        }
        let first_view = self.ag.seen_threads.insert(thread.to_owned());
        let at = *self.ag.seen.entry(key.to_owned()).or_insert(if first_view { -100.0 } else { m.now });
        // v0.1.6 (capítulo II, "texto entra como tinta que seca"): aparece mais devagar e assenta sem tranco.
        let t = movimento::sai(progress(m.now, at, 0.5));
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        t
    }

    /// Marca as mensagens de uma thread como já vistas (ao abrir uma thread com histórico).
    pub(in crate::desktop) fn mark_seen(&mut self, thread: &Thread) {
        if self.ag.seen_threads.insert(thread.id.clone()) {
            for at in 0..thread.messages.len() {
                self.ag.seen.insert(format!("{}#{at}", thread.id), -100.0);
            }
        }
    }
}
