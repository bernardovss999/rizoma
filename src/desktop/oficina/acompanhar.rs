//! O acompanhamento em segundo plano da oficina: pastas dos projetos, CI, issues e a prévia do site.

use super::*;

impl Desktop {
    pub(in crate::desktop) fn poll_oficina(&mut self, ctx: &egui::Context, now: f64) {
        self.of.wake.get_or_insert_with(|| ctx.clone());
        if self.of.configs.is_none() {
            self.of.configs = Some(self.configs_path().map(|p| crate::projetos::load(&p)).unwrap_or_default());
            self.apply_project_defaults();
        }
        if !self.of.dir_probing
            && let Some(path) = self.of.dir_want.take()
            && !self.of.dir_ok.contains_key(&path)
        {
            self.of.dir_probing = true;
            let (tx, wake) = (self.of.tx.clone(), ctx.clone());
            thread::spawn(move || {
                let found = Path::new(&path).is_dir();
                let _ = tx.send(Msg::Dir(path, found));
                wake.request_repaint();
            });
        }
        while let Ok(msg) = self.of.rx.try_recv() {
            match msg {
                Msg::Dir(path, found) => {
                    self.of.dir_probing = false;
                    self.of.dir_ok.insert(path.clone(), found);
                    // A pasta do projeto só vira a pasta da conversa nova se ainda for a do projeto escolhido.
                    if found && self.current.is_none() && self.project_config(&self.project).cwd == path {
                        self.cwd = path;
                    }
                }
                Msg::PreviewUrl(thread, url) => {
                    if self.of.preview.thread == thread {
                        self.of.preview.url = url;
                    }
                }
                Msg::Preview(thread, result) => {
                    if self.of.preview.thread != thread {
                        continue;
                    }
                    self.of.preview.busy = false;
                    match result {
                        Ok(shots) => {
                            self.of.preview.textures = shots.iter().filter_map(|(name, path)| load_texture(ctx, name, path)).collect();
                            self.of.preview.note = format!("Atualizado às {}.", crate::local::now_stamp().rsplit(' ').next().unwrap_or(""));
                            self.of.preview.shots = shots;
                        }
                        Err(error) => self.of.preview.note = error,
                    }
                }
                Msg::InteractivePreviewError(thread, error) => {
                    if self.of.preview.thread != thread {
                        self.of.preview = Preview { thread, ..Default::default() };
                    }
                    self.of.preview.note = error;
                    if self.ag.overlay != Some(Overlay::Previa) {
                        self.open_overlay(ctx, Overlay::Previa);
                    }
                }
                Msg::Checks(id, result) => {
                    self.of.checking.remove(&id);
                    self.of.next_check.insert(id.clone(), now + CHECK_EVERY);
                    let Ok((state, checks)) = result else { continue };
                    let Some(index) = self.thread_index(&id) else { continue };
                    let pr = self.threads[index].watch_pr.clone();
                    match ci_outcome(&state, &checks, &self.threads[index].watch_seen) {
                        CiOutcome::Stop(why) => {
                            self.threads[index].watch_pr.clear();
                            self.threads[index].watch_seen.clear();
                            self.note_thread(index, format!("PR {why}: parei de acompanhar a CI ({pr})."));
                        }
                        CiOutcome::Failed(failed) => {
                            let names: Vec<String> = failed.iter().map(|c| c.name.clone()).collect();
                            self.threads[index].watch_seen.extend(names.iter().cloned());
                            self.note_thread(index, format!("A CI falhou em {} ({pr}).", names.join(", ")));
                            if self.threads[index].watch_fix && !self.runs.contains_key(&id) {
                                let (tx, wake, cwd) = (self.of.tx.clone(), ctx.clone(), self.threads[index].cwd.clone());
                                thread::spawn(move || {
                                    let logs = failed.iter().map(|c| crate::gitops::failed_log(Path::new(&cwd), &c.link)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n---\n");
                                    let _ = tx.send(Msg::FixLog(id, failed, logs));
                                    wake.request_repaint();
                                });
                            }
                        }
                        CiOutcome::Passed => {
                            self.threads[index].watch_seen.push("__passou__".into());
                            self.note_thread(index, format!("A CI passou em todas as checagens ({pr})."));
                        }
                        CiOutcome::Nothing => {}
                    }
                }
                Msg::FixLog(id, failed, logs) => {
                    if let Some(index) = self.thread_index(&id)
                        && !self.runs.contains_key(&id)
                    {
                        let prompt = crate::gitops::ci_fix_prompt(&self.threads[index].watch_pr, &failed, &logs);
                        self.note_thread(index, "O Rizoma pediu ao agente a correção da CI.".into());
                        self.dispatch_turn(ctx, index, prompt, Vec::new(), Vec::new());
                    }
                }
                Msg::Issues(result) => {
                    self.of.issues_busy = false;
                    match result {
                        Ok(list) => self.of.issues = Some(list),
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::Issue(result) => {
                    self.of.issues_busy = false;
                    match result {
                        Ok(issue) => {
                            self.close_overlay(ctx);
                            self.new_thread();
                            self.composer = crate::gitops::issue_prompt(&issue);
                            self.notice(format!("Issue #{} no compositor de uma conversa nova. Revise e envie.", issue.number), false);
                        }
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::Review(result) => {
                    self.of.review_busy = false;
                    match result {
                        Ok(review) => self.of.review = Some(review),
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::ReviewAction(result) => {
                    self.of.review_busy = false;
                    self.of.review = None;
                    match result {
                        Ok(text) => self.notice(text, false),
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::Guide(result) => {
                    self.of.guide_busy = false;
                    match result {
                        Ok(stops) => self.of.guide = stops,
                        Err(error) => self.of.note = error,
                    }
                }
            }
            ctx.request_repaint();
        }
        // Acompanhamento da CI das conversas com PR acompanhado.
        let watched: Vec<(String, String, String)> = self.threads.iter().filter(|t| !t.watch_pr.is_empty()).map(|t| (t.id.clone(), t.watch_pr.clone(), t.cwd.clone())).collect();
        for (id, pr, cwd) in watched {
            if self.of.checking.contains(&id) || self.of.next_check.get(&id).is_some_and(|at| now < *at) {
                continue;
            }
            self.of.checking.insert(id.clone());
            let (tx, wake) = (self.of.tx.clone(), ctx.clone());
            thread::spawn(move || {
                let dir = Path::new(&cwd);
                let result = crate::gitops::pr_view(dir, &pr).and_then(|(state, _)| crate::gitops::pr_checks(dir, &pr).map(|checks| (state, checks)));
                let _ = tx.send(Msg::Checks(id, result));
                wake.request_repaint();
            });
        }
        if !self.threads.iter().any(|t| !t.watch_pr.is_empty()) {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
    }
}
