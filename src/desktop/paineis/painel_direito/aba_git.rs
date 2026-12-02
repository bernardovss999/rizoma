//! Painel direito › abas Git e PRs.

use super::*;

impl Desktop {
    pub(super) fn t3_git(&mut self, ui: &mut Ui, cwd: &str, index: usize) {
        let estado = estado_git(ui);
        if travar(&estado).cwd != cwd {
            carregar_git(&estado, ui.ctx(), cwd, false);
        }
        egui::ScrollArea::vertical().id_salt("t3-git-rolagem").auto_shrink([false, false]).show(ui, |ui| {
            self.git_embutido(ui, index);
            ui.add_space(espaco::M);
            ui.horizontal(|ui| {
                ui.label(display("Ramos", tipo::TITULO_SECAO, c_ink()));
                if ui.small_button("Atualizar").clicked() {
                    carregar_git(&estado, ui.ctx(), cwd, false);
                }
            });
            let (ramos, worktrees, nota) = {
                let e = travar(&estado);
                (e.ramos.clone(), e.worktrees.clone(), e.nota.clone())
            };
            let mut trocar: Option<String> = None;
            for ramo in &ramos {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if ramo.current { "●" } else { " " }).size(tipo::META).color(c_ink()));
                    ui.label(RichText::new(&ramo.name).size(tipo::MONO).color(if ramo.current { c_ink() } else { c_muted() }));
                    if let Some(up) = &ramo.upstream {
                        ui.label(RichText::new(up).size(tipo::META).color(c_muted()));
                    }
                    if !ramo.current && ui.small_button("Trocar").clicked() {
                        trocar = Some(ramo.name.clone());
                    }
                });
            }
            if let Some(nome) = trocar {
                let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                std::thread::spawn(move || {
                    let resultado = crate::gitops::checkout(&dir, &nome);
                    let mut e = travar(&estado2);
                    e.nota = match resultado {
                        Ok(n) => format!("Agora no ramo {n}."),
                        Err(erro) => erro,
                    };
                    e.cwd.clear();
                    ctx2.request_repaint();
                });
            }
            ui.add_space(espaco::S);
            ui.label(display("Worktrees", tipo::TITULO_SECAO, c_ink()));
            let mut remover: Option<String> = None;
            for (i, wt) in worktrees.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(wt.branch.as_deref().unwrap_or("(sem ramo)")).size(tipo::MONO).color(c_ink()));
                    ui.label(RichText::new(&wt.path).size(tipo::META).color(c_muted()));
                    if ui.small_button("Abrir").clicked() {
                        abrir_no_sistema(Path::new(&wt.path));
                    }
                    if i > 0 && ui.small_button("Remover").clicked() {
                        remover = Some(wt.path.clone());
                    }
                });
            }
            let anteriores = super::super::arquivos_extra::worktrees_anteriores(&worktrees);
            if !anteriores.is_empty() {
                ui.label(RichText::new(format!("{} worktree(s) anterior(es) com a pasta apagada:", anteriores.len())).size(tipo::SECUNDARIO).color(c_muted()));
                for wt in &anteriores {
                    ui.label(RichText::new(&wt.path).size(tipo::META).color(c_muted()));
                }
                if ui.small_button("Limpar anteriores").clicked() {
                    let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                    std::thread::spawn(move || {
                        let resultado = crate::gitops::worktree_prune(&dir);
                        let mut e = travar(&estado2);
                        e.nota = match resultado {
                            Ok(()) => "Worktrees anteriores limpas.".into(),
                            Err(erro) => erro,
                        };
                        e.cwd.clear();
                        ctx2.request_repaint();
                    });
                }
            }
            let campo_id = Id::new("t3-worktree-novo");
            let mut nome: String = ui.ctx().data(|d| d.get_temp(campo_id)).unwrap_or_default();
            let mut criar = false;
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut nome).hint_text("ramo da nova worktree").desired_width(160.0));
                criar = ui.small_button("Criar worktree").clicked() && !nome.trim().is_empty();
            });
            if criar {
                let ramo = std::mem::take(&mut nome);
                let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                std::thread::spawn(move || {
                    let resultado = crate::gitops::worktree_add(&dir, &ramo);
                    let mut e = travar(&estado2);
                    e.nota = match resultado {
                        Ok(p) => format!("Worktree criada em {}.", p.display()),
                        Err(erro) => erro,
                    };
                    e.cwd.clear();
                    ctx2.request_repaint();
                });
            }
            ui.ctx().data_mut(|d| d.insert_temp(campo_id, nome));
            if let Some(caminho) = remover {
                let (estado2, ctx2, dir) = (estado.clone(), ui.ctx().clone(), PathBuf::from(cwd));
                std::thread::spawn(move || {
                    let resultado = crate::gitops::worktree_remove(&dir, &caminho);
                    let mut e = travar(&estado2);
                    e.nota = match resultado {
                        Ok(()) => "Worktree removida.".into(),
                        Err(erro) => erro,
                    };
                    e.cwd.clear();
                    ctx2.request_repaint();
                });
            }
            if !nota.is_empty() {
                ui.label(RichText::new(nota).size(tipo::SECUNDARIO).color(c_muted()));
            }
        });
    }

    pub(super) fn t3_prs(&mut self, ui: &mut Ui, cwd: &str, index: usize) {
        let estado = super::super::pr_painel::estado_pr(ui.ctx());
        // `useOpenPanelPullRequestUrl`: o PR ligado à conversa é a reserva do endereço.
        estado.lock().unwrap_or_else(|x| x.into_inner()).url_ligada.clone_from(&self.threads[index].watch_pr);
        super::super::pr_painel::desenhar(ui, &estado, cwd, true);
        if let Some(pedido) = super::super::pr_painel::conversa_pedida(&estado, cwd) {
            self.conversa_da_forja(pedido);
        }
    }
}
