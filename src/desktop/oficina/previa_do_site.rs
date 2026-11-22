//! A prévia do site da conversa em celular, tablet e desktop.

use super::*;

impl Desktop {
    pub(in crate::desktop) fn open_preview(&mut self, ctx: &egui::Context, index: usize) {
        let thread = self.threads[index].clone();
        let cfg = self.project_config(&thread.project);
        if self.of.preview.thread != thread.id {
            self.of.preview = Preview { thread: thread.id.clone(), ..Default::default() };
        }
        self.open_overlay(ctx, Overlay::Previa);
        let out = self.local.as_ref().map(|l| l.data_path("previas").join(&thread.id));
        self.of.preview.busy = true;
        self.of.preview.note.clear();
        // Achar o index.html na pasta da conversa (Drive) e abrir o Edge ficam fora da thread da janela.
        let (tx, wake, id, cwd, preview_url) = (self.of.tx.clone(), ctx.clone(), thread.id.clone(), thread.cwd.clone(), cfg.preview_url.clone());
        thread::spawn(move || {
            let result = match crate::previa::target(Path::new(&cwd), &preview_url) {
                None => Err("Não achei index.html na pasta da conversa. Configure o endereço da prévia no projeto (ex.: http://localhost:3000).".to_owned()),
                Some(url) => match crate::previa::edge() {
                    None => Err("O Microsoft Edge não está instalado; a prévia usa o Edge sem janela.".to_owned()),
                    Some(edge) => {
                        let _ = tx.send(Msg::PreviewUrl(id.clone(), url.clone()));
                        match &out {
                            Some(out) => crate::previa::capture(&edge, &url, out),
                            None => Err("Rizoma indisponível.".to_owned()),
                        }
                    }
                },
            };
            let _ = tx.send(Msg::Preview(id, result));
            wake.request_repaint();
        });
    }

    pub(in crate::desktop) fn open_interactive_preview(&self, ctx: &egui::Context, index: usize) {
        let thread = &self.threads[index];
        let url = self.project_config(&thread.project).preview_url;
        let (id, cwd) = (thread.id.clone(), thread.cwd.clone());
        let (tx, wake) = (self.of.tx.clone(), ctx.clone());
        thread::spawn(move || {
            if let Err(error) = crate::previa::open_interactive(Path::new(&cwd), &url) {
                let _ = tx.send(Msg::InteractivePreviewError(id, error));
                wake.request_repaint();
            }
        });
    }

    pub(in crate::desktop) fn preview_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&self.of.preview.url).size(12.5).color(c_muted()));
            if !self.of.preview.busy && outline_button(ui, Some(Icon::Refresh), "Atualizar", false).clicked()
                && let Some(index) = self.thread_index(&self.of.preview.thread)
            {
                self.open_preview(&ctx, index);
            }
            if !self.of.preview.url.is_empty() && outline_button(ui, Some(Icon::External), "Abrir no navegador", false).clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(&self.of.preview.url).spawn();
            }
            if !self.of.preview.shots.is_empty() && mint_button(ui, Icon::Clip, "Anexar ao próximo pedido").on_hover_text("As três capturas vão como imagens: o agente vê o layout.").clicked() {
                for (_, path) in &self.of.preview.shots {
                    let p = path.to_string_lossy().into_owned();
                    if !self.ag.images.contains(&p) {
                        self.ag.images.push(p);
                    }
                }
                self.close_overlay(&ctx);
                self.t3.focus_composer = true;
            }
        });
        if self.of.preview.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("O Edge está desenhando a página em celular, tablet e desktop…").size(13.0).color(c_muted()));
            });
        }
        if !self.of.preview.note.is_empty() {
            ui.label(RichText::new(&self.of.preview.note).size(12.5).color(if self.of.preview.shots.is_empty() { c_perigo() } else { c_sucesso() }));
        }
        if self.of.preview.textures.is_empty() {
            return;
        }
        let width = ui.available_width();
        let gap = 12.0;
        let total: f32 = self.of.preview.textures.iter().map(|t| t.size_vec2().x).sum();
        let scale = ((width - gap * 2.0) / total).min(1.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (texture, (name, _)) in self.of.preview.textures.iter().zip(&self.of.preview.shots) {
                ui.vertical(|ui| {
                    ui.label(bold(name, 13.0, c_ink()));
                    let size = texture.size_vec2() * scale;
                    ui.add(egui::Image::new(texture).fit_to_exact_size(size).corner_radius(6));
                });
            }
        });
    }
}
