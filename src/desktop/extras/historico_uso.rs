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
                ui.label(RichText::new(if self.ex.loading { "Lendo as transcrições…" } else { "Sem histórico lido ainda." }).size(tipo::CONTROLE).color(c_muted()));
            });
            return;
        }
        let saved = self.ex.period;
        self.ex.period = 1;
        let m = self.history_matrix();
        self.ex.period = saved;
        let (cost, _) = ledger::matrix_cost(&m, &self.ex.prices);
        ui.label(RichText::new(format!("{} equivalentes de API · {} tokens · {:.0}% da entrada no cache", fontes::money(cost), fontes::human_tokens(m.total.total()), m.total.cache_hit() * 100.0)).size(tipo::CORPO).color(c_ink()));
        for (surface, tokens) in &m.by_surface {
            let c = m.surface_cost.get(surface).copied().unwrap_or(0.0);
            ui.label(RichText::new(format!("{surface}: {} · {} pedidos", fontes::money(c), int_br(tokens.requests))).size(tipo::SECUNDARIO).color(c_muted()));
        }
        if ui.add(egui::Label::new(RichText::new("Ver a matriz completa").size(tipo::CONTROLE).color(c_destaque_texto()).underline()).sense(Sense::click())).clicked() {
            self.page = Page::Apps;
            self.close_overlay(&ui.ctx().clone());
        }
    }

    /// A matriz completa na aba Uso.
    pub(in crate::desktop) fn history_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.refresh_history(&ctx, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(display("Histórico de uso", tipo::TITULO_SECAO, c_ink()));
            // Períodos no mesmo `chip` neutro das outras telas (antes `selectable_label` em menta, sem borda, e o
            // seletor de máquina num terceiro estilo).
            for (i, (_, label)) in PERIODS.iter().enumerate() {
                if chip(ui, label, self.ex.period == i).clicked() {
                    self.ex.period = i;
                }
            }
            let host_label = if self.ex.host.is_empty() { "Todas as máquinas".to_owned() } else { self.ex.host.clone() };
            let pill = secondary(ui, host_label);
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
        let period = PERIODS[self.ex.period.min(PERIODS.len() - 1)];
        let since = if period.0 == 1 { "Últimas 24 horas".to_owned() } else { format!("Últimos {}", period.1) };
        ui.label(RichText::new(format!("{since} · custo equivalente de API · {when}")).size(tipo::SECUNDARIO).color(c_muted())).on_hover_text(format!(
            "Lido das transcrições do Claude Code (todas as contas), do Codex e do Grok deste computador.\nCusto equivalente = preço de tabela da API (LiteLLM), não a fatura da assinatura.\n{} MB novos em {:.1} s.",
            self.ex.read / 1_000_000, self.ex.scan_secs
        ));
        if !self.ex.note.is_empty() {
            ui.label(RichText::new(&self.ex.note).size(tipo::CONTROLE).color(c_perigo()));
        }
        // Pasta compartilhada: junta várias máquinas. Fica num controle pequeno; a explicação vai no hover.
        ui.horizontal_wrapped(|ui| {
            let current = self.local.as_ref().map(|l| ledger::share_dir(&l.data_path("")).display().to_string()).unwrap_or_default();
            if self.ex.share_edit.is_none() {
                if small_btn(ui, "Pasta compartilhada…").on_hover_text(format!("Agora: {current}\nAponte várias máquinas para a mesma pasta sincronizada (ex.: Google Drive) para somar o uso de todas.")).clicked() {
                    self.ex.share_edit = Some(current);
                }
                return;
            }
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
                None => {}
            }
        });
        if self.ex.rows.is_empty() {
            return;
        }
        let m = self.history_matrix();
        let prices = &self.ex.prices;
        let (cost, unpriced) = ledger::matrix_cost(&m, prices);
        ui.add_space(8.0);
        // Três blocos equivalentes, um por provedor, com o mesmo conjunto de números.
        let sums = provider_sums(&m, prices);
        let gap = 10.0;
        let col = ((ui.available_width().min(960.0) - 2.0 * gap) / 3.0).max(140.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for sum in &sums {
                // Cada bloco num `vertical`: o `Frame` herda o layout do pai, e na horizontal as linhas iam para o lado.
                ui.vertical(|ui| provider_block(ui, col, sum));
            }
        });
        if !unpriced.is_empty() {
            ui.label(RichText::new(format!("Sem preço conhecido: {}", unpriced.iter().map(|m| model_name(m)).collect::<Vec<_>>().join(", "))).size(tipo::SECUNDARIO).color(c_muted()));
        }
        // A tabela modelo × conta: uma linha por modelo, números à direita, custo na célula e tokens no hover.
        ui.add_space(12.0);
        ui.label(bold("Por modelo", tipo::CORPO, c_ink())).on_hover_text("Clique num modelo para ver a quebra por tipo de token e a tendência diária.");
        ui.add_space(4.0);
        let columns: Vec<String> = m.accounts.iter().map(|a| account_short(a)).collect();
        let name_w = 190.0;
        let num_w = 120.0;
        let width = name_w + num_w * (columns.len() + 1) as f32;
        egui::ScrollArea::horizontal().id_salt("uso-matriz").show(ui, |ui| {
            let header = |ui: &mut Ui, cells: Vec<(String, bool)>, strong: bool, fill: bool| -> egui::Response {
                let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
                // Rótulo de acessibilidade: a linha de um modelo é achada (e clicada) pelo nome; o cabeçalho e o total, pelas colunas.
                let label = if !strong && cells.iter().skip(1).all(|(_, muted)| *muted) || strong {
                    cells.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" | ")
                } else {
                    cells.first().map(|(t, _)| t.clone()).unwrap_or_default()
                };
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.clone()));
                if fill {
                    ui.painter().rect_filled(rect, 4, c_card());
                }
                let mut x = rect.left() + 8.0;
                for (i, (text, muted)) in cells.into_iter().enumerate() {
                    let font_id = if strong { font(13.0, "dm-bold") } else { FontId::proportional(13.0) };
                    let color = if muted { c_muted() } else { c_ink() };
                    if i == 0 {
                        let galley = one_line(ui.painter(), &text, font_id, color, name_w - 16.0);
                        ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
                        x = rect.left() + name_w;
                    } else {
                        x += num_w;
                        ui.painter().text(pos2(x - 8.0, rect.center().y), Align2::RIGHT_CENTER, text, font_id, color);
                    }
                }
                response
            };
            let mut head = vec![("Modelo".to_owned(), true)];
            head.extend(columns.iter().map(|c| (c.clone(), true)));
            head.push(("Total".to_owned(), true));
            header(ui, head, false, false);
            ui.painter().hline(ui.min_rect().left()..=ui.min_rect().left() + width, ui.cursor().top() - 2.0, Stroke::new(1.0_f32, c_line()));
            for model in &m.models {
                let picked = self.ex.picked.as_deref() == Some(model.as_str());
                let mut cells = vec![(model_name(model), false)];
                let mut tips = vec![model.clone()];
                for account in &m.accounts {
                    match m.cells.get(&(model.clone(), account.clone())) {
                        Some(t) => {
                            cells.push((prices.cost(model, t).map(fontes::money).unwrap_or_else(|| "sem preço".into()), false));
                            tips.push(format!("{}: {} tokens · {} pedidos", account_short(account), fontes::human_tokens(t.total()), int_br(t.requests)));
                        }
                        None => cells.push(("—".into(), true)),
                    }
                }
                let t = &m.by_model[model];
                cells.push((prices.cost(model, t).map(fontes::money).unwrap_or_else(|| "sem preço".into()), false));
                let row = header(ui, cells, false, picked);
                let hovered = row.hovered();
                if row.on_hover_text(tips.join("\n")).clicked() {
                    self.ex.picked = if picked { None } else { Some(model.clone()) };
                }
                if hovered && !picked {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
            ui.painter().hline(ui.min_rect().left()..=ui.min_rect().left() + width, ui.cursor().top() - 2.0, Stroke::new(1.0_f32, c_line()));
            let mut total = vec![("Total".to_owned(), false)];
            total.extend(m.accounts.iter().map(|a| (fontes::money(m.account_cost.get(a).copied().unwrap_or(0.0)), false)));
            total.push((fontes::money(cost), false));
            header(ui, total, true, false);
        });
        // Por entrada: headless × interativo (futin/claude-agents-dashboard#143).
        ui.add_space(12.0);
        ui.label(bold("Por entrada", tipo::CORPO, c_ink())).on_hover_text("O mesmo modelo pode gastar mais da janela da assinatura pelo caminho headless (claude -p, o do Rizoma) do que pelo interativo. A janela não aparece nas transcrições; aqui ficam os tokens e o custo de cada caminho.");
        egui::Grid::new("uso-entradas").striped(true).spacing(vec2(24.0, 5.0)).show(ui, |ui| {
            for h in ["Entrada", "Custo", "Pedidos", "Tokens", "Cache"] {
                ui.label(RichText::new(h).size(tipo::SECUNDARIO).color(c_muted()));
            }
            ui.end_row();
            for (surface, t) in &m.by_surface {
                ui.label(RichText::new(surface).size(tipo::CONTROLE));
                ui.label(fontes::money(m.surface_cost.get(surface).copied().unwrap_or(0.0)));
                ui.label(int_br(t.requests));
                ui.label(fontes::human_tokens(t.total()));
                ui.label(pct_br(t.cache_hit()));
                ui.end_row();
            }
        });
        // Quebra por tipo de token e tendência diária (do modelo escolhido ou de tudo).
        ui.add_space(8.0);
        let (title, tokens, days) = match &self.ex.picked {
            Some(model) if m.by_model.contains_key(model) => (model.clone(), m.by_model[model].clone(), m.by_model_day.get(model).cloned().unwrap_or_default()),
            _ => ("Todos os modelos".to_owned(), m.total.clone(), m.by_day.clone()),
        };
        ui.label(bold(format!("Quebra · {}", model_name(&title)), tipo::CORPO, c_ink()));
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
                ui.label(RichText::new(label).size(tipo::CONTROLE));
                ui.label(fontes::human_tokens(value));
                ui.label(RichText::new(per.map(|p| format!("{} por milhão", fontes::money(p * 1e6))).unwrap_or_default()).size(tipo::SECUNDARIO).color(c_muted()));
                ui.end_row();
            }
        });
        if let Some(model) = &model_for_price
            && let Some(c) = prices.cost(model, &tokens)
            && tokens.total() > 0
        {
            ui.label(RichText::new(format!("{} por milhão de tokens no total, {:.1}% de entrada no cache.", fontes::money(c / tokens.total() as f64 * 1e6), tokens.cache_hit() * 100.0)).size(tipo::SECUNDARIO).color(c_muted()));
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
                ui.painter().rect_filled(r, 3, c_destaque_texto().gamma_multiply(0.85));
                let hit = ui.interact(r.expand2(vec2(0.0, 20.0)), Id::new(("uso-dia", i)), Sense::hover());
                hit.on_hover_text(format!("{day}: {}", fontes::money(*v)));
            }
            ui.painter().text(rect.left_bottom(), Align2::LEFT_BOTTOM, values.first().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), c_muted());
            ui.painter().text(rect.right_bottom(), Align2::RIGHT_BOTTOM, values.last().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), c_muted());
        }
    }
}

/// Os três provedores que o histórico compara lado a lado, sempre nesta ordem.
pub(in crate::desktop) const PROVIDERS: [&str; 3] = ["Claude", "Codex", "Grok"];

/// Soma de um provedor no período: o mesmo conjunto de números para os três.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::desktop) struct ProviderSum {
    pub name: &'static str,
    pub cost: f64,
    pub tokens: u64,
    pub requests: u64,
    /// Fração da entrada lida do cache (0 a 1).
    pub cache: f64,
    pub has_data: bool,
}

/// Provedor de uma coluna `provedor · conta` da matriz.
pub(in crate::desktop) fn provider_of(column: &str) -> &'static str {
    let head = column.split(" · ").next().unwrap_or(column).to_lowercase();
    if head.contains("grok") || head.contains("xai") {
        "Grok"
    } else if head.contains("codex") || head.contains("openai") || head.contains("chatgpt") {
        "Codex"
    } else {
        "Claude"
    }
}

/// Junta a matriz em Claude, Codex e Grok. Provedor sem linha nenhuma volta com `has_data = false`.
pub(in crate::desktop) fn provider_sums(m: &ledger::Matrix, prices: &ledger::Prices) -> [ProviderSum; 3] {
    let mut out = PROVIDERS.map(|name| ProviderSum { name, ..Default::default() });
    let mut tokens: [ledger::Tokens; 3] = Default::default();
    for ((model, column), t) in &m.cells {
        let i = PROVIDERS.iter().position(|p| *p == provider_of(column)).unwrap_or(0);
        out[i].cost += prices.cost(model, t).unwrap_or(0.0);
        out[i].has_data = true;
        tokens[i].add(t);
    }
    for (sum, t) in out.iter_mut().zip(tokens.iter()) {
        sum.tokens = t.total();
        sum.requests = t.requests;
        sum.cache = t.cache_hit();
    }
    out
}

/// Nome curto da coluna: `Claude · Padrão` vira `Claude`, `Codex · Codex` vira `Codex`; contas nomeadas ficam.
pub(in crate::desktop) fn account_short(column: &str) -> String {
    match column.split_once(" · ") {
        Some((provider, account)) if account.eq_ignore_ascii_case(provider) || account == "Padrão" || account.is_empty() || account.eq_ignore_ascii_case("padrao") => provider.to_owned(),
        Some((provider, account)) => format!("{provider} {account}"),
        None => column.to_owned(),
    }
}

/// Nome amigável do modelo: `claude-opus-5-5` vira `Opus 5.5`, `gpt-6.2-astra` vira `GPT-6.2 Astra`.
pub(in crate::desktop) fn model_name(id: &str) -> String {
    if id.contains("claude") {
        crate::t3::models::versioned_label(id, "")
    } else {
        crate::ecosystem::pretty(id)
    }
}

/// Inteiro com separador de milhar do pt-BR: `24507` vira `24.507`.
pub(in crate::desktop) fn int_br(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Fração como porcentagem do pt-BR: `0.978` vira `97,8%`.
pub(in crate::desktop) fn pct_br(fraction: f64) -> String {
    format!("{:.1}%", fraction * 100.0).replace('.', ",")
}

/// Um bloco de provedor: nome em cima e as quatro medidas em linhas alinhadas, ou "Sem dados" honesto.
fn provider_block(ui: &mut Ui, width: f32, sum: &ProviderSum) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(width - 28.0);
        ui.label(bold(sum.name, tipo::CORPO, c_ink()));
        ui.add_space(4.0);
        let rows: [(&str, String, &str); 4] = if sum.has_data {
            [
                ("Custo equivalente", fontes::money(sum.cost), "Quanto custaria pela API, a preço de tabela. Não é a fatura da assinatura."),
                ("Tokens", fontes::human_tokens(sum.tokens), "Entrada, cache e saída somados."),
                ("Pedidos", int_br(sum.requests), "Chamadas ao modelo registradas nas transcrições."),
                ("Cache", pct_br(sum.cache), "Parte da entrada que veio do cache (mais barata)."),
            ]
        } else {
            [("Custo equivalente", "—".into(), ""), ("Tokens", "—".into(), ""), ("Pedidos", "—".into(), ""), ("Cache", "—".into(), "")]
        };
        for (label, value, tip) in rows {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{} · {label}: {value}", sum.name)));
            ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(13.0), c_muted());
            ui.painter().text(rect.right_center(), Align2::RIGHT_CENTER, value, font(13.5, "dm-bold"), if sum.has_data { c_ink() } else { c_muted() });
            if !tip.is_empty() {
                response.on_hover_text(tip);
            }
        }
        if !sum.has_data {
            ui.label(RichText::new("Sem dados neste período.").size(tipo::SECUNDARIO).color(c_muted()));
        }
    });
}

#[cfg(test)]
mod testes_historico {
    use super::*;

    fn tokens(n: u64, requests: u64) -> ledger::Tokens {
        ledger::Tokens { uncached: n, requests, ..Default::default() }
    }

    // Bug original: o histórico misturava tudo e repetia "Codex · Codex" e "Claude · Padrão" nas colunas.
    #[test]
    fn colunas_sem_nome_redundante() {
        assert_eq!(account_short("Codex · Codex"), "Codex");
        assert_eq!(account_short("Claude · Padrão"), "Claude");
        assert_eq!(account_short("Claude · Trabalho"), "Claude Trabalho");
    }

    // Bug original: pedidos e porcentagens saíam sem formatação pt-BR ("24507", "97.8%").
    #[test]
    fn numeros_em_pt_br() {
        assert_eq!(int_br(24_507), "24.507");
        assert_eq!(int_br(7), "7");
        assert_eq!(int_br(1_234_567), "1.234.567");
        assert_eq!(pct_br(0.978), "97,8%");
        assert_eq!(fontes::money(2597.0), "US$ 2.597,00");
    }

    // Bug original: não havia blocos equivalentes por provedor; o Grok sem dado nem aparecia.
    #[test]
    fn tres_blocos_equivalentes_com_grok_sem_dados() {
        let mut m = ledger::Matrix::default();
        m.cells.insert(("claude-opus-5-5".into(), "Claude · Padrão".into()), tokens(1000, 3));
        m.cells.insert(("gpt-6.2-sol".into(), "Codex · Codex".into()), tokens(500, 2));
        let sums = provider_sums(&m, &ledger::Prices::default());
        assert_eq!(sums.iter().map(|s| s.name).collect::<Vec<_>>(), PROVIDERS);
        assert!(sums[0].has_data && sums[1].has_data && !sums[2].has_data);
        assert_eq!((sums[0].tokens, sums[0].requests), (1000, 3));
        assert_eq!((sums[1].tokens, sums[1].requests), (500, 2));
        assert_eq!(sums[2].tokens, 0);
    }

    #[test]
    fn modelos_com_nome_amigavel() {
        assert_eq!(model_name("claude-opus-5-5"), "Opus 5.5");
        assert!(model_name("gpt-6.2-astra").starts_with("GPT-6.2"));
    }

    // Bug original (image-7): Claude Desktop com "Semana 0% usado" e a barra preenchida. A animação da barra era
    // chaveada só por `seven_day`, igual à do Claude no cartão vizinho, e as duas brigavam pelo mesmo valor.
    #[test]
    fn barra_de_limite_nao_herda_o_valor_do_cartao_vizinho() {
        let claude = Window { id: "seven_day".into(), label: "Semana".into(), used: 39.0, resets_at: None, minutes: Some(10_080) };
        let desktop = Window { used: 0.0, ..claude.clone() };
        assert_ne!(super::super::limit_anim_salt(&claude), super::super::limit_anim_salt(&desktop));
        assert_eq!(super::super::bar_shown(0.13, 0), 0.0);
        assert_eq!(super::super::bar_shown(0.39, 39), 0.39);
    }
}