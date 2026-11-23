//! Commit, push e PR pelo painel de Git da conversa (`GitManager.ts`).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn open_git(&mut self, ctx: &egui::Context, index: usize) {
        let cwd = self.threads[index].cwd.clone();
        if self.ex.git.cwd != cwd {
            self.ex.git = GitPanel { cwd, ..Default::default() };
        }
        self.ex.git.thread = self.threads[index].id.clone();
        self.ex.git.note.clear();
        self.ex.git.pr_url.clear();
        self.refresh_git_status(ctx);
        self.open_overlay(ctx, Overlay::Git);
    }

    pub(in crate::desktop) fn refresh_git_status(&mut self, ctx: &egui::Context) {
        let cwd = self.ex.git.cwd.clone();
        if cwd.is_empty() {
            return;
        }
        let (tx, wake) = (self.ex.tx.clone(), ctx.clone());
        thread::spawn(move || {
            let status = gitops::status(std::path::Path::new(&cwd));
            let _ = tx.send(Job::GitStatus(cwd, status));
            wake.request_repaint();
        });
    }

    pub(in crate::desktop) fn git_job(&mut self, ctx: &egui::Context, busy: &'static str, job: impl FnOnce(&std::path::Path) -> Job + Send + 'static) {
        if self.ex.git.busy.is_some() {
            return;
        }
        self.ex.git.busy = Some(busy);
        self.ex.git.note.clear();
        let (tx, wake, cwd) = (self.ex.tx.clone(), ctx.clone(), self.ex.git.cwd.clone());
        thread::spawn(move || {
            let _ = tx.send(job(std::path::Path::new(&cwd)));
            wake.request_repaint();
        });
    }

    /// O mesmo corpo da janela "Commit e PR", dentro da aba Git do painel direito (sem abrir a janela).
    pub(in crate::desktop) fn git_embutido(&mut self, ui: &mut Ui, index: usize) {
        let cwd = self.threads[index].cwd.clone();
        if self.ex.git.cwd != cwd {
            self.ex.git = GitPanel { cwd, ..Default::default() };
            self.ex.git.thread = self.threads[index].id.clone();
            self.refresh_git_status(ui.ctx());
        }
        self.git_body(ui);
    }

    /// O corpo da janela "Commit e PR".
    pub(in crate::desktop) fn git_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(status) = self.ex.git.status.clone() else {
            if self.ex.git.busy.is_some() || self.ex.git.note.is_empty() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Lendo o Git da pasta…").size(tipo::CORPO).color(c_muted()));
                });
            } else {
                ui.label(RichText::new(&self.ex.git.note).size(tipo::CORPO).color(c_perigo()));
            }
            return;
        };
        let branch = status.branch.clone().unwrap_or_else(|| "(HEAD destacado)".into());
        section_title(ui, "Ramo");
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&branch, tipo::CORPO, c_ink()));
            if let Some(up) = &status.upstream {
                ui.label(RichText::new(format!("→ {up} · {} à frente · {} atrás", status.ahead, status.behind)).size(tipo::CONTROLE).color(c_muted()));
            } else {
                ui.label(RichText::new("sem ramo remoto ainda").size(tipo::CONTROLE).color(c_muted()));
            }
            if status.on_default() {
                ui.label(RichText::new("· ramo principal").size(tipo::CONTROLE).color(c_aviso()));
            }
        });
        divider(ui);
        section_title(ui, &format!("Alterações ({})", status.changed.len()));
        if status.changed.is_empty() {
            gravuras::vazio(ui, gravuras::Placa::Escada, RichText::new("Nada para commit.").size(tipo::CORPO).color(c_muted()));
        } else {
            egui::ScrollArea::vertical().id_salt("git-alteracoes").max_height(110.0).show(ui, |ui| {
                for (code, path) in status.changed.iter().take(200) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{code:>2}")).monospace().size(tipo::SECUNDARIO).color(c_destaque_texto()));
                        ui.label(RichText::new(path).size(tipo::CONTROLE).color(c_ink()));
                    });
                }
            });
        }
        divider(ui);
        section_title(ui, "Mensagem do commit");
        ui.add(egui::TextEdit::singleline(&mut self.ex.git.subject).margin(Margin::symmetric(10, 7)).hint_text("Assunto (imperativo, até 72 caracteres)").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut self.ex.git.body).hint_text("Detalhes (opcional)").desired_rows(3).desired_width(f32::INFINITY));
        let busy = self.ex.git.busy;
        ui.horizontal_wrapped(|ui| {
            if outline_button(ui, Some(Icon::Bolt), "Sugerir mensagem", false).on_hover_text("Monta a mensagem a partir dos arquivos que mudaram e das linhas somadas e removidas (tudo é preparado com git add -A). Sem IA: você revisa antes do commit.").clicked() && busy.is_none() && !status.changed.is_empty() {
                let branch = status.branch.clone();
                let hint = self.threads.iter().find(|t| t.id == self.ex.git.thread).and_then(first_request).unwrap_or_default();
                self.git_job(&ctx, "Montando a mensagem…", move |cwd| {
                    let result = gitops::stage_all(cwd).and_then(|_| gitops::staged_numstat(cwd)).map(|changes| textgen::commit_message(branch.as_deref(), &changes, &hint));
                    Job::GitMessage(result)
                });
            }
            let ready = !self.ex.git.subject.trim().is_empty() && !status.changed.is_empty();
            if ready && mint_button(ui, Icon::Check, "Commit").clicked() && busy.is_none() {
                let (subject, body) = (self.ex.git.subject.clone(), self.ex.git.body.clone());
                self.git_job(&ctx, "Fazendo o commit…", move |cwd| {
                    Job::GitDone("commit", gitops::stage_all(cwd).and_then(|_| gitops::commit(cwd, &subject, &body)))
                });
            }
            if ready && status.has_remote && outline_button(ui, Some(Icon::Send), "Commit e push", false).clicked() && busy.is_none() {
                let (subject, body, st) = (self.ex.git.subject.clone(), self.ex.git.body.clone(), status.clone());
                self.git_job(&ctx, "Commit e push…", move |cwd| {
                    let result = gitops::stage_all(cwd)
                        .and_then(|_| gitops::commit(cwd, &subject, &body))
                        .and_then(|sha| gitops::push(cwd, &st).map(|_| format!("{sha} enviado")));
                    Job::GitDone("push", result)
                });
            }
        });
        // T3 #41193 (`resolveQuickAction`): só à frente envia, só atrás faz pull, os dois juntos pedem rebase/merge.
        use crate::contratos::sincronizar_ramo::{self as sinc, Sincronizar};
        match sinc::sincronizar(&status) {
            Sincronizar::Enviar(n) => {
                if outline_button(ui, Some(Icon::Send), &format!("Enviar {n} commit(s)"), false).clicked() && busy.is_none() {
                    let st = status.clone();
                    self.git_job(&ctx, "Enviando…", move |cwd| Job::GitDone("push", gitops::push(cwd, &st)));
                }
            }
            Sincronizar::Pull => {
                if outline_button(ui, Some(Icon::ArrowDown), sinc::ROTULO_PULL, false).clicked() && busy.is_none() {
                    let st = status.clone();
                    self.git_job(&ctx, sinc::OCUPADO_PULL, move |cwd| Job::GitDone("pull", sinc::pull(cwd, &st)));
                }
            }
            Sincronizar::Divergiu => {
                ui.add_enabled_ui(false, |ui| outline_button(ui, Some(Icon::ArrowDown), sinc::ROTULO_SINCRONIZAR, false))
                    .inner
                    .on_disabled_hover_text(sinc::DICA_DIVERGIU);
                ui.label(RichText::new(sinc::DICA_DIVERGIU).size(tipo::CONTROLE).color(c_muted()));
            }
            Sincronizar::Nada => {}
        }
        divider(ui);
        section_title(ui, "Pull request");
        if !status.has_remote || !status.gh {
            ui.label(RichText::new(if !status.has_remote { "Sem o remoto origin: o PR fica indisponível." } else { "Instale e entre no GitHub CLI (gh) para abrir PR por aqui." }).size(tipo::CONTROLE).color(c_muted()));
        } else {
            let base = status.default_branch.clone().unwrap_or_else(|| "main".into());
            if status.on_default() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("O PR precisa de um ramo próprio:").size(tipo::CONTROLE).color(c_muted()));
                    ui.add(egui::TextEdit::singleline(&mut self.ex.git.branch).margin(Margin::symmetric(10, 7)).hint_text("feat/nome-curto").desired_width(220.0));
                    if outline_button(ui, Some(Icon::Branch), "Criar ramo", false).clicked() && busy.is_none() && !self.ex.git.branch.trim().is_empty() {
                        let name = format!("rizoma/{}", gitops::sanitize_branch(&self.ex.git.branch));
                        let name = if self.ex.git.branch.contains('/') { gitops::sanitize_branch(&self.ex.git.branch) } else { name };
                        self.git_job(&ctx, "Criando o ramo…", move |cwd| Job::GitDone("branch", gitops::new_branch(cwd, &name)));
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if outline_button(ui, Some(Icon::Bolt), "Sugerir título e descrição", false).on_hover_text(format!("Monta título e descrição a partir dos commits contra {base}, dos arquivos que mudaram e do pedido desta conversa. Sem IA: você revisa antes de abrir o PR.")).clicked() && busy.is_none() {
                        let head = status.branch.clone().unwrap_or_default();
                        let request = self.threads.iter().find(|t| t.id == self.ex.git.thread).and_then(first_request).unwrap_or_default();
                        let base2 = base.clone();
                        self.git_job(&ctx, "Montando o PR…", move |cwd| {
                            let result = gitops::pr_commits(cwd, &base2).and_then(|commits| {
                                let changes = gitops::pr_numstat(cwd, &base2)?;
                                Ok(textgen::pr_content(&base2, &head, &commits, &changes, &request))
                            });
                            Job::GitPr(result)
                        });
                    }
                    ui.label(RichText::new(format!("base: {base}")).size(tipo::SECUNDARIO).color(c_muted()));
                });
                ui.add(egui::TextEdit::singleline(&mut self.ex.git.pr_title).margin(Margin::symmetric(10, 7)).hint_text("Título do PR").desired_width(f32::INFINITY));
                ui.add(egui::TextEdit::multiline(&mut self.ex.git.pr_body).hint_text("## Summary\n- …\n\n## Testing\n- …").desired_rows(5).desired_width(f32::INFINITY));
                let ready = !self.ex.git.pr_title.trim().is_empty() && status.changed.is_empty();
                ui.horizontal(|ui| {
                    if ready && mint_button(ui, Icon::External, "Abrir o PR").on_hover_text("Envia o ramo (push) e abre o PR no GitHub com este texto.").clicked() && busy.is_none() {
                        let (title, body, st, base) = (self.ex.git.pr_title.clone(), self.ex.git.pr_body.clone(), status.clone(), base.clone());
                        self.git_job(&ctx, "Abrindo o PR…", move |cwd| {
                            let result = gitops::push(cwd, &st).and_then(|_| gitops::create_pr(cwd, &base, &title, &body));
                            Job::GitDone("pr", result)
                        });
                    }
                    if !status.changed.is_empty() {
                        ui.label(RichText::new("Faça o commit das alterações antes do PR.").size(tipo::SECUNDARIO).color(c_muted()));
                    }
                });
            }
        }
        let base = status.default_branch.clone().unwrap_or_else(|| "main".into());
        self.github_section(ui, status.gh && status.has_remote, &base);
        if !self.ex.git.pr_url.is_empty() {
            let url = self.ex.git.pr_url.clone();
            if ui.link(RichText::new(&url).size(tipo::CORPO)).clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(&url).spawn();
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if let Some(what) = self.ex.git.busy {
                ui.spinner();
                ui.label(RichText::new(what).size(tipo::CONTROLE).color(c_muted()));
            } else if !self.ex.git.note.is_empty() {
                ui.label(RichText::new(&self.ex.git.note).size(tipo::CONTROLE).color(if self.ex.git.error { c_perigo() } else { c_sucesso() }));
            }
        });
    }
}
