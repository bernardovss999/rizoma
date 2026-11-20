//! O histórico de uso em matriz (conta, modelo, máquina e entrada) e os preços.

use super::*;

impl Desktop {
    /// Põe os preços personalizados das Configurações por cima da tabela.
    pub(in crate::desktop) fn apply_custom_prices(&mut self) {
        for (model, [input, output]) in self.padroes().prices {
            self.ex.prices.set_custom(&model, input, output);
        }
    }

    pub(in crate::desktop) fn refresh_history(&mut self, ctx: &egui::Context, force: bool) {
        if self.ex.loading {
            return;
        }
        let now = ctx.input(|i| i.time);
        if !force && self.ex.loaded_at.is_some_and(|at| now - at < 120.0) {
            return;
        }
        let Some(local) = &self.local else { return };
        let data = local.data_path("");
        let accounts = self.ag.accounts.clone();
        self.ex.loading = true;
        let (tx, wake) = (self.ex.tx.clone(), ctx.clone());
        thread::spawn(move || {
            let started = std::time::Instant::now();
            let share = ledger::share_dir(&data);
            let result = ledger::refresh(&data, &share, &accounts, &mut |_, _| {});
            let prices = ledger::prices(&data);
            let _ = tx.send(Job::History(result, prices, started.elapsed().as_secs_f64()));
            wake.request_repaint();
        });
    }

    pub(in crate::desktop) fn history_matrix(&self) -> ledger::Matrix {
        let days = PERIODS[self.ex.period.min(PERIODS.len() - 1)].0;
        let today = ledger::local_day(threads::now_ms() as i64, ledger::local_offset_secs());
        let key = (self.ex.period, self.ex.host.clone(), self.ex.data_gen, today.clone());
        if let Some((_, m)) = self.ex.matrices.borrow().iter().find(|(k, _)| *k == key) {
            return m.clone();
        }
        self.ex.matrix_runs.set(self.ex.matrix_runs.get() + 1);
        let m = ledger::matrix(&self.ex.rows, &ledger::day_minus(&today, days - 1), &self.ex.host, &self.ex.prices);
        let mut cache = self.ex.matrices.borrow_mut();
        if cache.len() >= 6 {
            cache.remove(0);
        }
        cache.push((key, m.clone()));
        m
    }

    /// O resumo curto no Uso do Início: custo, tokens, cache e a divisão headless × interativo dos últimos 7 dias.
    pub(in crate::desktop) fn history_compact(&mut self, ui: &mut Ui) {
        self.refresh_history(&ui.ctx().clone(), false);
        section_title(ui, "Histórico (7 dias, todas as contas)");
        if self.ex.rows.is_empty() {
            ui.horizontal(|ui| {
                if self.ex.loading {
                    ui.spinner();
                }
                ui.label(RichText::new(if self.ex.loading { "Lendo as transcrições…" } else { "Sem histórico lido ainda." }).size(13.0).color(c_muted()));
            });
            return;
        }
        let saved = self.ex.period;
        self.ex.period = 1;
        let m = self.history_matrix();
        self.ex.period = saved;
        let (cost, _) = ledger::matrix_cost(&m, &self.ex.prices);
        ui.label(RichText::new(format!("{} equivalentes de API · {} tokens · {:.0}% da entrada no cache", money(cost), fontes::human_tokens(m.total.total()), m.total.cache_hit() * 100.0)).size(13.5).color(c_ink()));
        for (surface, tokens) in &m.by_surface {
            let c = m.surface_cost.get(surface).copied().unwrap_or(0.0);
            ui.label(RichText::new(format!("{surface}: {} · {} pedidos", money(c), tokens.requests)).size(12.5).color(c_muted()));
        }
        if ui.add(egui::Label::new(RichText::new("Ver a matriz completa").size(13.0).color(TEAL).underline()).sense(Sense::click())).clicked() {
            self.page = Page::Apps;
            self.close_overlay(&ui.ctx().clone());
        }
    }

    /// A matriz completa na aba Uso.
    pub(in crate::desktop) fn history_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.refresh_history(&ctx, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(display("Histórico de uso", 25.0, c_ink()));
            for (i, (_, label)) in PERIODS.iter().enumerate() {
                if ui.selectable_label(self.ex.period == i, *label).clicked() {
                    self.ex.period = i;
                }
            }
            let host_label = if self.ex.host.is_empty() { "Todas as máquinas".to_owned() } else { self.ex.host.clone() };
            let pill = ui.button(host_label);
            let hosts: Vec<String> = {
                let mut h: Vec<String> = self.ex.rows.iter().map(|r| r.host.clone()).collect();
                h.sort();
                h.dedup();
                h
            };
            Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                if ui.selectable_label(self.ex.host.is_empty(), "Todas as máquinas").clicked() {
                    self.ex.host.clear();
                    ui.close();
                }
                for host in &hosts {
                    if ui.selectable_label(&self.ex.host == host, host).clicked() {
                        self.ex.host = host.clone();
                        ui.close();
                    }
                }
            });
            if self.ex.loading {
                ui.spinner();
            } else if secondary(ui, "Reler").on_hover_text("Lê o que cresceu nas transcrições desde a última vez.").clicked() {
                self.refresh_history(&ctx, true);
            }
        });
        let when = self.ex.loaded_at.map(|at| format!("lido há {}", ago(ctx.input(|i| i.time) - at))).unwrap_or_else(|| "lendo…".into());
        ui.label(RichText::new(format!(
            "Transcrições do Claude Code (todas as contas) e do Codex deste computador, mais títulos e commits gerados pelo Rizoma. Custo = equivalente de API pelos preços do LiteLLM, não a fatura da assinatura. {when} · {} MB novos em {:.1} s.",
            self.ex.read / 1_000_000, self.ex.scan_secs
        )).size(12.5).color(c_muted()));
        if !self.ex.note.is_empty() {
            ui.label(RichText::new(&self.ex.note).size(13.0).color(CORAL));
        }
        // Pasta compartilhada: junta várias máquinas.
        ui.horizontal_wrapped(|ui| {
            let current = self.local.as_ref().map(|l| ledger::share_dir(&l.data_path("")).display().to_string()).unwrap_or_default();
            match &mut self.ex.share_edit {
                Some(text) => {
                    ui.add(egui::TextEdit::singleline(text).margin(Margin::symmetric(10, 7)).desired_width(420.0).hint_text("ex.: G:\\Meu Drive\\Rizoma\\uso"));
                    let mut done = false;
                    if ui.button("Salvar").clicked() {
                        if let Some(local) = &self.local {
                            let _ = ledger::set_share_dir(&local.data_path(""), text);
                        }
                        done = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        done = true;
                    }
                    if done {
                        self.ex.share_edit = None;
                        self.refresh_history(&ctx, true);
                    }
                }
                None => {
                    ui.label(RichText::new(format!("Pasta dos resumos por máquina: {current}")).size(12.5).color(c_muted()));
                    if small_btn(ui, "Trocar").on_hover_text("Aponte várias máquinas para a mesma pasta sincronizada (ex.: Google Drive) para somar o uso de todas.").clicked() {
                        self.ex.share_edit = Some(current);
                    }
                }
            }
        });
        if self.ex.rows.is_empty() {
            return;
        }
        let m = self.history_matrix();
        let prices = &self.ex.prices;
        let (cost, unpriced) = ledger::matrix_cost(&m, prices);
        let saved: f64 = m.by_model.iter().filter_map(|(k, t)| prices.cache_savings(k, t)).sum();
        ui.add_space(4.0);
        // Cartões de largura fixa em linhas de N: o `horizontal_wrapped` não quebra contêineres, então a conta é feita aqui.
        let stats = [
            ("Custo equivalente", money(cost)),
            ("Tokens", fontes::human_tokens(m.total.total())),
            ("Pedidos", m.total.requests.to_string()),
            ("Entrada no cache", format!("{:.1}%", m.total.cache_hit() * 100.0)),
            ("Economia do cache", money(saved)),
        ];
        let gap = ui.spacing().item_spacing.x;
        let per_row = (((ui.available_width() + gap) / (STAT_CARD_WIDTH + 28.0 + gap)).floor() as usize).clamp(1, stats.len());
        for line in stats.chunks(per_row) {
            ui.horizontal(|ui| {
                for (label, value) in line {
                    fixed_card(ui, STAT_CARD_WIDTH + 28.0, |ui| {
                        ui.label(RichText::new(*label).size(12.0).color(c_muted()));
                        ui.label(bold(value.clone(), 18.0, c_ink()));
                    });
                }
            });
        }
        if !unpriced.is_empty() {
            ui.label(RichText::new(format!("Sem preço conhecido: {}", unpriced.join(", "))).size(12.0).color(c_muted()));
        }
        // A matriz: modelos × contas.
        ui.add_space(6.0);
        ui.label(bold("Modelo × conta", 15.0, c_ink()));
        egui::ScrollArea::horizontal().id_salt("uso-matriz").show(ui, |ui| {
            egui::Grid::new("uso-matriz-grade").striped(true).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                ui.label(RichText::new("Modelo").size(12.5).color(c_muted()));
                for account in &m.accounts {
                    ui.label(RichText::new(account).size(12.5).color(c_muted()));
                }
                ui.label(RichText::new("Total").size(12.5).color(c_muted()));
                ui.end_row();
                for model in &m.models {
                    let picked = self.ex.picked.as_deref() == Some(model.as_str());
                    if ui.selectable_label(picked, RichText::new(model).size(13.0)).on_hover_text("Ver tendência e quebra deste modelo").clicked() {
                        self.ex.picked = if picked { None } else { Some(model.clone()) };
                    }
                    for account in &m.accounts {
                        match m.cells.get(&(model.clone(), account.clone())) {
                            Some(t) => {
                                let c = prices.cost(model, t).map(money).unwrap_or_else(|| "sem preço".into());
                                ui.label(RichText::new(format!("{c}\n{} tok", fontes::human_tokens(t.total()))).size(12.5));
                            }
                            None => {
                                ui.label(RichText::new("—").color(c_muted()));
                            }
                        }
                    }
                    let t = &m.by_model[model];
                    ui.label(bold(prices.cost(model, t).map(money).unwrap_or_else(|| fontes::human_tokens(t.total())), 13.0, c_ink()));
                    ui.end_row();
                }
                ui.label(bold("Total", 13.0, c_ink()));
                for account in &m.accounts {
                    ui.label(bold(money(m.account_cost.get(account).copied().unwrap_or(0.0)), 13.0, c_ink()));
                }
                ui.label(bold(money(cost), 13.0, c_ink()));
                ui.end_row();
            });
        });
        // Por entrada: headless × interativo (futin/claude-agents-dashboard#143).
        ui.add_space(8.0);
        ui.label(bold("Por entrada", 15.0, c_ink()));
        ui.label(RichText::new("O mesmo modelo pode gastar mais da janela da assinatura pelo caminho headless (claude -p, o do Rizoma) do que pelo interativo. A janela não aparece nas transcrições; aqui ficam os tokens e o custo de cada caminho.").size(12.0).color(c_muted()));
        egui::Grid::new("uso-entradas").striped(true).spacing(vec2(18.0, 5.0)).show(ui, |ui| {
            for h in ["Entrada", "Custo", "Pedidos", "Tokens", "Cache"] {
                ui.label(RichText::new(h).size(12.5).color(c_muted()));
            }
            ui.end_row();
            for (surface, t) in &m.by_surface {
                ui.label(RichText::new(surface).size(13.0));
                ui.label(money(m.surface_cost.get(surface).copied().unwrap_or(0.0)));
                ui.label(t.requests.to_string());
                ui.label(fontes::human_tokens(t.total()));
                ui.label(format!("{:.1}%", t.cache_hit() * 100.0));
                ui.end_row();
            }
        });
        // Quebra por tipo de token e tendência diária (do modelo escolhido ou de tudo).
        ui.add_space(8.0);
        let (title, tokens, days) = match &self.ex.picked {
            Some(model) if m.by_model.contains_key(model) => (model.clone(), m.by_model[model].clone(), m.by_model_day.get(model).cloned().unwrap_or_default()),
            _ => ("Todos os modelos".to_owned(), m.total.clone(), m.by_day.clone()),
        };
        ui.label(bold(format!("Quebra · {title}"), 15.0, c_ink()));
        let model_for_price = self.ex.picked.clone();
        let rate = model_for_price.as_deref().and_then(|k| prices.rate(k));
        egui::Grid::new("uso-quebra").spacing(vec2(18.0, 4.0)).show(ui, |ui| {
            for (label, value, per) in [
                ("Entrada nova", tokens.uncached, rate.map(|r| r.input)),
                ("Cache lido", tokens.cache_read, rate.map(|r| r.cache_read)),
                ("Cache gravado", tokens.cache_write, rate.map(|r| r.cache_write)),
                ("Saída", tokens.output, rate.map(|r| r.output)),
                ("Raciocínio (dentro da saída)", tokens.reasoning, None),
            ] {
                ui.label(RichText::new(label).size(13.0));
                ui.label(fontes::human_tokens(value));
                ui.label(RichText::new(per.map(|p| format!("{} por milhão", money(p * 1e6))).unwrap_or_default()).size(12.0).color(c_muted()));
                ui.end_row();
            }
        });
        if let Some(model) = &model_for_price
            && let Some(c) = prices.cost(model, &tokens)
            && tokens.total() > 0
        {
            ui.label(RichText::new(format!("{} por milhão de tokens no total, {:.1}% de entrada no cache.", money(c / tokens.total() as f64 * 1e6), tokens.cache_hit() * 100.0)).size(12.5).color(c_muted()));
        }
        // Barras por dia.
        let values: Vec<(String, f64)> = days
            .iter()
            .map(|(day, t)| {
                let v = match &model_for_price {
                    Some(model) => prices.cost(model, t).unwrap_or(t.total() as f64 / 1e6),
                    None => m.day_cost.get(day).copied().unwrap_or(0.0),
                };
                (day.clone(), v)
            })
            .collect();
        if values.len() > 1 {
            let max = values.iter().map(|(_, v)| *v).fold(0.0, f64::max).max(1e-9);
            let width = ui.available_width().min(760.0);
            let (rect, _) = ui.allocate_exact_size(vec2(width, 90.0), Sense::hover());
            let bar = (width / values.len() as f32).min(26.0);
            for (i, (day, v)) in values.iter().enumerate() {
                let h = (*v / max) as f32 * (rect.height() - 16.0);
                let x = rect.left() + i as f32 * bar;
                let r = Rect::from_min_max(pos2(x + 2.0, rect.bottom() - 14.0 - h), pos2(x + bar - 2.0, rect.bottom() - 14.0));
                ui.painter().rect_filled(r, 3, TEAL.gamma_multiply(0.85));
                let hit = ui.interact(r.expand2(vec2(0.0, 20.0)), Id::new(("uso-dia", i)), Sense::hover());
                hit.on_hover_text(format!("{day}: {}", money(*v)));
            }
            ui.painter().text(rect.left_bottom(), Align2::LEFT_BOTTOM, values.first().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), c_muted());
            ui.painter().text(rect.right_bottom(), Align2::RIGHT_BOTTOM, values.last().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), c_muted());
        }
    }
}
