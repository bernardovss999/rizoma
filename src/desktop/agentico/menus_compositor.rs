//! Os menus `@` e `/` do compositor e os comandos.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ComposerCommandMenu.tsx, useComposerMenuItems.ts).

use super::*;

/// Folga entre a borda do menu `@` e `/` e as linhas.
const LINHA_MENU_FOLGA: f32 = 6.0;

impl Desktop {
    pub(in crate::desktop) fn push_context(&mut self, context: Context) {
        if !self.contexts.iter().any(|c| c.source == context.source) {
            self.contexts.push(context);
        }
    }

    /// As fichas do que vai com a próxima mensagem, com o x para tirar.
    pub(in crate::desktop) fn context_chips(&mut self, ui: &mut Ui) {
        let mut remove_ctx = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(espaco::LINHA, espaco::LINHA);
            for (i, context) in self.contexts.iter().enumerate() {
                let icone = if context.source.starts_with("conversa:") { Icon::Chat } else { Icon::File };
                if removable_chip(ui, icone, &context.title, &context.source) {
                    remove_ctx = Some(i);
                }
            }
        });
        if let Some(i) = remove_ctx {
            self.contexts.remove(i);
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Compositor: menus @ e /, comandos e fila
    // ------------------------------------------------------------------------------------------------------------

    /// Antes de desenhar o compositor: as teclas do menu aberto (setas, Enter, Tab, Esc) são dele, não do texto.
    pub(in crate::desktop) fn menu_keys(&mut self, ui: &mut Ui) -> Option<usize> {
        if self.ag.menu.is_empty() {
            return None;
        }
        let n = self.ag.menu.len();
        let mut pick = None;
        ui.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                self.ag.menu_index = (self.ag.menu_index + 1) % n;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                self.ag.menu_index = (self.ag.menu_index + n - 1) % n;
            }
            if i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab) {
                pick = Some(self.ag.menu_index.min(n - 1));
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                self.ag.menu_hidden_for = Some(self.composer.clone());
                self.ag.menu.clear();
            }
        });
        pick
    }

    /// Depois do compositor: lê o gatilho na palavra do cursor e monta o menu. `picked` é o item escolhido pelo
    /// teclado neste quadro.
    pub(in crate::desktop) fn composer_menu(&mut self, ui: &mut Ui, edit: &egui::Response, picked: Option<usize>) {
        let ctx = ui.ctx().clone();
        let id = Id::new(COMPOSER_ID);
        if let Some(index) = picked
            && let Some(item) = self.ag.menu.get(index).cloned()
        {
            self.pick_menu(&ctx, item);
            return;
        }
        let cursor = egui::TextEdit::load_state(&ctx, id).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index);
        let trigger = match cursor {
            Some(c) if edit.has_focus() => composer::detect_trigger(&self.composer, c),
            _ => None,
        };
        // T3 #37122: só editar o texto abre sugestões; mover o cursor mantém aberto o mesmo gatilho e fecha o resto.
        let id_texto = Id::new("compositor-texto-anterior");
        let texto_mudou = ctx.data(|d| d.get_temp::<String>(id_texto)).as_deref() != Some(self.composer.as_str());
        ctx.data_mut(|d| d.insert_temp(id_texto, self.composer.clone()));
        let trigger = trigger.filter(|t| texto_mudou || composer::mesmo_gatilho(self.ag.menu_trigger.as_ref(), Some(t)));
        if self.ag.menu_hidden_for.as_deref() == Some(self.composer.as_str()) {
            self.ag.menu.clear();
            return;
        }
        self.ag.menu_hidden_for = None;
        let Some(trigger) = trigger else {
            self.ag.menu.clear();
            self.ag.menu_trigger = None;
            return;
        };
        let items: Vec<MenuItem> = match trigger.kind {
            TriggerKind::Slash => composer::rank_commands(&trigger.query)
                .into_iter()
                .map(|(name, arg, about)| MenuItem {
                    label: if arg.is_empty() { format!("/{name}") } else { format!("/{name} <{arg}>") },
                    detail: about.into(),
                    insert: format!("/{name}"),
                    run: arg.is_empty().then_some(name),
                    thread: None,
                })
                .collect(),
            TriggerKind::Path => {
                let cwd = self.work_cwd();
                let mut items = match self.files_for(&ctx, &cwd) {
                    Some(files) => composer::rank_files(&files, &trigger.query, 5)
                        .into_iter()
                        // Nomes do macOS em NFD aparecem compostos no menu (T3 #39610); o que entra no texto é o caminho real.
                        .map(|p| MenuItem { label: crate::contratos::navegacao_pastas::nfc(p.rsplit('/').next().unwrap_or(p)), detail: crate::contratos::navegacao_pastas::nfc(p), insert: format!("@{p}"), run: None, thread: None })
                        .collect(),
                    None => vec![MenuItem { label: "Lendo os arquivos da pasta…".into(), detail: String::new(), insert: String::new(), run: None, thread: None }],
                };
                let atual = self.current.clone();
                for id in composer::conversas_para_mencao(atual.as_deref(), self.threads.iter().map(|t| (t.id.as_str(), t.title.as_str(), t.archived)), &trigger.query) {
                    let Some(titulo) = self.threads.iter().find(|t| t.id == id).map(|t| t.title.clone()) else { continue };
                    items.push(MenuItem { label: titulo, detail: "Conversa".into(), insert: String::new(), run: None, thread: Some(id.to_owned()) });
                }
                items
            }
        };
        if self.ag.menu_trigger.as_ref() != Some(&trigger) {
            if self.ag.menu.is_empty() {
                self.ag.menu_at = ctx.input(|i| i.time);
            }
            self.ag.menu_index = 0;
        }
        self.ag.menu_trigger = Some(trigger);
        self.ag.menu = items;
        if self.ag.menu.is_empty() {
            return;
        }
        // O menu sobe do compositor, como no t3code.
        let anchor = self.ag.composer_rect.unwrap_or(edit.rect);
        let m = motion::get(&ctx);
        let t = if m.on { motion::ease_drawer(progress(m.now, self.ag.menu_at, 0.18)) } else { 1.0 };
        let width = anchor.width().min(520.0);
        // Linhas de 32 px com 2 de intervalo e 6 de folga em volta (o `Command` do t3code: itens de 8 px de raio).
        let height = self.ag.menu.len() as f32 * (altura::PADRAO + espaco::XXS) + 2.0 * LINHA_MENU_FOLGA - espaco::XXS;
        let pos = pos2(anchor.left(), anchor.top() - height - 6.0 + 8.0 * (1.0 - t));
        let mut clicked = None;
        egui::Area::new(Id::new("t3-menu-compositor")).order(Order::Foreground).fixed_pos(pos).show(&ctx, |ui| {
            ui.multiply_opacity(t);
            Frame::new()
                .fill(c_card())
                .stroke(Stroke::new(1.0_f32, c_line()))
                .corner_radius(CONTROL_RADIUS)
                .shadow(Shadow { offset: [0, 6], blur: 22, spread: 0, color: c_ink().gamma_multiply(0.14) })
                .inner_margin(Margin::same(LINHA_MENU_FOLGA as i8))
                .show(ui, |ui| {
                    ui.set_width(width - 2.0 * LINHA_MENU_FOLGA);
                    ui.spacing_mut().item_spacing.y = espaco::XXS;
                    for (i, item) in self.ag.menu.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(vec2(width - 2.0 * LINHA_MENU_FOLGA, altura::PADRAO), Sense::click());
                        let on = i == self.ag.menu_index || response.hovered();
                        if on {
                            // Destaque neutro (`bg-accent`), não menta: o mesmo dos itens dos outros menus.
                            ui.painter().rect_filled(rect, raio::CONTROLE, camada(estado::SELECIONADO, 1.0));
                        }
                        let which = if item.insert.starts_with('/') { Icon::Bolt } else { Icon::File };
                        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(icone::PADRAO)), which, if on { c_ink() } else { c_muted() });
                        let label = ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, &item.label, font(tipo::CONTROLE, "dm-bold"), c_ink());
                        let room = rect.right() - label.right() - 20.0;
                        if room > 40.0 && !item.detail.is_empty() {
                            let mut detail = item.detail.clone();
                            while detail.chars().count() > 6 && ui.painter().layout_no_wrap(detail.clone(), FontId::proportional(tipo::SECUNDARIO), c_muted()).size().x > room {
                                detail = format!("…{}", detail.chars().skip(4).collect::<String>().trim_start_matches('…'));
                            }
                            ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, detail, FontId::proportional(tipo::SECUNDARIO), c_muted());
                        }
                        if response.clicked() {
                            clicked = Some(item.clone());
                        }
                    }
                });
        });
        if let Some(item) = clicked {
            self.pick_menu(&ctx, item);
        }
    }

    pub(in crate::desktop) fn pick_menu(&mut self, ctx: &egui::Context, item: MenuItem) {
        let Some(trigger) = self.ag.menu_trigger.clone() else { return };
        self.ag.menu.clear();
        self.ag.menu_trigger = None;
        if let Some(id) = item.thread.clone() {
            let (text, cursor) = composer::apply_trigger(&self.composer, &trigger, "");
            self.composer = text;
            let mut state = egui::TextEdit::load_state(ctx, Id::new(COMPOSER_ID)).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(cursor))));
            state.store(ctx, Id::new(COMPOSER_ID));
            if let Some(thread) = self.threads.iter().find(|t| t.id == id) {
                let titulo = thread.title.clone();
                let trecho = thread.messages.iter().rev().find(|m| !m.text.trim().is_empty()).map(|m| m.text.chars().take(1_500).collect()).unwrap_or_default();
                self.push_context(Context { title: titulo, source: format!("conversa:{id}"), text: trecho });
            }
            self.t3.focus_composer = true;
            return;
        }
        if item.insert.is_empty() {
            return;
        }
        if let Some(name) = item.run {
            self.composer.clear();
            self.run_command(ctx, name, "");
            return;
        }
        let (text, cursor) = composer::apply_trigger(&self.composer, &trigger, &item.insert);
        self.composer = text;
        let id = Id::new(COMPOSER_ID);
        let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(cursor))));
        state.store(ctx, id);
        self.t3.focus_composer = true;
    }

    /// Roda um comando do compositor. Devolve falso quando o nome não é um comando.
    pub(in crate::desktop) fn run_command(&mut self, ctx: &egui::Context, name: &str, arg: &str) -> bool {
        let current = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c));
        let cli = current
            .map(|i| self.threads[i].target.clone())
            .or_else(|| self.target.clone())
            .and_then(|t| match t {
                Target::Cli { label } | Target::Agent { cli: label, .. } => Some(label),
                Target::Bot { .. } => None,
            });
        match name {
            "modelo" => {
                let found = cli.as_deref().and_then(|c| self.t3.catalog(c)).and_then(|c| composer::match_model(&c.models, arg)).map(|m| (m.id.clone(), m.label.clone()));
                match found {
                    Some((id, label)) => {
                        self.pick_model(id);
                        self.notice(format!("Modelo: {label}. Vale a partir da próxima mensagem."), false);
                    }
                    None if arg.trim().is_empty() => self.open_overlay(ctx, Overlay::Uso),
                    None => self.notice(format!("Não achei o modelo “{arg}” neste CLI. Abra o Uso para ver a lista."), true),
                }
            }
            "esforco" => match composer::match_effort(arg) {
                Some(effort) => {
                    self.t3.effort = effort.to_owned();
                    if let Some(i) = current {
                        self.threads[i].effort = effort.to_owned();
                        self.save_threads();
                    }
                    self.notice(format!("Esforço: {}.", crate::t3::models::effort_label(effort).to_lowercase()), false);
                }
                None => self.notice("Use /esforco baixo, médio, alto, muito alto ou máximo.", true),
            },
            "conta" => {
                let wanted = crate::t3::keys::fold_query(arg);
                let found = self.ag.accounts.iter().find(|a| crate::t3::keys::fold_query(&a.name) == wanted || a.id == wanted).map(|a| a.id.clone());
                match found {
                    Some(id) => self.set_account(ctx, &id),
                    None => self.open_overlay(ctx, Overlay::Uso),
                }
            }
            "planejar" => self.set_mode("plan"),
            "criar" => self.set_mode("create"),
            "conversar" => self.set_mode("talk"),
            "limpar" => {
                if let Some(i) = current {
                    self.threads[i].session = None;
                    self.threads[i].messages.push(Message { role: Role::Note, text: "Sessão nova: a próxima mensagem começa sem o histórico da conversa no agente.".into(), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
                    self.save_threads();
                }
            }
            "compactar" => {
                if cli.as_deref().is_some_and(is_claude) && current.is_some() {
                    self.composer = "/compact".into();
                    self.send(ctx);
                } else {
                    self.notice("Compactar existe no Claude Code, numa thread já aberta.", true);
                }
            }
            "novo" => self.new_thread(),
            "uso" => self.open_overlay(ctx, Overlay::Uso),
            "automacoes" => self.open_overlay(ctx, Overlay::Automacao),
            "contexto" => self.open_overlay(ctx, Overlay::Anexo),
            "diff" => self.t3.diff_open = !self.t3.diff_open,
            "terminal" => self.t3.term_open = !self.t3.term_open,
            _ => return false,
        }
        true
    }
}
