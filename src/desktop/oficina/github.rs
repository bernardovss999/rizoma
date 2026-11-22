//! O GitHub depois do PR: guia de revisão, acompanhar a CI e issues.

use super::*;

impl Desktop {
    /// v0.1.0: revisão do PR dentro do app (como o painel de PR do t3code): ler revisões e comentários, aprovar,
    /// integrar (com confirmação) e pedir ao agente que resolva os comentários. Todo `gh` roda fora da janela.
    pub(in crate::desktop) fn pr_review_section(&mut self, ui: &mut Ui, cwd: &str, index: usize) {
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);
        let pr = self.ex.git.pr_url.clone();
        divider(ui);
        section_title(ui, "Revisão do PR");
        ui.horizontal(|ui| {
            if !self.of.review_busy && outline_button(ui, Some(Icon::Refresh), "Ver revisão", false).on_hover_text("Lê as revisões e os comentários do PR deste ramo pelo gh.").clicked() {
                self.of.review_busy = true;
                self.of.note.clear();
                let (tx, wake, dir, pr) = (self.of.tx.clone(), ctx.clone(), cwd.to_owned(), pr.clone());
                thread::spawn(move || {
                    let _ = tx.send(Msg::Review(crate::gitops::pr_review(Path::new(&dir), &pr)));
                    wake.request_repaint();
                });
            }
            if self.of.review_busy {
                ui.spinner();
            }
        });
        let Some(review) = self.of.review.clone() else { return };
        let decision = match review.decision.as_str() {
            "APPROVED" => "aprovado",
            "CHANGES_REQUESTED" => "com mudanças pedidas",
            "REVIEW_REQUIRED" => "aguardando revisão",
            _ => "sem decisão",
        };
        let merge_note = match review.mergeable.as_str() {
            "CONFLICTING" => " · tem conflito com a base",
            "MERGEABLE" => " · pode integrar",
            _ => "",
        };
        ui.label(RichText::new(format!("#{} {} · {decision}{merge_note}", review.number, review.title)).size(13.0));
        egui::ScrollArea::vertical().id_salt("revisao-pr").max_height(180.0).show(ui, |ui| {
            if review.notes.is_empty() {
                ui.label(RichText::new("Nenhum comentário de revisão.").size(12.5).color(c_muted()));
            }
            for note in &review.notes {
                let place = match (note.path.is_empty(), note.line) {
                    (false, Some(l)) => format!(" · {}:{l}", note.path),
                    (false, None) => format!(" · {}", note.path),
                    _ => String::new(),
                };
                let tag = match note.state.as_str() {
                    "CHANGES_REQUESTED" => " · pediu mudanças",
                    "APPROVED" => " · aprovou",
                    _ => "",
                };
                ui.label(RichText::new(format!("{}{tag}{place}", note.author)).size(12.0).color(c_destaque_texto()));
                if !note.body.trim().is_empty() {
                    ui.label(RichText::new(note.body.trim().chars().take(600).collect::<String>()).size(12.5));
                }
                ui.add_space(3.0);
            }
        });
        if review.state != "OPEN" {
            return;
        }
        let pr_ref = review.number.to_string();
        ui.horizontal_wrapped(|ui| {
            let busy = self.of.review_busy || self.runs.contains_key(&self.threads[index].id);
            let points = review.open_points();
            if points > 0 && !busy && mint_button(ui, Icon::Bolt, &format!("Pedir ao agente: resolver {points} ponto(s)")).clicked() {
                let prompt = crate::gitops::review_fix_prompt(&review);
                self.note_thread(index, format!("O Rizoma pediu ao agente que resolva a revisão do PR #{}.", review.number));
                self.dispatch_turn(&ctx, index, prompt, Vec::new(), Vec::new());
            }
            if !busy && outline_button(ui, Some(Icon::Check), "Aprovar", false).clicked() {
                self.of.review_busy = true;
                let (tx, wake, dir, pr) = (self.of.tx.clone(), ctx.clone(), cwd.to_owned(), pr_ref.clone());
                thread::spawn(move || {
                    let _ = tx.send(Msg::ReviewAction(crate::gitops::approve_pr(Path::new(&dir), &pr, "")));
                    wake.request_repaint();
                });
            }
            let armed = now < self.of.merge_armed_until;
            let label = if armed { "Confirmar: integrar (squash)" } else { "Integrar" };
            if !busy && review.mergeable != "CONFLICTING" && outline_button(ui, Some(Icon::Branch), label, armed).on_hover_text("Integra o PR na base com squash, pelo gh. Pede um segundo clique em até 5 s.").clicked() {
                if armed {
                    self.of.merge_armed_until = 0.0;
                    self.of.review_busy = true;
                    let (tx, wake, dir, pr) = (self.of.tx.clone(), ctx.clone(), cwd.to_owned(), pr_ref.clone());
                    thread::spawn(move || {
                        let _ = tx.send(Msg::ReviewAction(crate::gitops::merge_pr(Path::new(&dir), &pr, "squash")));
                        wake.request_repaint();
                    });
                } else {
                    self.of.merge_armed_until = now + 5.0;
                    ctx.request_repaint_after(std::time::Duration::from_secs(5));
                }
            }
        });
    }

    pub(in crate::desktop) fn github_section(&mut self, ui: &mut Ui, has_gh: bool, base: &str) {
        let ctx = ui.ctx().clone();
        let Some(index) = self.thread_index(&self.ex.git.thread) else { return };
        if !has_gh {
            return;
        }
        let cwd = self.threads[index].cwd.clone();
        divider(ui);
        section_title(ui, "Acompanhar a CI");
        let watching = !self.threads[index].watch_pr.is_empty();
        if watching {
            ui.label(RichText::new(format!("Acompanhando {} a cada 2 minutos.", self.threads[index].watch_pr)).size(12.5).color(c_destaque_texto()));
            let mut fix = self.threads[index].watch_fix;
            if ui.checkbox(&mut fix, "Quando falhar, pedir a correção ao agente sozinho").changed() {
                self.threads[index].watch_fix = fix;
                self.save_threads();
            }
            if ui.small_button("Parar de acompanhar").clicked() {
                self.threads[index].watch_pr.clear();
                self.threads[index].watch_seen.clear();
                self.save_threads();
            }
        } else {
            let pr = self.ex.git.pr_url.clone();
            ui.horizontal(|ui| {
                ui.label(RichText::new(if pr.is_empty() { "Usa o PR do ramo atual." } else { "Usa o PR que você acabou de abrir." }).size(12.5).color(c_muted()));
                if outline_button(ui, Some(Icon::Eye), "Acompanhar o PR", false).on_hover_text("Confere a CI a cada 2 minutos e avisa na conversa quando falhar ou passar; para quando o PR fechar.").clicked() {
                    let pr = if pr.is_empty() { crate::gitops::pr_view(Path::new(&cwd), "").map(|(_, url)| url).unwrap_or_default() } else { pr };
                    if pr.is_empty() {
                        self.of.note = "Este ramo não tem PR aberto.".into();
                    } else {
                        self.threads[index].watch_pr = pr;
                        self.threads[index].watch_seen.clear();
                        self.of.next_check.remove(&self.threads[index].id);
                        self.save_threads();
                    }
                }
            });
        }
        self.pr_review_section(ui, &cwd, index);
        divider(ui);
        section_title(ui, "Issues abertas");
        ui.horizontal(|ui| {
            if !self.of.issues_busy && outline_button(ui, Some(Icon::Refresh), "Carregar issues", false).clicked() {
                self.of.issues_busy = true;
                let (tx, wake, dir) = (self.of.tx.clone(), ctx.clone(), cwd.clone());
                thread::spawn(move || {
                    let _ = tx.send(Msg::Issues(crate::gitops::issues(Path::new(&dir))));
                    wake.request_repaint();
                });
            }
            if self.of.issues_busy {
                ui.spinner();
            }
        });
        if let Some(list) = self.of.issues.clone() {
            if list.is_empty() {
                crate::desktop::gravuras::vazio(ui, crate::desktop::gravuras::Placa::Nuvens, RichText::new("Nenhuma issue aberta.").size(12.5).color(c_muted()));
            }
            egui::ScrollArea::vertical().id_salt("issues").max_height(150.0).show(ui, |ui| {
                for issue in list {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("#{}", issue.number)).size(12.5).color(c_destaque_texto()));
                        ui.label(RichText::new(&issue.title).size(13.0));
                        if ui.small_button("Trabalhar nesta").clicked() && !self.of.issues_busy {
                            self.of.issues_busy = true;
                            let (tx, wake, dir, n) = (self.of.tx.clone(), ctx.clone(), cwd.clone(), issue.number);
                            thread::spawn(move || {
                                let _ = tx.send(Msg::Issue(crate::gitops::issue(Path::new(&dir), n)));
                                wake.request_repaint();
                            });
                        }
                    });
                }
            });
        }
        divider(ui);
        section_title(ui, "Guia de revisão");
        ui.horizontal(|ui| {
            if !self.of.guide_busy && outline_button(ui, Some(Icon::Bolt), "Montar o guia", false).on_hover_text(format!("Lê o diff contra {base} e monta uma parada por arquivo, em ordem de leitura (configuração, código, testes), marcando TODO, unwrap e unsafe como pontos que pedem sua decisão. Sem IA.")).clicked() {
                self.of.guide_busy = true;
                self.of.guide.clear();
                let (tx, wake, dir, base) = (self.of.tx.clone(), ctx.clone(), cwd.clone(), base.to_owned());
                thread::spawn(move || {
                    let result = crate::gitops::pr_inputs(Path::new(&dir), &base).and_then(|(_, _, patch)| {
                        let changes = crate::gitops::pr_numstat(Path::new(&dir), &base)?;
                        Ok(crate::textgen::review_guide(&changes, &patch))
                    });
                    let _ = tx.send(Msg::Guide(result));
                    wake.request_repaint();
                });
            }
            if self.of.guide_busy {
                ui.spinner();
                ui.label(RichText::new("Montando o guia…").size(12.5).color(c_muted()));
            }
        });
        for (i, stop) in self.of.guide.iter().enumerate() {
            ui.label(bold(format!("{}. {}", i + 1, stop.title), 14.0, c_ink()));
            ui.label(RichText::new(&stop.summary).size(13.0));
            if !stop.attention.trim().is_empty() {
                ui.label(RichText::new(format!("Para você decidir: {}", stop.attention)).size(12.5).color(c_aviso()));
            }
            if !stop.files.is_empty() {
                ui.label(RichText::new(stop.files.join(" · ")).size(11.5).color(c_muted()));
            }
            ui.add_space(4.0);
        }
        if !self.of.note.is_empty() {
            ui.label(RichText::new(&self.of.note).size(12.5).color(c_perigo()));
        }
    }
}
