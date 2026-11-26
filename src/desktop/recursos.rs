//! v0.1.0: recursos do t3code que faltavam, ligados à interface: link de prompt, chamadas de ferramenta (ocultar),
//! diagnóstico (triage), rascunhos guardados, lembrar o prompt enviado, colar texto grande como anexo e abrir a
//! página HTML de uma resposta. A lógica está em `src/t3/` (`prompt_links`, `atividade`, `triage`, `rascunho`,
//! `html_render`); aqui ficam só os ganchos da janela. Nada chama modelo.

use super::*;
use crate::threads::Role;
use eframe::egui::{Key, Modifiers};
use crate::t3::{atividade::ToolCalls, html_render, prompt_links, rascunho, triage};

/// O que a paleta de comandos pode pedir deste módulo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Recurso {
    CopyPromptLink,
    Triage,
    StashSave,
    StashRestore(usize),
    Tools(ToolCalls),
    Welcome,
}

#[derive(Default)]
pub(super) struct Estado {
    loaded: bool,
    pub tools: ToolCalls,
    stash: Vec<rascunho::Stash>,
    recall: rascunho::Recall,
    recall_thread: Option<String>,
    /// O texto do compositor no quadro anterior, para achar o trecho colado.
    last_text: String,
    pastes: usize,
    welcome_dismissed: bool,
    /// Pedida pela paleta: aparece mesmo com conversas.
    welcome_forced: bool,
}

impl Desktop {
    fn rec_file(&self, name: &str) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path(name))
    }

    /// Lê o modo das chamadas de ferramenta e os rascunhos guardados, uma vez (arquivos pequenos da pasta local).
    fn rec_load(&mut self) {
        if self.t3.rec.loaded {
            return;
        }
        self.t3.rec.loaded = true;
        if let Some(path) = self.rec_file("preferencias-t3.json") {
            self.t3.rec.tools = crate::t3::atividade::load(&path);
        }
        if let Some(path) = self.rec_file("rascunhos.json") {
            self.t3.rec.stash = rascunho::load_stash(&path);
        }
        self.t3.rec.welcome_dismissed = self.rec_file("boas-vindas.json").is_some_and(|p| p.exists());
    }

    /// A página de boas-vindas: só sem conversas e até a pessoa dispensar. Mostra os agentes achados e como instalar
    /// os que faltam. Volta pela paleta ("Abrir a página de boas-vindas").
    pub(super) fn welcome_card(&mut self, ui: &mut Ui) {
        self.rec_load();
        let count = if self.t3.rec.welcome_forced { 0 } else { self.threads.len() };
        if !crate::t3::boas_vindas::should_show(count, self.t3.rec.welcome_dismissed) {
            return;
        }
        let found: Vec<String> = self.harnesses.iter().map(|h| h.label.clone()).collect();
        let lines = crate::t3::boas_vindas::agents(&found);
        let ready = lines.iter().filter(|l| l.found).count();
        ui.add_space(14.0);
        // v0.2.2: o cartão do vídeo (brilho no canto) e a logo R em quadrado arredondado.
        super::visual::cartao_com(ui, egui::vec2(18.0, 14.0), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // v0.1.6: a logo nova do Rizoma ao lado do nome (`crate::marca::textura`, em `visual::logo_r`).
                if crate::marca::textura(ui.ctx()).is_some() {
                    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(20.0), egui::Sense::hover());
                    super::visual::logo_r(ui.painter(), r, 1.0);
                }
                ui.label(RichText::new("Boas-vindas ao Rizoma").size(12.0).color(c_muted()));
            });
            ui.label(bold(crate::t3::boas_vindas::headline(ready), 14.0, c_ink()));
            ui.add_space(2.0);
            // Lista de agentes da página de boas-vindas do t3code: ponto de estado + nome, sem texto colorido.
            for line in &lines {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    // v0.2.2: o estado pela forma (✓ achado, círculo vazio não achado), como no vídeo.
                    let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(12.0), egui::Sense::hover());
                    if line.found {
                        super::visual::check(ui.painter(), dot.center(), 12.0, c_ink());
                    } else {
                        ui.painter().circle_stroke(dot.center(), 4.0, egui::Stroke::new(1.2_f32, c_muted()));
                    }
                    if line.found {
                        ui.label(RichText::new(line.label).size(13.0).color(c_ink()));
                        ui.label(RichText::new("pronto").size(12.0).color(c_muted()));
                    } else {
                        ui.label(RichText::new(format!("{} · não achei. Para instalar: {}", line.label, line.how)).size(12.5).color(c_muted()));
                    }
                });
            }
            // `projectImport`: repositórios achados no PC; um clique escolhe a pasta da próxima conversa.
            let achados = self.projetos_no_pc(ui.ctx());
            if !achados.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Projetos encontrados neste computador").size(12.0).color(c_muted()));
                for path in achados.iter().take(4) {
                    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
                    if small_btn(ui, &format!("Usar {name}")).on_hover_text(path).clicked() {
                        self.cwd = path.clone();
                    }
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Só precisa de um agente para conversar. Escolha o destino no compositor e escreva o pedido.").size(12.0).color(c_muted()));
            if small_btn(ui, "Entendi").clicked() {
                self.t3.rec.welcome_dismissed = true;
                self.t3.rec.welcome_forced = false;
                if let Some(path) = self.rec_file("boas-vindas.json") {
                    let _ = std::fs::write(path, "{\"visto\":true}");
                }
            }
        });
    }

    fn rec_save_stash(&self) {
        if let Some(path) = self.rec_file("rascunhos.json") {
            let _ = rascunho::save_stash(&path, &self.t3.rec.stash);
        }
    }

    /// Itens da paleta de comandos deste módulo.
    pub(super) fn recurso_palette_items(&self) -> Vec<(&'static str, String, String, Recurso)> {
        let mut items = vec![
            ("Ações", "Copiar link do prompt".to_owned(), "rizoma://novo".to_owned(), Recurso::CopyPromptLink),
            ("Ações", "Diagnosticar um problema do Rizoma".to_owned(), "triage".to_owned(), Recurso::Triage),
            ("Ações", "Guardar o rascunho do compositor".to_owned(), "Ctrl+S".to_owned(), Recurso::StashSave),
            ("Ações", "Abrir a página de boas-vindas".to_owned(), String::new(), Recurso::Welcome),
        ];
        for tools in ToolCalls::ALL {
            let mark = if self.t3.rec.tools == tools { "● " } else { "" };
            items.push(("Chamadas de ferramenta na conversa", format!("{mark}{}", tools.label()), String::new(), Recurso::Tools(tools)));
        }
        for (index, stash) in self.t3.rec.stash.iter().enumerate() {
            items.push(("Rascunhos guardados", rascunho::preview(&stash.text, 70), stash.at.clone(), Recurso::StashRestore(index)));
        }
        items
    }

    pub(super) fn run_recurso(&mut self, ctx: &egui::Context, action: Recurso) {
        self.rec_load();
        match action {
            Recurso::CopyPromptLink => self.copy_prompt_link(ctx),
            Recurso::Triage => self.start_triage(),
            Recurso::StashSave => self.stash_save(),
            Recurso::StashRestore(index) => self.stash_restore(index),
            Recurso::Welcome => {
                self.t3.rec.welcome_dismissed = false;
                if let Some(path) = self.rec_file("boas-vindas.json") {
                    let _ = std::fs::remove_file(path);
                }
                self.t3.rec.welcome_forced = true;
                self.new_thread();
                self.page = Page::Home;
            }
            Recurso::Tools(mode) => {
                self.t3.rec.tools = mode;
                if let Some(path) = self.rec_file("preferencias-t3.json") {
                    let _ = crate::t3::atividade::save(&path, mode);
                }
                self.notice(format!("Chamadas de ferramenta: {}.", mode.label().to_lowercase()), false);
            }
        }
    }

    /// Copia o rascunho do compositor como link de prompt (com o projeto no GitHub e o destino quando há).
    fn copy_prompt_link(&mut self, ctx: &egui::Context) {
        let link = prompt_links::PromptLink { prompt: self.composer.trim().to_owned(), ..Default::default() };
        match prompt_links::build(&link) {
            Some(url) => {
                ctx.copy_text(url);
                self.notice("Link do prompt copiado. Quem abrir vê o rascunho e decide se envia.", false);
            }
            None if link.prompt.is_empty() => self.notice("Escreva o prompt no compositor antes de copiar o link.", true),
            None => self.notice(format!("O prompt passa de {} caracteres e não cabe num link.", prompt_links::MAX_PROMPT), true),
        }
    }

    /// Uma conversa nova com o roteiro de diagnóstico no compositor, para a pessoa descrever o problema e enviar.
    fn start_triage(&mut self) {
        let dir = self.local.as_ref().map(|l| l.data_path("")).unwrap_or_else(std::env::temp_dir);
        let text = triage::prompt(env!("CARGO_PKG_VERSION"), &dir, "");
        self.new_thread();
        self.composer = text;
        self.page = Page::Home;
        self.notice("Roteiro de diagnóstico no compositor. Escolha o agente, descreva o problema depois do roteiro e envie.", false);
    }

    pub(in crate::desktop) fn stash_save(&mut self) {
        self.rec_load();
        let at = crate::local::now_stamp();
        if rascunho::stash_push(&mut self.t3.rec.stash, &self.composer, &at) {
            self.composer.clear();
            self.rec_save_stash();
            self.notice("Rascunho guardado. Ctrl+S num compositor vazio traz de volta.", false);
        } else {
            self.notice("Não há rascunho para guardar.", true);
        }
    }

    pub(in crate::desktop) fn stash_restore(&mut self, index: usize) {
        if !self.composer.trim().is_empty() {
            // Não perde o que está escrito: vai para a lista antes.
            let at = crate::local::now_stamp();
            rascunho::stash_push(&mut self.t3.rec.stash, &self.composer, &at);
        }
        let index = if self.composer.trim().is_empty() { index } else { index + 1 };
        if let Some(text) = rascunho::stash_take(&mut self.t3.rec.stash, index) {
            self.composer = text;
            self.t3.focus_composer = true;
            self.rec_save_stash();
        }
    }

    /// Os pedidos que a pessoa já enviou nesta conversa, do mais antigo ao mais novo.
    fn sent_prompts(&self) -> Vec<String> {
        let Some(thread) = self.current.as_ref().and_then(|id| self.threads.iter().find(|t| &t.id == id)) else {
            return Vec::new();
        };
        thread.messages.iter().filter(|m| m.role == Role::User).map(|m| m.text.clone()).filter(|t| !t.trim().is_empty()).collect()
    }

    /// Ganchos do compositor, chamados a cada quadro logo depois do campo de texto.
    pub(super) fn recursos_do_compositor(&mut self, ui: &mut Ui, edit: &egui::Response, menu_open: bool) {
        self.rec_load();
        // Link de prompt colado: vira o rascunho (nunca envia).
        if let Some(link) = prompt_links::parse(&self.composer) {
            self.composer = prompt_links::composer_text(&link);
            if let Some(provider) = &link.provider {
                let wanted = match provider.as_str() {
                    "claude" | "claudecode" | "claude-code" => Some("Claude Code"),
                    "codex" => Some("Codex CLI"),
                    "opencode" => Some("OpenCode CLI"),
                    "hermes" => Some("Hermes Agent"),
                    _ => None,
                };
                if let Some(label) = wanted
                    && self.current.is_none()
                    && self.harnesses.iter().any(|h| h.label == label)
                {
                    self.target = Some(Target::Cli { label: label.to_owned() });
                }
            }
            self.t3.rec.last_text = self.composer.clone();
            self.notice("Link de prompt aberto como rascunho. Leia e envie quando quiser.", false);
            return;
        }
        // Colar 32 KiB ou mais (ou passar de 120 mil caracteres) vira um arquivo anexado.
        if edit.changed()
            && let rascunho::Paste::Attach(ins) = rascunho::decide_paste(&self.t3.rec.last_text, &self.composer)
        {
            let fragment = self.composer[ins.start..ins.end].to_owned();
            let dir = self.rec_file("colagens").unwrap_or_else(|| std::env::temp_dir().join("rizoma-colagens"));
            self.t3.rec.pastes += 1;
            let name = format!("colagem-{}-{}.txt", crate::local::now_stamp().replace([':', ' ', '-'], ""), self.t3.rec.pastes);
            let path = dir.join(name);
            let saved = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &fragment));
            match saved {
                Ok(()) => {
                    let note = format!("[texto colado, {} caracteres, salvo em {}]", fragment.chars().count(), path.display());
                    self.composer.replace_range(ins.start..ins.end, &note);
                    self.notice("Texto grande colado: virou um arquivo anexado ao pedido.", false);
                }
                Err(error) => self.notice(format!("Não consegui guardar o texto colado: {error}"), true),
            }
        }
        // Setas: lembrar o prompt enviado.
        if edit.has_focus() && !menu_open {
            let thread_id = self.current.clone();
            if self.t3.rec.recall_thread != thread_id {
                self.t3.rec.recall_thread = thread_id;
                self.t3.rec.recall = rascunho::Recall::default();
            }
            let history = self.sent_prompts();
            let (up, down) = ui.input(|i| (i.key_pressed(Key::ArrowUp) && i.modifiers.is_none(), i.key_pressed(Key::ArrowDown) && i.modifiers.is_none()));
            let next = if up {
                self.t3.rec.recall.up(&self.composer, &history)
            } else if down {
                self.t3.rec.recall.down(&self.composer, &history)
            } else {
                None
            };
            if let Some(text) = next {
                self.composer = text;
            }
        }
        // Ctrl+S: guarda o rascunho, ou traz o último guardado num campo vazio.
        if edit.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            if self.composer.trim().is_empty() {
                if self.t3.rec.stash.is_empty() {
                    self.notice("Nenhum rascunho guardado.", true);
                } else {
                    self.stash_restore(0);
                }
            } else {
                self.stash_save();
            }
        }
        self.t3.rec.last_text = self.composer.clone();
        let left = rascunho::chars_left(&self.composer);
        if left < 0 {
            ui.label(RichText::new(format!("{} caracteres a mais que o limite de {}. Encurte ou divida o pedido.", -left, rascunho::MAX_MESSAGE_CHARS)).size(12.0).color(c_perigo()));
        }
    }
}

/// O botão "Abrir no navegador" de um bloco de código que é uma página HTML completa. A página vai para um arquivo
/// da pasta temporária (nome pelo conteúdo) e abre no navegador padrão, fora da thread da janela.
pub(super) fn html_button(ui: &mut Ui, lang: &str, code: &str) {
    if !html_render::is_page(lang, code) {
        return;
    }
    if ui.small_button("Abrir no navegador").on_hover_text("Guarda a página num arquivo e abre no navegador padrão").clicked() {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        code.hash(&mut hasher);
        let id = format!("{:x}", hasher.finish());
        let dir = std::env::temp_dir().join("rizoma-paginas");
        let code = code.to_owned();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            if let Ok(path) = html_render::write_page(&dir, &id, 1, &code) {
                let mut open = std::process::Command::new("explorer.exe");
                open.arg(&path);
                let _ = open.spawn();
            }
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paleta_lista_os_recursos_e_marca_o_modo_ativo() {
        let mut harness = egui_kittest::Harness::builder().build_eframe(|cc| Desktop::new(cc, Err("teste".into()), None));
        let app = harness.state_mut();
        app.t3.rec.tools = ToolCalls::Zen;
        let items = app.recurso_palette_items();
        assert!(items.iter().any(|i| i.1 == "Copiar link do prompt"));
        assert!(items.iter().any(|i| i.1 == "Diagnosticar um problema do Rizoma"));
        assert!(items.iter().any(|i| i.1.starts_with("● ") && i.1.contains("Zen")));
    }
}
