//! A conta do Claude de cada thread, o uso ao vivo das assinaturas e as janelas do Início (`components/usage/UsageLimits.tsx`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/usage/UsageLimits.tsx).

use super::*;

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

    /// Desenha a janela aberta (ou a que está fechando) por cima do Início, com o véu e a animação do t3code.
    pub(in crate::desktop) fn overlay_ui(&mut self, ctx: &egui::Context, area: Rect) {
        let now = ctx.input(|i| i.time);
        let m = motion::get(ctx);
        let (which, t) = match (self.ag.overlay, self.ag.closing) {
            (Some(w), _) => (w, if m.on { motion::ease_drawer(progress(now, self.ag.overlay_at, 0.32)) } else { 1.0 }),
            (None, Some((w, at))) => (w, if m.on { 1.0 - ease_out_cubic(progress(now, at, 0.18)) } else { 0.0 }),
            (None, None) => return,
        };
        if t <= 0.001 {
            return;
        }
        // Véu: escurece o Início (o balão do anexo não escurece) e fecha ao clicar fora.
        let veil_id = Id::new("t3-veu");
        let painter = ctx.layer_painter(LayerId::new(Order::Middle, veil_id));
        let veil = match which {
            Overlay::Anexo => 0.0,
            Overlay::Uso => 0.16,
            Overlay::Automacao | Overlay::Git | Overlay::Captura | Overlay::Projeto | Overlay::Previa => 0.26,
        };
        painter.rect_filled(area, 0, NAVY.gamma_multiply(veil * t));
        let mut close = false;
        egui::Area::new(veil_id).order(Order::Middle).fixed_pos(area.min).show(ctx, |ui| {
            let response = ui.allocate_rect(Rect::from_min_size(area.min, area.size()), Sense::click());
            if response.clicked() && self.ag.overlay.is_some() {
                close = true;
            }
        });
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && self.ag.overlay.is_some() && self.ag.menu.is_empty() {
            close = true;
        }
        // Geometria de cada janela, como nos mockups: gaveta colada à direita, painel no centro, balão do clipe.
        let mut tail: Option<f32> = None;
        let (rect, offset, radius) = match which {
            Overlay::Uso => {
                let width = 450.0_f32.min(area.width() - 40.0);
                let rect = Rect::from_min_max(pos2(area.right() - width, area.top()), area.right_bottom());
                (rect, vec2((width + 30.0) * (1.0 - t), 0.0), CornerRadius { nw: 22, sw: 22, ne: 0, se: 0 })
            }
            Overlay::Automacao => {
                let width = 860.0_f32.min(area.width() - 50.0);
                let height = (area.height() - 70.0).min(600.0);
                let rect = Rect::from_center_size(area.center(), vec2(width, height));
                (rect, vec2(0.0, 18.0 * (1.0 - t)), CornerRadius::same(12))
            }
            Overlay::Previa => {
                let width = 1240.0_f32.min(area.width() - 40.0);
                let height = (area.height() - 50.0).min(820.0);
                let rect = Rect::from_center_size(area.center(), vec2(width, height));
                (rect, vec2(0.0, 18.0 * (1.0 - t)), CornerRadius::same(12))
            }
            Overlay::Git | Overlay::Captura | Overlay::Projeto => {
                let width = 680.0_f32.min(area.width() - 50.0);
                let height = (area.height() - 70.0).min(640.0);
                let rect = Rect::from_center_size(area.center(), vec2(width, height));
                (rect, vec2(0.0, 18.0 * (1.0 - t)), CornerRadius::same(12))
            }
            Overlay::Anexo => {
                let width = 520.0_f32.min(area.width() - 24.0);
                let height = 380.0_f32.min(area.height() - 120.0);
                let clip = self.ag.clip_rect.unwrap_or(Rect::from_center_size(pos2(area.center().x, area.bottom() - 80.0), Vec2::splat(36.0)));
                let left = (clip.center().x - width + 70.0).clamp(area.left() + 12.0, area.right() - width - 12.0);
                let top = (clip.top() - 16.0 - height).max(area.top() + 8.0);
                tail = Some(clip.center().x);
                (Rect::from_min_size(pos2(left, top), vec2(width, height)), vec2(0.0, 10.0 * (1.0 - t)), CornerRadius::same(12))
            }
        };
        let rect = rect.translate(offset);
        egui::Area::new(Id::new(("t3-janela", which as u8))).order(Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.set_max_width(rect.width());
            ui.multiply_opacity(t);
            let frame = Frame::new()
                .fill(c_paper())
                .stroke(Stroke::new(1.0_f32, c_line()))
                .corner_radius(radius)
                .shadow(Shadow { offset: [0, 10], blur: 28, spread: 0, color: c_ink().gamma_multiply(0.16) })
                .inner_margin(Margin { left: 18, right: 14, top: 14, bottom: 12 })
                .show(ui, |ui| {
                    ui.set_width(rect.width() - 40.0);
                    ui.set_max_width(rect.width() - 40.0);
                    ui.set_height(rect.height() - 32.0);
                    ui.horizontal(|ui| {
                        let (title, size) = match which {
                            Overlay::Uso => ("Uso", 28.0),
                            Overlay::Automacao => ("Automações", 28.0),
                            Overlay::Anexo => ("Anexar contexto", 20.0),
                            Overlay::Git => ("Commit e PR", 28.0),
                            Overlay::Captura => ("Guardar na memória", 28.0),
                            Overlay::Projeto => ("Configurar o projeto", 28.0),
                            Overlay::Previa => ("Prévia do site", 28.0),
                        };
                        ui.label(display(title, size, c_ink()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if close_button(ui).on_hover_text("Fechar (Esc)").clicked() {
                                close = true;
                            }
                            if which == Overlay::Uso {
                                let account = self.current_account();
                                let busy = self.ag.loading.contains(&format!("claude:{}", account.id));
                                if busy {
                                    ui.spinner();
                                } else if outline_button(ui, Some(Icon::Refresh), "Atualizar agora", false).on_hover_text("Relê a conta do Claude (/usage, sem gastar cota) e o ChatGPT pela conta.").clicked() {
                                    self.refresh_claude(ui.ctx(), &account);
                                    self.usage_force = true;
                                }
                            }
                        });
                    });
                    if which != Overlay::Anexo {
                        divider(ui);
                    }
                    let footer = if matches!(which, Overlay::Anexo | Overlay::Git | Overlay::Captura | Overlay::Projeto | Overlay::Previa) { 0.0 } else { 74.0 };
                    let body = (ui.available_height() - footer).max(80.0);
                    egui::ScrollArea::vertical().id_salt(("t3-janela-rolagem", which as u8)).max_height(body).auto_shrink([false, false]).show(ui, |ui| match which {
                        Overlay::Uso => {
                            self.usage_body(ui, true);
                            divider(ui);
                            self.history_compact(ui);
                        }
                        Overlay::Automacao => self.automation_body(ui),
                        Overlay::Anexo => self.attach_body(ui),
                        Overlay::Git => self.git_body(ui),
                        Overlay::Captura => self.capture_body(ui),
                        Overlay::Projeto => self.project_body(ui),
                        Overlay::Previa => self.preview_body(ui),
                    });
                    match which {
                        Overlay::Uso => {
                            divider(ui);
                            let key = format!("claude:{}", self.current_account().id);
                            let text = match self.ag.limits_at.get(&key) {
                                Some(at) => format!("atualizado há {}", ago(now - at)),
                                None => "ainda sem leitura desta conta".into(),
                            };
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                icon(ui.painter(), r, Icon::Refresh, c_muted());
                                ui.label(RichText::new(text).size(13.0).color(c_muted()));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.add(egui::Label::new(RichText::new("Abrir a aba inteira").size(13.0).color(crate::tema::c_link()).underline()).sense(Sense::click())).clicked() {
                                        self.page = Page::Apps;
                                        close = true;
                                    }
                                });
                            });
                        }
                        Overlay::Automacao => {
                            ui.add_space(6.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if outline_button(ui, Some(Icon::External), "Abrir a aba inteira", false).clicked() {
                                    self.page = Page::Auto;
                                    close = true;
                                }
                            });
                        }
                        Overlay::Anexo | Overlay::Git | Overlay::Captura | Overlay::Projeto | Overlay::Previa => {}
                    }
                })
                .response;
            // A ponta do balão, apontando para o clipe.
            if let Some(x) = tail {
                let x = x.clamp(frame.rect.left() + 30.0, frame.rect.right() - 30.0);
                let base = frame.rect.bottom() - 1.0;
                let points = vec![pos2(x - 11.0, base), pos2(x + 11.0, base), pos2(x, base + 14.0)];
                ui.painter().add(egui::Shape::convex_polygon(points.clone(), c_paper(), Stroke::NONE));
                ui.painter().line_segment([points[0], points[2]], Stroke::new(1.0_f32, c_line()));
                ui.painter().line_segment([points[1], points[2]], Stroke::new(1.0_f32, c_line()));
            }
        });
        if close {
            self.close_overlay(ctx);
        }
        // Uma ação que abriu um formulário das esteiras fecha a janela, para o formulário ficar à frente.
        if (self.editor.is_some() || self.confirm.is_some() || self.linker.is_some() || self.creator.as_ref().is_some_and(|c| !c.inline)) && self.ag.overlay == Some(Overlay::Automacao) {
            self.close_overlay(ctx);
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Uso: conta, modelo, contexto e limites
    // ------------------------------------------------------------------------------------------------------------

    /// O corpo do Uso, no Início (`compact`) e no topo da aba Uso.
    pub(in crate::desktop) fn usage_body(&mut self, ui: &mut Ui, compact: bool) {
        let ctx = ui.ctx().clone();
        let now_secs = utc_now();
        let current = self.current.as_ref().and_then(|id| self.threads.iter().position(|t| &t.id == id));
        let target = current.map(|i| self.threads[i].target.clone()).or_else(|| self.target.clone());
        let cli = match &target {
            Some(Target::Cli { label }) | Some(Target::Agent { cli: label, .. }) => Some(label.clone()),
            _ => None,
        };
        // --- Conta do Claude: a conta escolhida num seletor e "+ Adicionar conta" ao lado.
        section_title(ui, "Conta do Claude");
        let selected = self.current_account();
        let status = self.ag.status.get(&selected.id).cloned();
        ui.horizontal(|ui| {
            let label = contas::account_title(&selected, status.as_ref());
            let pick = select_box(ui, &self.logos, Some(crate::ecosystem::Logo::Claude), &label, 0.0);
            Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                ui.set_min_width(300.0);
                for account in self.ag.accounts.clone() {
                    let st = self.ag.status.get(&account.id).cloned();
                    let plan = st.as_ref().map(contas::plan_label).unwrap_or_else(|| "estado não lido".into());
                    let email = st.as_ref().map(|s| s.email.clone()).unwrap_or_default();
                    let text = format!("{} · {plan}{}", account.name, if email.is_empty() { String::new() } else { format!("  ·  {email}") });
                    if ui.selectable_label(account.id == selected.id, text).clicked() {
                        self.set_account(&ctx, &account.id);
                        ui.close();
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if outline_button(ui, Some(Icon::Plus), "Adicionar conta", self.ag.adding).clicked() {
                    self.ag.adding = !self.ag.adding;
                }
            });
        });
        let email = status.as_ref().map(|s| s.email.clone()).unwrap_or_default();
        let place = if selected.is_default() { "~/.claude".to_string() } else { short_path(&selected.dir) };
        ui.label(RichText::new(if email.is_empty() { place } else { format!("{place} · {email}") }).size(12.0).color(c_muted()));
        if status.as_ref().is_some_and(|s| !s.logged_in) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Esta conta ainda não tem login.").size(12.5).color(CORAL));
                if small_btn(ui, "Entrar").clicked()
                    && let Some(exe) = self.claude_exe()
                {
                    match contas::open_login(&exe, &selected, false) {
                        Ok(()) => self.notice("Um console abriu com o login do Claude. Depois de entrar, clique em Atualizar agora.", false),
                        Err(e) => self.notice(format!("Não abri o login: {e}"), true),
                    }
                }
            });
        }
        if self.ag.adding {
            let open = ctx.animate_bool_with_time(Id::new("adicionar-conta"), true, if motion::get(&ctx).on { 0.2 } else { 0.0 });
            ui.scope(|ui| {
                ui.multiply_opacity(open);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    ui.add(egui::TextEdit::singleline(&mut self.ag.new_account).margin(Margin::symmetric(10, 7)).hint_text("Nome da conta").desired_width(150.0));
                    let ready = !self.ag.new_account.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new(bold("Assinatura", 13.0, c_ink())).fill(MINT).corner_radius(CONTROL_RADIUS)).on_hover_text("Cria uma pasta de configuração só desta conta e abre o login do Claude.").clicked() {
                        self.add_account(false);
                        self.ag.adding = false;
                    }
                    if ui.add_enabled(ready, egui::Button::new(bold("Console (API)", 13.0, c_ink())).fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS)).on_hover_text("Conta cobrada por uso no Anthropic Console.").clicked() {
                        self.add_account(true);
                        self.ag.adding = false;
                    }
                });
            });
        }
        if !compact {
            ui.label(RichText::new("Cada conta é uma pasta de configuração do Claude Code (CLAUDE_CONFIG_DIR). Trocar a conta de uma thread abre uma sessão nova nela.").size(12.0).color(c_muted()));
        }
        divider(ui);

        // --- Modelo desta thread e esforço, lado a lado.
        if let Some(cli) = &cli {
            self.ensure_catalog(&ctx, cli);
            self.resolve_model(cli);
            let catalog = self.t3.catalog(cli).cloned();
            let running = current.is_some_and(|i| self.runs.contains_key(&self.threads[i].id));
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    section_title(ui, if current.is_some() { "Modelo desta thread" } else { "Modelo da thread nova" });
                    let label = match &catalog {
                        None => "Lendo os modelos…".to_string(),
                        Some(c) if self.t3.model.is_empty() => c
                            .default_model
                            .as_ref()
                            .and_then(|d| c.models.iter().find(|m| &m.id == d))
                            .map(|m| format!("Padrão · {}", m.label))
                            .unwrap_or_else(|| "Padrão do CLI".into()),
                        Some(c) => c.models.iter().find(|m| m.id == self.t3.model).map(|m| m.label.clone()).unwrap_or_else(|| crate::t3::models::versioned_label(&self.t3.model, "")),
                    };
                    let pick = select_box(ui, &self.logos, Some(crate::ecosystem::harness_logo(cli)), &label, 200.0);
                    if let Some(catalog) = &catalog {
                        Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                            ui.set_min_width(230.0);
                            for model in &catalog.models {
                                if menu_row(ui, &self.logos, Some(crate::ecosystem::harness_logo(cli)), &model.label, self.t3.model == model.id).on_hover_text(&model.id).clicked() {
                                    self.pick_model(model.id.clone());
                                    ui.close();
                                }
                            }
                        });
                    }
                });
                if let Some(catalog) = &catalog {
                    let efforts = catalog.efforts_for((!self.t3.model.is_empty()).then_some(self.t3.model.as_str())).to_vec();
                    if !efforts.is_empty() {
                        ui.add_space(10.0);
                        let (sep, _) = ui.allocate_exact_size(vec2(1.0, 62.0), Sense::hover());
                        ui.painter().line_segment([sep.center_top() + vec2(0.0, 22.0), sep.center_bottom()], Stroke::new(1.0_f32, c_line()));
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            section_title(ui, "Esforço");
                            ui.horizontal(|ui| {
                                let current_effort = if self.t3.effort.is_empty() { catalog.default_effort.clone().or_else(|| efforts.iter().find(|e| *e == "medium").cloned()) } else { Some(self.t3.effort.clone()) };
                                effort_bars(ui, &efforts, current_effort.as_deref());
                                let label = if self.t3.effort.is_empty() { "Padrão".to_string() } else { crate::t3::models::effort_label(&self.t3.effort) };
                                let pick = select_box(ui, &self.logos, None, &label, 100.0);
                                Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                                    ui.set_min_width(180.0);
                                    if menu_row(ui, &self.logos, None, "Padrão", self.t3.effort.is_empty()).clicked() {
                                        self.set_effort(String::new());
                                        ui.close();
                                    }
                                    for effort in &efforts {
                                        if menu_row(ui, &self.logos, None, &crate::t3::models::effort_label(effort), &self.t3.effort == effort).on_hover_text(effort_hint(effort)).clicked() {
                                            self.set_effort(effort.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        });
                    }
                }
            });
            let note = if running { "Vale a partir da próxima mensagem; o turno atual continua no modelo dele." } else { "Vale a partir da próxima mensagem, na mesma conversa." };
            ui.label(RichText::new(note).size(12.0).color(c_muted()));
            divider(ui);
        }

        // --- Contexto e uso da thread
        if let Some(i) = current {
            let thread = &self.threads[i];
            if let Some(last) = thread.messages.iter().rev().find(|m| m.role == Role::Agent && m.context_used > 0) {
                section_title(ui, "Contexto da thread");
                let window = if last.context_window > 0 { last.context_window } else { limits::default_context_window(&last.model).unwrap_or(0) };
                context_bar(ui, last.context_used, window, &crate::t3::models::versioned_label(&last.model, ""));
                divider(ui);
            }
            if let Some(last) = thread.messages.iter().rev().find(|m| m.role == Role::Agent) {
                section_title(ui, "Medição do último turno");
                if let Some(details) = &last.usage_details {
                    ui.horizontal_wrapped(|ui| {
                        for (label, value) in [
                            ("Entrada nova", details.uncached),
                            ("Cache lido", details.cache_read),
                            ("Cache gravado", details.cache_write),
                            ("Raciocínio na saída", details.reasoning),
                        ] {
                            if let Some(value) = value {
                                ui.label(RichText::new(format!("{label}  {}", fontes::human_tokens(value))).size(12.0).color(c_muted()));
                            }
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    let attempts = format!("{} passos · {} falhas de ferramenta · {} erros do turno", last.tools.len(), last.tool_failures, last.run_errors);
                    ui.label(RichText::new(attempts).size(12.0).color(c_muted()));
                    if let Some(ms) = last.idle_ms {
                        ui.label(RichText::new(format!("Após {} de pausa", crate::t3::timeline::duration_label(ms))).size(12.0).color(c_muted()));
                    }
                    if let Some(ms) = last.first_text_ms {
                        ui.label(RichText::new(format!("Primeiro texto em {:.2} s", ms as f64 / 1000.0)).size(12.0).color(c_muted()));
                    }
                    if last.secs > 0.0 {
                        ui.label(RichText::new(format!("Turno em {:.2} s", last.secs)).size(12.0).color(c_muted()));
                    }
                });
                if let Some(result) = &last.verification {
                    ui.label(bold(result.label(), 12.0, if result.failed() { CORAL } else { TEAL }));
                    if result.failed() { ui.collapsing("Saída da verificação", |ui| { ui.label(&result.detail); }); }
                }
                divider(ui);
            }
            let mut by_model: Vec<crate::sessions::ModelUse> = Vec::new();
            for message in &thread.messages {
                for m in &message.models {
                    match by_model.iter_mut().find(|x| x.model == m.model) {
                        Some(x) => {
                            x.input_tokens += m.input_tokens;
                            x.output_tokens += m.output_tokens;
                            x.cost_usd += m.cost_usd;
                            x.details = x.details.take().zip(m.details.as_ref()).map(|(a, b)| {
                                let sum = |x: Option<u64>, y: Option<u64>| x.zip(y).map(|(x, y)| x.saturating_add(y));
                                crate::sessions::TokenDetails {
                                    uncached: sum(a.uncached, b.uncached),
                                    cache_read: sum(a.cache_read, b.cache_read),
                                    cache_write: sum(a.cache_write, b.cache_write),
                                    reasoning: sum(a.reasoning, b.reasoning),
                                }
                            });
                        }
                        None => by_model.push(m.clone()),
                    }
                }
            }
            if !by_model.is_empty() {
                section_title(ui, "Uso por modelo nesta thread");
                egui::Grid::new(("uso-modelos", &thread.id)).num_columns(4).spacing(vec2(14.0, 4.0)).show(ui, |ui| {
                    for m in &by_model {
                        ui.label(bold(crate::t3::models::versioned_label(&m.model, ""), 13.0, c_ink()));
                        let input = ui.label(RichText::new(format!("{} entrada", limits::tokens_short(m.input_tokens))).size(12.5).color(c_muted()));
                        if let Some(details) = &m.details {
                            let count = |n: Option<u64>| n.map(fontes::human_tokens).unwrap_or_else(|| "indisponível".into());
                            input.on_hover_text(format!("Sem leitura de cache {}\nCache lido {}\nCache gravado {}", count(details.uncached), count(details.cache_read), count(details.cache_write)));
                        }
                        ui.label(RichText::new(format!("{} saída", limits::tokens_short(m.output_tokens))).size(12.5).color(c_muted()));
                        ui.label(RichText::new(fontes::money(m.cost_usd)).size(12.5).color(c_muted())).on_hover_text("Preço de tabela que o CLI informa. Na assinatura, o que conta são os limites.");
                        ui.end_row();
                    }
                });
                divider(ui);
            }
        }

        // --- Limites das assinaturas, em cartões com uma linha por janela.
        let key = format!("claude:{}", selected.id);
        section_title(ui, if selected.is_default() { "Limites do Claude".to_string() } else { format!("Limites do Claude · {}", selected.name) }.as_str());
        let windows = self.ag.limits.get(&key).cloned().unwrap_or_default();
        if windows.is_empty() && !self.ag.loading.contains(&key) && !self.ag.limits_note.contains_key(&key) {
            // Primeira vez que a conta aparece: lê o uso uma vez (o /usage não gasta cota).
            self.refresh_claude(&ctx, &selected);
        }
        if windows.is_empty() {
            let note = self.ag.limits_note.get(&key).cloned().unwrap_or_else(|| if self.ag.loading.contains(&key) { "Lendo o uso da conta…".into() } else { "Sem leitura ainda. Clique em Atualizar agora.".into() });
            ui.label(RichText::new(note).size(12.5).color(c_muted()));
        } else {
            limits_card(ui, &windows, now_secs, TEAL);
        }
        let codex = self.codex_live.clone().or_else(|| self.fontes.as_ref().and_then(|f| f.subs.codex.clone()));
        if let Some(codex) = codex {
            divider(ui);
            section_title(ui, &format!("ChatGPT / Codex · {}", plan_name(&codex.plan)));
            limits_card(ui, &codex_windows(&codex), now_secs, TEAL);
            let source = if codex.live { "da conta, agora" } else { "do último turno gravado" };
            ui.label(RichText::new(format!("lido {source} · {}", codex.at)).size(11.5).color(c_muted()));
        }
        if let Some(desktop) = self.fontes.as_ref().and_then(|f| f.subs.desktop.clone()) {
            let list: Vec<Window> = [("five_hour", &desktop.five), ("seven_day", &desktop.week)]
                .into_iter()
                .filter_map(|(id, w)| {
                    w.as_ref().map(|w| {
                        let (label, minutes) = limits::claude_window(id);
                        Window { id: id.into(), label, used: w.pct, resets_at: None, minutes }
                    })
                })
                .collect();
            if !list.is_empty() {
                divider(ui);
                section_title(ui, "Claude Desktop");
                limits_card(ui, &list, now_secs, TEAL);
            }
        }
    }

    pub(in crate::desktop) fn set_effort(&mut self, effort: String) {
        self.t3.effort = effort.clone();
        if let Some(i) = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c)) {
            self.threads[i].effort = effort;
            self.save_threads();
        }
        self.remember_padroes();
    }

    pub(in crate::desktop) fn pick_model(&mut self, id: String) {
        let current = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c));
        self.t3.model = id.clone();
        self.t3.effort.clear();
        if let Some(i) = current {
            self.threads[i].model = id;
            self.threads[i].effort.clear();
            self.save_threads();
        }
        self.remember_padroes();
    }

    pub(in crate::desktop) fn add_account(&mut self, console: bool) {
        let name = self.ag.new_account.trim().to_owned();
        let id = contas::new_id(&name, &self.ag.accounts);
        let Some(local) = &self.local else { return };
        let dir = local.data_path("claude-contas").join(&id);
        let account = Account { id: id.clone(), name: name.clone(), dir: dir.display().to_string() };
        self.ag.accounts.push(account.clone());
        self.save_accounts();
        self.ag.new_account.clear();
        match self.claude_exe().map(|exe| contas::open_login(&exe, &account, console)) {
            Some(Ok(())) => self.notice(format!("Conta “{name}” criada. Entre no console que abriu e clique em Atualizar agora."), false),
            Some(Err(e)) => self.notice(format!("Conta criada, mas não abri o login: {e}"), true),
            None => self.notice("Conta criada. Instale o Claude Code para entrar nela.", true),
        }
        self.ag.account = id;
    }
}
