//! Os dados vivos da janela: vigia de arquivos, leituras em segundo plano, busca e notas abertas.

use super::*;

impl Desktop {
    /// Uma thread confere a cada 1,5 s os arquivos de configuração, os bancos e as pastas de instalação.
    /// Quando algo muda, a tela se atualiza na hora, mesmo com a janela em segundo plano.
    pub(in crate::desktop) fn start_watch(&mut self, ctx: &egui::Context) {
        let (home, local, roaming) = (env_path("USERPROFILE"), env_path("LOCALAPPDATA"), env_path("APPDATA"));
        let mut paths = fontes::watched_paths(&home, &local, &roaming);
        if let Some(index) = Local::acervo_index() {
            paths.push(index.with_extension("sqlite-wal"));
            paths.push(index);
        }
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let mut watch = fontes::Watch::new(paths);
            loop {
                thread::sleep(Duration::from_millis(1500));
                let changed = watch.changed();
                if !changed.is_empty() {
                    if sender.send(changed).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            }
        });
        self.live_rx = Some(receiver);
    }

    pub(in crate::desktop) fn poll_live(&mut self, ctx: &egui::Context, now: f64) {
        let mut changed = Vec::new();
        if let Some(receiver) = &self.live_rx {
            while let Ok(list) = receiver.try_recv() {
                changed.extend(list);
            }
        }
        if !changed.is_empty() {
            let mut names = Vec::new();
            let mut install = false;
            for path in &changed {
                let text = path.to_string_lossy().replace('\\', "/");
                if text.contains("Rizoma/knowledge") {
                    self.acervo_wanted = true;
                    names.push("índice do vault".to_owned());
                    continue;
                }
                if text.contains("/Programs") || text.contains("Codex/bin") || text.contains("hermes/bin") || text.ends_with("claude.exe") {
                    install = true;
                }
                self.fontes_wanted = true;
                names.push(describe_path(&text));
            }
            if install {
                // A busca dos executáveis varre o PATH (pode ter pasta de rede ou do Drive): fora da thread da janela.
                let overrides = self.t3.padroes.as_ref().map(|p| p.exe_paths.clone()).unwrap_or_default();
                self.background(ctx, move || {
                    let mut list = harness::catalog(&harness::Roots::from_env(), Local::openbot_exe().is_some());
                    harness::apply_overrides(&mut list, &overrides);
                    list
                }, |d, list| d.harnesses = list);
            }
            names.dedup();
            self.live_note = format!("{} mudou", names.join(", "));
            self.live_at = now;
        }
        // Sem mudança, uma releitura por minuto mantém relógios e próximos horários em dia.
        if now - self.fontes_last > 60.0 {
            self.fontes_wanted = true;
        }
        if self.fontes_wanted && self.fontes_rx.is_none() && now - self.fontes_last > 2.0
            && let Some(local) = self.local.clone()
        {
            self.fontes_wanted = false;
            self.fontes_last = now;
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = sender.send(local.fontes());
                ctx.request_repaint();
            });
            self.fontes_rx = Some(receiver);
        }
        if let Some(receiver) = &self.fontes_rx
            && let Ok(answer) = receiver.try_recv()
        {
            self.fontes_rx = None;
            match answer {
                Ok(mut fontes) => {
                    if let Some(live) = &self.codex_live {
                        fontes.subs.codex = Some(live.clone());
                    }
                    self.fontes = Some(fontes);
                    self.fontes_error.clear();
                    self.refresh_cli_models(ctx);
                    let first = self.eco.is_none();
                    self.eco = Some(self.build_eco());
                    if first {
                        self.eco_at = now;
                    }
                }
                Err(error) => self.fontes_error = format!("Não li as fontes agora: {error}"),
            }
        }
        // Uso do ChatGPT / Codex direto da conta: ao pedir, e a cada dois minutos enquanto uma tela que o mostra
        // está aberta. Não abre conversa nem gasta cota.
        if let Some(receiver) = &self.codex_rx
            && let Ok(answer) = receiver.try_recv()
        {
            self.codex_rx = None;
            match answer {
                Ok(codex) => {
                    self.codex_note.clear();
                    if let Some(fontes) = &mut self.fontes {
                        fontes.subs.codex = Some(codex.clone());
                    }
                    self.codex_live = Some(codex);
                }
                Err(error) => self.codex_note = error,
            }
        }
        let shows_usage = matches!(self.page, Page::Apps | Page::Home | Page::Graph);
        if (self.usage_force || (shows_usage && now - self.codex_at > 120.0))
            && self.codex_rx.is_none()
            && let Some(Harness { delivery: harness::Delivery::Cli { exe, .. }, .. }) = self.harnesses.iter().find(|h| h.label == "Codex CLI").cloned()
        {
            self.usage_force = false;
            self.codex_at = now;
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = sender.send(crate::uso::codex_rate_limits(&exe).map_err(|error| error.to_string()));
                ctx.request_repaint();
            });
            self.codex_rx = Some(receiver);
        }
        if self.acervo_wanted && self.acervo_rx.is_none()
            && let Some(local) = self.local.clone()
        {
            self.acervo_wanted = false;
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = sender.send(local.acervo());
                ctx.request_repaint();
            });
            self.acervo_rx = Some(receiver);
        }
        if let Some(receiver) = &self.acervo_rx
            && let Ok(answer) = receiver.try_recv()
        {
            self.acervo_rx = None;
            match answer {
                Ok(docs) => {
                    self.acervo = Some(docs);
                    self.acervo_error.clear();
                }
                Err(error) => self.acervo_error = format!("Não li o índice do vault: {error}"),
            }
        }
    }

    /// O grafo de ferramentas a partir dos dados vivos e do modelo fixado em cada CLI.
    pub(in crate::desktop) fn build_eco(&self) -> Ecosystem {
        let bots: Vec<ecosystem::Bot> = match &self.fontes {
            Some(fontes) if !fontes.bots.is_empty() => fontes
                .bots
                .iter()
                .map(|bot| ecosystem::Bot {
                    name: bot.name.clone(),
                    provider: bot.provider.clone(),
                    model: bot.model.clone(),
                    effort: bot.effort.clone(),
                })
                .collect(),
            _ => self
                .inventory
                .bots
                .iter()
                .map(|bot| ecosystem::Bot {
                    name: bot.name.clone(),
                    provider: String::new(),
                    model: bot.model.clone(),
                    effort: String::new(),
                })
                .collect(),
        };
        let mut eco = ecosystem::build(&self.harnesses, &bots, &self.cli_models);
        if self.fontes.as_ref().is_none_or(|f| f.bots.is_empty()) {
            eco.warning = Some(aviso_sem_bots(&self.inventory.checked));
        }
        eco
    }

    pub(in crate::desktop) fn start(&mut self, ctx: &egui::Context, work: impl FnOnce(Local) -> Result<Outcome> + Send + 'static) -> bool {
        if self.pending.is_some() {
            self.notice("Aguarde a operação em andamento.", false);
            return false;
        }
        let Some(local) = self.local.clone() else {
            self.notice("A configuração local do Rizoma está indisponível.", true);
            return false;
        };
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(work(local));
            ctx.request_repaint();
        });
        self.pending = Some(receiver);
        true
    }

    pub(in crate::desktop) fn poll(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        let Some(receiver) = &self.pending else {
            return;
        };
        let answer = match receiver.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("A operação local foi interrompida.".into()),
        };
        self.pending = None;
        match answer {
            Ok(Outcome::Status(vault, version, selected)) => {
                self.vault_ready = vault;
                self.engine_version = version;
                if let Some(selected) = selected {
                    self.take_note(selected);
                }
            }
            Ok(Outcome::Search(hits)) => {
                self.hits = Some(hits);
                self.hits_at = now;
                self.selected = None;
                self.notice("", false);
            }
            Ok(Outcome::Read(note)) => {
                if self.t3.clip {
                    self.t3.clip = false;
                    self.take_note(note);
                } else {
                    self.selected = Some(note);
                    self.notice("", false);
                }
            }
            Ok(Outcome::Saved(text)) => {
                self.saving = false;
                self.draft = None;
                self.notice(text, false);
            }
            Ok(Outcome::ProjectCreated(project)) => {
                self.saving = false;
                self.new_project = None;
                self.projects = self.local.as_ref().map(Local::projects).unwrap_or_default();
                self.apply_project_titles();
                self.project = project.id.clone();
                self.hits = None;
                self.selected = None;
                self.notice(
                    format!(
                        "Projeto {} criado. A ficha está em AI Memory / local/{}/notes/projeto.md.",
                        project.title, project.id
                    ),
                    false,
                );
                if self.page == Page::Memory {
                    self.read(
                        ctx,
                        Source::Memory(project.id),
                        Hit {
                            title: project.title,
                            path: "notes/projeto.md".into(),
                            kind: String::new(),
                            start: None,
                            end: None,
                            text: String::new(),
                        },
                    );
                }
            }
            Err(error) => {
                self.saving = false;
                self.notice(error.to_string(), true);
            }
        }
    }

    pub(in crate::desktop) fn notice(&mut self, text: impl Into<String>, failed: bool) {
        self.feedback = text.into();
        self.failed = failed;
        self.feedback_fresh = true;
    }

    /// Leva uma nota do Acervo ou do AI Memory para o compositor do Início.
    pub(in crate::desktop) fn take_note(&mut self, selected: Selected) {
        if let Source::Memory(project) = &selected.source {
            self.project = project.clone();
        }
        self.push_context(Context {
            title: selected.note.title.clone(),
            source: selected.source.link(&selected.note),
            text: selected.note.text.clone(),
        });
        self.page = Page::Home;
        self.notice(format!("“{}” está no compositor do Início como contexto.", selected.note.title), false);
    }

    /// Busca nas duas memórias de uma vez: o texto das notas do Obsidian e o projeto escolhido do AI Memory.
    /// Se uma das duas falhar, a outra ainda responde.
    pub(in crate::desktop) fn search(&mut self, ctx: &egui::Context, query: String) {
        self.search_scoped(ctx, query, self.mem_scope);
    }

    /// Busca no Obsidian, no AI Memory ou nos dois, sem mudar o filtro da página Memória.
    pub(in crate::desktop) fn search_scoped(&mut self, ctx: &egui::Context, query: String, scope: u8) {
        if query.trim().is_empty() {
            return;
        }
        let (scope, project) = (scope, self.project.clone());
        self.start(ctx, move |local| {
            let mut hits = Vec::new();
            let mut errors = Vec::new();
            if scope != 2 {
                match local.vault_search(&query) {
                    Ok(list) => hits.extend(list.into_iter().map(|h| (Source::Vault, h))),
                    Err(error) => errors.push(format!("Obsidian: {error}")),
                }
            }
            if scope != 1 {
                match local.memory_search(&project, &query) {
                    Ok(list) => hits.extend(list.into_iter().map(|h| (Source::Memory(project.clone()), h))),
                    Err(error) => errors.push(format!("AI Memory: {error}")),
                }
            }
            if hits.is_empty() && !errors.is_empty() {
                return Err(errors.join(" · ").into());
            }
            Ok(Outcome::Search(merge_hits(hits)))
        });
    }

    pub(in crate::desktop) fn read(&mut self, ctx: &egui::Context, source: Source, hit: Hit) {
        self.start(ctx, move |local| {
            let mut note = match &source {
                Source::Vault => local.vault_read(&hit.path, hit.start.unwrap_or(1))?,
                Source::Memory(project) => local.memory_read(project, &hit.path)?,
            };
            if note.title.is_empty() {
                note.title = hit.title;
            }
            Ok(Outcome::Read(Selected { source, note }))
        });
    }

    pub(in crate::desktop) fn read_vault_path(&mut self, ctx: &egui::Context, path: String) {
        let title = path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".md").to_owned();
        self.read(
            ctx,
            Source::Vault,
            Hit { title, path, kind: String::new(), start: None, end: None, text: String::new() },
        );
    }
}

/// O aviso do mapa de modelos quando nenhum bot foi lido agora; `inventario` é a data do inventário instalado (vazia
/// quando não há inventário: aí a frase não promete uma data que não existe).
pub(in crate::desktop) fn aviso_sem_bots(inventario: &str) -> String {
    let inventario = inventario.trim();
    if inventario.is_empty() {
        "Não li os bots do OpenBot agora. Este computador ainda não tem o inventário deles.".into()
    } else {
        format!("Não li os bots do OpenBot agora. Eles vêm do inventário de {inventario}.")
    }
}

#[cfg(test)]
#[path = "../../tests/regression/aviso_de_bots_com_inventario_vazio.rs"]
mod aviso_de_bots_com_inventario_vazio;
