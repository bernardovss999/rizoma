//! Abrir e criar conversas, executar as ações da paleta e dos atalhos, catálogo de modelos e leitura do git.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ChatView.tsx, keybindings).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn current_index(&self) -> Option<usize> {
        self.current.as_ref().and_then(|id| self.threads.iter().position(|t| &t.id == id))
    }

    pub(in crate::desktop) fn open_thread(&mut self, id: &str) {
        if let Some(thread) = self.threads.iter().find(|t| t.id == id) {
            self.access = thread.access_kind().to_owned();
            self.edit = self.access != "read";
            // Conversa sem projeto não troca o projeto escolhido: a próxima nova não nasce com um nome vazio.
            if !thread.project.is_empty() {
                self.project = thread.project.clone();
            }
            self.t3.effort = thread.effort.clone();
            self.t3.mode = thread.work_mode().to_owned();
            self.t3.plan = self.t3.mode == "plan";
            self.t3.model = thread.model.clone();
            self.t3.mcp = thread.mcp;
            if !thread.account.is_empty() {
                self.ag.account = thread.account.clone();
            }
        }
        self.current = Some(id.to_owned());
        self.t3.focus_composer = true;
        self.forja.fechar(); // ENCAIXE v021-bugs
    }

    pub(in crate::desktop) fn new_thread(&mut self) {
        self.forja.fechar(); // ENCAIXE v021-bugs
        self.current = None;
        self.t3.new_worktree = false;
        self.t3.new_verify_command.clear();
        self.t3.verify_edit = None;
        self.composer.clear();
        self.ag.images.clear();
        self.comp.arquivos.clear();
        self.comp.avisos.clear();
        self.t3.focus_composer = true;
        self.apply_project_defaults();
        self.ler_t3_json_do_rascunho();
    }

    /// T3 #41070 (`useHandleNewThread`): o rascunho já está na tela; o `defaultThreadEnvMode` do `t3.json` chega depois
    /// e só vale se ninguém mexeu em "Usar worktree" nem trocou de conversa. "Worktree automático" ligado é a escolha
    /// configurada e dispensa o arquivo.
    pub(in crate::desktop) fn ler_t3_json_do_rascunho(&mut self) {
        if self.t3.padroes.as_ref().is_some_and(|p| p.extras.worktree_automatico) {
            self.t3.new_worktree = true;
            self.cb.bg.t3_json.cancelar();
            return;
        }
        if self.cwd.trim().is_empty() {
            self.cb.bg.t3_json.cancelar();
            return;
        }
        let cwd = self.cwd.clone();
        let geracao = self.cb.bg.t3_json.abrir(&cwd, self.t3.new_worktree);
        let pasta = cwd.clone();
        self.cb.bg.spawn_sem_contexto(
            move || crate::contratos::rascunho_t3_json::modo_do_t3_json(std::path::Path::new(&pasta)),
            move |d, modo| {
                let enviar = d.cb.bg.t3_json.enviar_ao_concluir;
                let rascunho = d.current.is_none() && d.cwd == cwd;
                if let Some(worktree) = d.cb.bg.t3_json.concluir(geracao, &d.cwd, d.t3.new_worktree, modo.as_deref())
                    && rascunho
                {
                    d.t3.new_worktree = worktree;
                }
                if enviar && rascunho
                    && let Some(ctx) = d.cb.bg.janela()
                {
                    d.cb.bg.t3_json.enviar_ao_concluir = false;
                    if !d.send_many(&ctx) {
                        d.send(&ctx);
                    }
                }
            },
        );
    }

    pub(in crate::desktop) fn run_action(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::NewThread => self.new_thread(),
            Action::OpenThread(id) => self.open_thread(&id),
            Action::ToggleDiff => self.t3.diff_open = !self.t3.diff_open,
            Action::ToggleTerminal => {
                self.t3.term_open = !self.t3.term_open;
                self.t3.abas.focus = self.t3.term_open;
            }
            Action::ToggleSidebar => self.t3.side_open = !self.t3.side_open,
            Action::Shortcuts => self.t3.keys_open = true,
            Action::BuscarMemoria(consulta) => {
                self.query = consulta;
                self.page = Page::Memory;
            }
            Action::Go(6) => self.nav_step(false),
            Action::Go(7) => self.nav_step(true),
            Action::Go(8) => self.reopen_closed(),
            Action::Go(5) => self.page = Page::Settings,
            Action::Go(9) => self.abrir_tarefas_agendadas(ctx, None), // ENCAIXE automacoes: a página Tarefas agendadas.
            Action::Go(page) => {
                self.page = match page {
                    1 => Page::Memory,
                    2 => Page::Graph,
                    3 => Page::Auto,
                    _ => Page::Apps,
                }
            }
            Action::Target(target) => {
                self.target = Some(target);
                self.t3.model.clear();
                self.t3.effort.clear();
                self.new_thread();
            }
            Action::Project(id) => {
                let sem_projeto = id.is_empty();
                self.project = id;
                self.t3.foco.sem_projeto = None;
                self.new_thread();
                if sem_projeto {
                    self.escolher_sem_projeto();
                }
            }
            Action::Recurso(recurso) => self.run_recurso(ctx, recurso),
            Action::PinProject(id) => {
                self.t3.side.prefs.toggle_pin(&id);
                self.save_nav_prefs();
            }
            Action::ProjectSettings(id) => self.open_project_settings(ctx, &id),
            Action::CopyConversation => match self.current_index() {
                Some(index) => {
                    ctx.copy_text(super::super::barra_logica::conversation_text(&self.threads[index]));
                    self.notice("Conversa copiada.", false);
                }
                None => self.notice("Abra uma thread para copiar a conversa.", true),
            },
            Action::RestartSession => match self.current_index() {
                Some(index) => {
                    if self.runs.contains_key(&self.threads[index].id) {
                        self.stop_run(index);
                    }
                    self.notice("Sessão reiniciada: o próximo envio começa um turno novo.", false);
                }
                None => self.notice("Abra uma thread para reiniciar a sessão.", true),
            },
            Action::Theme(mode) => self.set_theme(mode),
            Action::PaletteQuery(query) => self.t3.palette = Some(Palette { query, index: 0, focus: true }),
            Action::AddFolder => self.pick_in_background(ctx, super::segundo_plano::Dialog::Folder, |d, path| {
                d.new_thread();
                d.cwd = path;
            }),
            Action::CloneRepo(url) => self.clone_repo(ctx, url),
            Action::NewRepo(name) => self.new_repo(ctx, name),
            Action::File(path) => {
                if !self.composer.is_empty() && !self.composer.ends_with(' ') {
                    self.composer.push(' ');
                }
                self.composer.push_str(&format!("@{path} "));
                self.t3.focus_composer = true;
            }
        }
    }

    /// Os atalhos do Início: os padrões do t3code, com as trocas da pessoa (`atalhos.json`, janela "Atalhos de teclado").
    pub(in crate::desktop) fn t3_shortcuts(&mut self, ctx: &egui::Context) {
        if self.t3.keys_capture.is_some() {
            return; // a janela de atalhos está esperando uma tecla nova
        }
        self.nav_keys(ctx);
        self.foco_keys(ctx);
        self.atalhos_extra(ctx);
        self.painel_proativo(ctx); // ENCAIXE paineis: useProactivePanels
        self.diff_proativo(ctx); // ENCAIXE paridade-c: diff do turno concluído abre sozinho (useProactivePanels)
        let contexto = self.contexto_de_atalhos(ctx);
        let mut action = None;
        let mut palette = false;
        let mut thread_step: Option<bool> = None;
        let mut thread_key: Option<&str> = None;
        let keys = self.t3.keys.clone();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::U) {
                // `usage.open` do t3code (`mod+u`): abre o Uso.
                action = Some(Action::Go(4));
            }
            for (command, _) in crate::t3::atalhos::CONFIGURABLE {
                // A condição `when` do padrão do T3 (`!terminalFocus`…) vale também para a tecla trocada.
                if let Some(b) = crate::t3::keys::DEFAULTS.iter().find(|b| b.command == *command)
                    && !crate::t3::keys::when_matches(b.when, &contexto)
                {
                    continue;
                }
                // ENCAIXE paridade-b (T3 #40525): todos os atalhos padrão do comando valem, não só o primeiro.
                let apertou = crate::t3::paridade_b::atalhos_irmaos::atalhos_ativos(&keys, command).iter().filter_map(super::atalhos::egui_binding).any(|(modifiers, key)| super::atalhos::consumir_exato(i, modifiers, key));
                if !apertou {
                    continue;
                }
                match *command {
                    "commandPalette.toggle" => palette = true,
                    "chat.new" => action = Some(Action::NewThread),
                    "diff.toggle" => action = Some(Action::ToggleDiff),
                    "terminal.toggle" => action = Some(Action::ToggleTerminal),
                    "sidebar.toggle" => action = Some(Action::ToggleSidebar),
                    "thread.previous" => thread_step = Some(false),
                    "thread.next" => thread_step = Some(true),
                    "thread.rename" | "thread.menu" | "composer.dictate" => thread_key = Some(*command),
                    _ => {}
                }
                break;
            }
        });
        if let Some(command) = thread_key {
            self.thread_key_command(ctx, command);
        }
        if let Some(next) = thread_step {
            let order = super::barra_logica::visible_order(&self.threads, self.t3.side.sort);
            if let Some(id) = crate::t3::timeline::adjacent(&order, self.current.as_ref(), next) {
                action = Some(Action::OpenThread(id));
            }
        }
        if palette {
            self.t3.palette = match self.t3.palette {
                Some(_) => None,
                None => Some(Palette { query: String::new(), index: 0, focus: true }),
            };
        }
        if let Some(action) = action {
            self.run_action(ctx, action);
        }
    }

    /// Lê os modelos e os esforços do CLI em segundo plano (alguns rodam o próprio CLI: um a dois segundos).
    pub(in crate::desktop) fn ensure_catalog(&mut self, ctx: &egui::Context, label: &str) {
        if let Some(rx) = &self.t3.catalog_rx
            && let Ok((key, catalog)) = rx.try_recv()
        {
            self.t3.catalogs.insert(key, catalog);
            self.t3.catalog_rx = None;
        }
        if label.is_empty() || self.t3.catalogs.contains_key(label) || self.t3.catalog_rx.is_some() {
            return;
        }
        let (Some(provider), Some(Harness { delivery: harness::Delivery::Cli { exe, .. }, .. })) =
            (provider_of(label), self.harnesses.iter().find(|h| h.label == label).cloned())
        else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let (key, wake) = (label.to_owned(), ctx.clone());
        thread::spawn(move || {
            let catalog = crate::t3::models::load(provider, &exe);
            let _ = sender.send((key, catalog));
            wake.request_repaint();
        });
        self.t3.catalog_rx = Some(receiver);
    }

    /// O branch e o estado do git da pasta, lidos em segundo plano a cada 8 s.
    pub(in crate::desktop) fn poll_git(&mut self, ctx: &egui::Context, cwd: &str) {
        if let Some(rx) = &self.t3.git_rx
            && let Ok((key, info)) = rx.try_recv()
        {
            self.t3.git.insert(key, info);
            self.t3.git_rx = None;
        }
        let now = ctx.input(|i| i.time);
        let due = now - self.t3.git_at > 8.0 || !self.t3.git.contains_key(cwd);
        if cwd.is_empty() || self.t3.git_rx.is_some() || !due {
            return;
        }
        self.t3.git_at = now;
        let (sender, receiver) = mpsc::channel();
        let (key, wake) = (cwd.to_owned(), ctx.clone());
        thread::spawn(move || {
            let info = diff::git_status(std::path::Path::new(&key));
            let _ = sender.send((key, info));
            wake.request_repaint();
        });
        self.t3.git_rx = Some(receiver);
    }
}
