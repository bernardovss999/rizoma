//! A conta do Claude de cada thread, o uso ao vivo das assinaturas e as janelas do Início (`components/usage/UsageLimits.tsx`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/usage/UsageLimits.tsx).

use super::*;
mod janela_uso;

impl Desktop {
    pub(in crate::desktop) fn load_accounts(&mut self) {
        if let Some(local) = &self.local {
            self.ag.accounts = contas::load(&local.data_path("claude-contas.json"));
        } else {
            self.ag.accounts = contas::normalize(Vec::new());
        }
        if self.ag.account.is_empty() {
            self.ag.account = "padrao".into();
        }
    }

    pub(in crate::desktop) fn save_accounts(&mut self) {
        if let Some(local) = &self.local
            && let Err(error) = contas::save(&local.data_path("claude-contas.json"), &self.ag.accounts)
        {
            self.notice(format!("Não gravei as contas: {error}"), true);
        }
    }

    pub(in crate::desktop) fn account_of(&self, id: &str) -> Account {
        let id = if id.is_empty() { self.ag.account.as_str() } else { id };
        self.ag.accounts.iter().find(|a| a.id == id).cloned().unwrap_or_else(Account::default_account)
    }

    /// O par de ambiente da conta do Claude de uma thread (nenhum na Padrão).
    pub(in crate::desktop) fn account_env(&self, thread: &Thread) -> Vec<(String, String)> {
        self.account_of(&thread.account).env().into_iter().collect()
    }

    pub(in crate::desktop) fn claude_exe(&self) -> Option<PathBuf> {
        self.harnesses.iter().find_map(|h| match &h.delivery {
            harness::Delivery::Cli { exe, .. } if is_claude(&h.label) => Some(exe.clone()),
            _ => None,
        })
    }

    pub(in crate::desktop) fn sender(&mut self) -> mpsc::Sender<UsageMsg> {
        if self.ag.channel.is_none() {
            self.ag.channel = Some(mpsc::channel());
        }
        self.ag.channel.as_ref().map(|(s, _)| s.clone()).expect("canal criado acima")
    }

    /// Relê o estado e o uso de uma conta do Claude: `claude auth status` e `claude -p "/usage"` (sem gastar cota).
    pub(in crate::desktop) fn refresh_claude(&mut self, ctx: &egui::Context, account: &Account) {
        let key = format!("claude:{}", account.id);
        let Some(exe) = self.claude_exe() else {
            self.ag.limits_note.insert(key, "Claude Code não está instalado.".into());
            return;
        };
        if !self.ag.loading.insert(key.clone()) {
            return;
        }
        let cwd = self.local.as_ref().map(|l| l.data_path("")).unwrap_or_else(std::env::temp_dir);
        let (sender, account, wake) = (self.sender(), account.clone(), ctx.clone());
        thread::spawn(move || {
            let status = contas::read_status(&exe, &account);
            let logged = status.logged_in;
            let _ = sender.send(UsageMsg::Status(account.id.clone(), status));
            wake.request_repaint();
            if !logged {
                let _ = sender.send(UsageMsg::Limits(account.id.clone(), Err("Sem login nesta conta.".into())));
                wake.request_repaint();
                return;
            }
            let result = contas::read_usage(&exe, &account, &cwd).map(|(list, billing)| {
                let now = crate::local::now_stamp();
                let windows = list
                    .iter()
                    .map(|l| {
                        let id = match (l.window.as_str(), l.model.is_empty()) {
                            ("session", _) => "five_hour".to_string(),
                            (_, true) => "seven_day".to_string(),
                            (_, false) => format!("seven_day_{}", l.model.to_lowercase()),
                        };
                        let (label, minutes) = limits::claude_window(&id);
                        let label = if l.model.is_empty() { label } else { l.title() };
                        let resets_at = contas::reset_stamp(l, &now).and_then(|s| stamp_epoch(&s));
                        Window { id, label, used: l.pct, resets_at, minutes }
                    })
                    .collect();
                (windows, billing)
            });
            let _ = sender.send(UsageMsg::Limits(account.id, result));
            wake.request_repaint();
        });
    }

    /// Um `rate_limit_event` do turno atualiza a janela na hora.
    pub(in crate::desktop) fn apply_rate_limit(&mut self, account: &str, window: &str, pct: f64, resets_at: i64, now: f64) {
        let account = if account.is_empty() { self.ag.account.clone() } else { account.to_owned() };
        let key = format!("claude:{account}");
        let (label, minutes) = limits::claude_window(window);
        let list = self.ag.limits.entry(key.clone()).or_default();
        limits::merge(list, Window { id: window.to_owned(), label, used: pct, resets_at: (resets_at > 0).then_some(resets_at), minutes });
        self.ag.limits_at.insert(key, now);
    }

    /// Recebe o que as leituras em segundo plano devolveram.
    pub(in crate::desktop) fn poll_agentic(&mut self, ctx: &egui::Context, now: f64) {
        if self.ag.accounts.is_empty() {
            self.load_accounts();
        }
        if let Some(which) = self.ag.pending_open.take() {
            self.open_overlay(ctx, which);
        }
        if let Some(text) = self.ag.pending_text.take() {
            let end = text.chars().count();
            self.composer = text;
            let id = Id::new(COMPOSER_ID);
            let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(end))));
            state.store(ctx, id);
            self.t3.focus_composer = true;
        }
        let mut got = Vec::new();
        if let Some((_, rx)) = &self.ag.channel {
            while let Ok(msg) = rx.try_recv() {
                got.push(msg);
            }
        }
        for msg in got {
            match msg {
                UsageMsg::Status(id, status) => {
                    self.ag.status.insert(id, status);
                }
                UsageMsg::Limits(id, result) => {
                    let key = format!("claude:{id}");
                    self.ag.loading.remove(&key);
                    match result {
                        Ok((windows, billing)) => {
                            let list = self.ag.limits.entry(key.clone()).or_default();
                            for w in windows {
                                limits::merge(list, w);
                            }
                            self.ag.limits_at.insert(key.clone(), now);
                            self.ag.limits_note.insert(key, billing);
                        }
                        Err(error) => {
                            self.ag.limits_note.insert(key, error);
                        }
                    }
                }
                UsageMsg::Files(cwd, files) => {
                    self.ag.files_loading.remove(&cwd);
                    self.ag.files.insert(cwd, Arc::new(files));
                }
            }
        }
        // Fecha a janela depois da animação de saída.
        if let Some((_, at)) = self.ag.closing
            && now - at > 0.2
        {
            self.ag.closing = None;
        }
        if self.ag.closing.is_some() || now - self.ag.overlay_at < 0.4 || now - self.ag.menu_at < 0.25 {
            ctx.request_repaint();
        }
    }

    pub(in crate::desktop) fn open_overlay(&mut self, ctx: &egui::Context, which: Overlay) {
        // v0.2.1: o Uso é uma página só (a do T3); a gaveta antiga, com metade do conteúdo, não abre mais.
        if which == Overlay::Uso {
            self.page = Page::Apps;
            return;
        }
        self.abrir_janela(ctx, which);
    }

    /// O item "Uso" da barra lateral: abre (ou fecha, num segundo clique) a gaveta de Uso à direita, sem levar à página.
    pub(in crate::desktop) fn alternar_painel_uso(&mut self, ctx: &egui::Context) {
        self.abrir_janela(ctx, Overlay::Uso);
    }

    fn abrir_janela(&mut self, ctx: &egui::Context, which: Overlay) {
        if self.ag.overlay == Some(which) {
            self.close_overlay(ctx);
            return;
        }
        self.page = Page::Home;
        self.ag.overlay = Some(which);
        self.ag.overlay_at = ctx.input(|i| i.time);
        self.ag.closing = None;
        if which == Overlay::Uso {
            let account = self.current_account();
            let key = format!("claude:{}", account.id);
            let fresh = self.ag.limits_at.get(&key).is_some_and(|at| self.ag.overlay_at - at < 60.0);
            if !fresh {
                self.refresh_claude(ctx, &account);
            }
            self.usage_force = true;
        }
        if which == Overlay::Anexo {
            self.ag.attach_query.clear();
        }
    }

    pub(in crate::desktop) fn close_overlay(&mut self, ctx: &egui::Context) {
        if let Some(which) = self.ag.overlay.take() {
            self.ag.closing = Some((which, ctx.input(|i| i.time)));
        }
    }

    /// A conta da thread aberta, ou a escolhida para as threads novas.
    pub(in crate::desktop) fn current_account(&self) -> Account {
        let id = self.current.as_ref().and_then(|id| self.threads.iter().find(|t| &t.id == id)).map(|t| t.account.clone()).unwrap_or_default();
        self.account_of(&id)
    }

    /// "Claude Max", "Sett · Claude Max"… (ver `contas::account_title`).
    pub(in crate::desktop) fn ag_title(&self, account: &Account) -> String {
        contas::account_title(account, self.ag.status.get(&account.id))
    }

    pub(in crate::desktop) fn set_account(&mut self, ctx: &egui::Context, id: &str) {
        self.ag.account = id.to_owned();
        if let Some(index) = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c))
            && matches!(&self.threads[index].target, Target::Cli { label } | Target::Agent { cli: label, .. } if is_claude(label))
        {
            if self.threads[index].account != id {
                // Outra conta é outra pasta de sessões: a conversa continua numa sessão nova, como o "restart" do t3code.
                self.threads[index].account = id.to_owned();
                self.threads[index].session = None;
                let name = self.account_of(id).name;
                self.threads[index].messages.push(Message { role: Role::Note, text: format!("Conta do Claude trocada para {name}. A próxima mensagem abre uma sessão nova nessa conta."), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
                self.save_threads();
            }
        }
        let account = self.account_of(id);
        if !self.ag.status.contains_key(&account.id) {
            self.refresh_claude(ctx, &account);
        }
        self.remember_padroes();
    }

    // ------------------------------------------------------------------------------------------------------------
    // Janelas dentro do Início
    // ------------------------------------------------------------------------------------------------------------

}
