//! A aba Uso: assinaturas, uso por conta, bots e ferramentas instaladas.

use super::*;

impl Desktop {
    /// Plano e uso da conta ligada a um harness, só com dados lidos de fontes locais.
    pub(in crate::desktop) fn subscription_block(&mut self, ui: &mut Ui, fontes: &Fontes, label: &str, runtime: Option<&str>) {
        let mut shown = false;
        match runtime {
            Some("claude") => {
                if let Some(claude) = &fontes.subs.claude {
                    shown = true;
                    ui.label(RichText::new(format!("Plano {}", fontes::claude_plan(claude))).size(14.0).strong());
                    if !claude.account.is_empty() {
                        ui.label(RichText::new(format!("Conta {} · {}", claude.account, billing_name(&claude.billing))).size(13.0).color(c_muted()));
                    }
                    for (window, name) in [(&claude.five, "5 h"), (&claude.week, "semana")] {
                        if let Some(window) = window {
                            usage_bar(ui, window.pct, ui.available_width());
                            ui.label(RichText::new(format!("{:.0}% usado na janela de {name} · redefine em {}", window.pct, window.resets)).size(12.5).color(c_muted()));
                        }
                    }
                    ui.label(RichText::new(format!("Fonte: cache de uso do Claude Code (~/.claude.json), de {}.", claude.fetched_at)).size(12.0).color(c_muted()));
                    if let Some(desktop) = &fontes.subs.desktop {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Claude Desktop").size(14.0).strong());
                        ui.label(RichText::new("Aplicativo instalado neste computador. O arquivo de uso não traz o nome do plano nem o preço.").size(12.5).color(c_muted()));
                        for (window, name) in [(&desktop.five, "5 h"), (&desktop.week, "semana")] {
                            if let Some(window) = window {
                                usage_bar(ui, window.pct, ui.available_width());
                                ui.label(RichText::new(format!("{:.0}% usado na janela de {name}", window.pct)).size(12.5).color(c_muted()));
                            }
                        }
                        ui.label(RichText::new("Fonte: plan-usage-history.json do Claude Desktop. Sem token e sem preço.").size(12.0).color(c_muted()));
                    }
                    ui.label(
                        RichText::new("O Claude Code renova este número sozinho enquanto está em uso; não há comando que force sem abrir sessão. Para atualizar na hora, use /usage dentro do Claude Code.")
                            .size(12.0)
                            .color(c_muted()),
                    );
                }
            }
            Some("codex") => {
                if let Some(codex) = &fontes.subs.codex {
                    shown = true;
                    ui.label(RichText::new(format!("Plano ChatGPT {}", plan_name(&codex.plan))).size(14.0).strong());
                    for window in [&codex.primary, &codex.secondary].into_iter().flatten() {
                        usage_bar(ui, window.pct, ui.available_width());
                        ui.label(
                            RichText::new(format!("{:.0}% usado na janela de {} · redefine em {}", window.pct, fontes::window_name(window, "uso"), window.resets))
                                .size(12.5)
                                .color(c_muted()),
                        );
                    }
                    if !codex.credits.is_empty() {
                        ui.label(RichText::new(format!("Créditos: {}", codex.credits)).size(12.5).color(c_muted()));
                    }
                    let source = if codex.live {
                        format!("Fonte: a conta, pelo codex app-server (account/rateLimits/read), lida às {}. Não abre conversa nem gasta cota.", codex.at.rsplit(' ').next().unwrap_or(""))
                    } else {
                        format!("Fonte: último turno gravado do Codex (~/.codex/sessions), de {}. Clique em Atualizar agora para ler da conta.", codex.at)
                    };
                    ui.label(RichText::new(source).size(12.0).color(c_muted()));
                    if !self.codex_note.is_empty() {
                        ui.label(RichText::new(format!("Não li da conta agora: {}", self.codex_note)).size(12.0).color(CORAL));
                    }
                }
            }
            Some("opencode") => {
                if let Some(totals) = &fontes.subs.opencode {
                    shown = true;
                    totals_lines(ui, totals);
                    ui.label(RichText::new("Fonte: opencode.db, só leitura.").size(12.0).color(c_muted()));
                }
            }
            Some("grok") => {
                if let Some(grok) = &fontes.subs.grok {
                    shown = true;
                    let plan = if grok.plan.is_empty() { "não informado no cache".to_owned() } else { grok.plan.clone() };
                    ui.label(RichText::new(format!("Plano {plan}")).size(14.0).strong());
                    ui.label(
                        RichText::new(format!("{} sessões e {} mensagens nos últimos 30 dias", grok.sessions, grok.messages))
                            .size(13.0),
                    );
                    if !grok.models.is_empty() {
                        let names: Vec<String> = grok.models.iter().map(|m| crate::ecosystem::pretty(m)).collect();
                        ui.label(RichText::new(format!("Modelos: {}", names.join(", "))).size(12.5).color(c_muted()));
                    }
                    if let Some(uso) = &self.grok_uso.as_ref().filter(|u| u.sessoes > 0) {
                        ui.label(RichText::new(format!("{} de entrada · {} de saída · {} mensagens em {} sessões (30 dias, lido de ~/.grok)", human_tokens(uso.entrada), human_tokens(uso.saida), uso.mensagens, uso.sessoes)).size(13.0));
                    }
                    if !grok.last_at.is_empty() {
                        ui.label(RichText::new(format!("Último uso: {}", grok.last_at)).size(12.5).color(c_muted()));
                    }
                    ui.label(
                        RichText::new(format!("Fonte: cache da conta do Grok (~/.grok), atualizado em {}.", grok.fetched_at))
                            .size(12.0)
                            .color(c_muted()),
                    );
                }
            }
            Some("hermes") => {
                if let Some(totals) = &fontes.subs.hermes {
                    shown = true;
                    totals_lines(ui, totals);
                    ui.label(RichText::new("Fonte: state.db do Hermes, só leitura.").size(12.0).color(c_muted()));
                }
            }
            _ => {}
        }
        if label == "OpenBot" {
            shown = true;
            let by_runtime = fontes.usage_by_provider();
            let total = by_runtime.iter().fold(UsageSum::default(), |mut acc, (_, s)| {
                acc.turns += s.turns;
                acc.input += s.input;
                acc.cached += s.cached;
                acc.output += s.output;
                acc.cost += s.cost;
                acc
            });
            ui.label(RichText::new(format!("{} bots · uso dos últimos 30 dias", fontes.bots.len())).size(14.0).strong());
            ui.label(RichText::new(usage_line(&total)).size(13.0));
            for (runtime, sum) in by_runtime {
                ui.label(RichText::new(format!("{runtime}: {} turnos · {}", sum.turns, money(sum.cost))).size(12.5).color(c_muted()));
            }
            ui.label(RichText::new("Os bots usam as contas dos runtimes (Claude, Codex, Grok…). O custo é a estimativa do OpenBot a preço de tabela.").size(12.0).color(c_muted()));
        } else if let Some(runtime) = runtime
            && let Some((_, sum)) = fontes.usage_by_provider().into_iter().find(|(p, _)| p == runtime)
        {
            shown = true;
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Bots do OpenBot neste runtime, 30 dias: {}", usage_line(&sum))).size(12.5).color(c_muted()));
        }
        if !shown {
            ui.label(RichText::new("sem dado").strong());
            ui.label(RichText::new(no_data_hint(label)).size(12.5).color(c_muted()));
        }
    }

    pub(in crate::desktop) fn apps(&mut self, ui: &mut Ui) {
        let subtitle = format!(
            "Assinaturas e uso lidos ao vivo, sem credenciais · {} bots · {} ferramentas de texto instaladas",
            self.fontes.as_ref().map(|f| f.bots.len()).unwrap_or(0),
            self.harnesses.len()
        );
        masthead(ui, "Uso", "contas, bots e ferramentas", &subtitle, 2);
        content(ui, |ui| {
            if !self.atividade_pronta {
                self.atividade_cache = self
                    .local
                    .as_ref()
                    .map(|l| crate::atividades::texto(&l.data_path("atividades.jsonl")))
                    .unwrap_or_default();
                self.atividade_pronta = true;
            }
            if !self.atividade_cache.is_empty() {
                ui.label(display("O que o Rizoma fez", 25.0, c_ink()));
                ui.label(RichText::new(&self.atividade_cache).size(13.5).color(c_ink()));
                ui.add_space(14.0);
            }
            ui.horizontal_wrapped(|ui| live_badge(ui, self));
            let fontes = self.fontes.clone().unwrap_or_default();
            let cli = self.cli_models.clone();
            ui.add_space(6.0);
            // Conta do Claude, modelo da thread e limites ao vivo: o mesmo painel que abre dentro do Início.
            ui.label(display("Conta, modelo e limites ao vivo", 25.0, c_ink()));
            ui.label(RichText::new("A conta e o modelo valem para a thread aberta no Início (ou para a próxima thread nova). Os limites do Claude vêm do próprio CLI (/usage, sem gastar cota) e de cada turno.").size(13.0).color(c_muted()));
            ui.add_space(4.0);
            let width = ui.available_width().min(760.0);
            ui.allocate_ui(vec2(width, 0.0), |ui| card(ui, |ui| self.usage_body(ui, false)));
            ui.add_space(14.0);
            self.history_ui(ui);
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(display("Assinaturas e uso", 25.0, c_ink()));
                if secondary(ui, "Atualizar agora").on_hover_text("Relê agora as contas, os limites e o uso.").clicked() {
                    self.fontes_wanted = true;
                    self.fontes_last = -100.0;
                    self.usage_force = true;
                    let account = self.account_of("");
                    self.refresh_claude(ui.ctx(), &account);
                }
                if self.fontes_rx.is_some() || self.codex_rx.is_some() {
                    ui.spinner();
                }
            });
            ui.label(
                RichText::new(format!(
                    "Só as contas com dado real neste computador, lidas às {}. Cada cartão diz de onde veio e quando a fonte foi atualizada.",
                    fontes.read_at.rsplit(' ').next().unwrap_or("")
                ))
                .size(13.0)
                .color(c_muted()),
            );
            ui.add_space(4.0);
            let subs = real_accounts(&fontes);
            for (n, row) in subs.chunks(2).enumerate() {
                let group = format!("assinaturas-{n}");
                ui.columns(2, |cols| {
                    for (col, (title, runtime, logo)) in cols.iter_mut().zip(row) {
                        card_equal(col, &group, |ui| {
                            ui.horizontal(|ui| {
                                let (tile, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                                crate::ecosystem::draw_logo(ui.painter(), &self.logos, *logo, tile, 1.0);
                                ui.label(bold(*title, 17.0, c_ink()));
                            });
                            let label = if runtime.is_none() { "OpenBot" } else { title };
                            self.subscription_block(ui, &fontes, label, *runtime);
                        });
                    }
                });
                ui.add_space(6.0);
            }
            section_title(ui, "Seus bots", "Os bots do OpenBot, com modelo, esforço, runtime, rotinas e uso de 30 dias. Para configurar, abra em Automações.");
            let columns = if ui.available_width() > 1100.0 { 3 } else { 2 };
            let bots = fontes.bots.clone();
            for (n, row) in bots.chunks(columns).enumerate() {
                let group = format!("seus-bots-{n}");
                ui.columns(columns, |cols| {
                    for (col, bot) in cols.iter_mut().zip(row) {
                        self.bot_row(col, &fontes, bot, Some(&group));
                    }
                });
                ui.add_space(6.0);
            }
            if bots.is_empty() {
                ui.label(RichText::new("Não li os bots do OpenBot agora.").color(c_muted()));
            }
            let runtimes: Vec<_> = self.inventory.apps.iter().filter(|a| a.kind == "Runtime OpenBot").cloned().collect();
            if !runtimes.is_empty() {
                section_title(ui, "Runtimes do OpenBot", "Os motores que os bots usam. O OpenBot gerencia a versão de cada um.");
                ui.horizontal_wrapped(|ui| {
                    for runtime in &runtimes {
                        let bots = fontes.bots.iter().filter(|b| b.provider == runtime.name).count();
                        let version = runtime.detail.split(": ").nth(1).and_then(|v| v.split(". ").next()).unwrap_or("sem dado").trim_end_matches('.');
                        // Largura fixa: dentro de uma linha que quebra, o cartão ocuparia a linha toda.
                        fixed_card(ui, 196.0, |ui| {
                            ui.horizontal(|ui| {
                                let (tile, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                                crate::ecosystem::draw_logo(ui.painter(), &self.logos, crate::ecosystem::harness_logo(&runtime.name), tile, 1.0);
                                ui.label(bold(&runtime.name, 15.0, c_ink()));
                            });
                            ui.label(RichText::new(format!("versão {version}")).size(12.5).color(c_muted()));
                            ui.label(RichText::new(format!("{bots} bot(s)")).size(12.5).color(c_muted()));
                        });
                    }
                });
                if secondary(ui, "Abrir o OpenBot").clicked() {
                    self.open_harness(&ui.ctx().clone(), "OpenBot");
                }
            }
            section_title(ui, "Ferramentas instaladas", "Só IAs de texto: CLIs de agente e apps de conversa. Os bots ficam logo acima e em Automações.");
            let harnesses = self.harnesses.clone();
            let columns = if ui.available_width() > 1100.0 { 3 } else { 2 };
            for (n, row) in harnesses.chunks(columns).enumerate() {
                let group = format!("ferramentas-{n}");
                ui.columns(columns, |cols| {
                    for (col, harness) in cols.iter_mut().zip(row) {
                        card_equal(col, &group, |ui| {
                            ui.horizontal(|ui| {
                                let (tile, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                                crate::ecosystem::draw_logo(ui.painter(), &self.logos, crate::ecosystem::harness_logo(&harness.label), tile, 1.0);
                                ui.vertical(|ui| {
                                    ui.label(bold(&harness.label, 16.0, c_ink()));
                                    let kind = match &harness.delivery {
                                        harness::Delivery::OpenBot => "App · times de bots",
                                        harness::Delivery::Cli { .. } => "CLI de agente",
                                        harness::Delivery::App(_) => "App de desktop",
                                    };
                                    ui.label(RichText::new(kind).size(12.5).color(c_muted()));
                                });
                            });
                            let version = self
                                .inventory
                                .apps
                                .iter()
                                .find(|a| a.name == harness.label || a.name.starts_with(&harness.label))
                                .map(|a| a.detail.clone());
                            if let Some(version) = version {
                                ui.label(RichText::new(version).size(12.0).color(c_muted()));
                            }
                            let model = match (&harness.delivery, cli.get(&harness.label)) {
                                (harness::Delivery::Cli { .. }, Some(model)) => format!("Modelo fixado: {}", crate::ecosystem::pretty(model)),
                                (harness::Delivery::Cli { .. }, None) => "Modelo padrão da conta".into(),
                                (harness::Delivery::OpenBot, _) => format!("{} bots · cada um com o seu modelo", fontes.bots.len()),
                                (harness::Delivery::App(_), _) => "Modelo escolhido dentro do app".into(),
                            };
                            ui.label(RichText::new(model).size(13.0));
                            ui.horizontal_wrapped(|ui| {
                                if primary(ui, "Abrir").clicked() {
                                    self.open_harness(&ui.ctx().clone(), &harness.label);
                                }
                                if inicio::provider_of(&harness.label).is_some() && secondary(ui, "Conversar").clicked() {
                                    self.talk_to(Target::Cli { label: harness.label.clone() });
                                }
                                if secondary(ui, "Detalhes").clicked() {
                                    self.eco_pick = Some(Pick::Harness(harness.label.clone()));
                                    self.page = Page::Graph;
                                }
                            });
                        });
                    }
                });
                ui.add_space(6.0);
            }
            if !fontes.errors.is_empty() || !self.fontes_error.is_empty() {
                section_title(ui, "Fontes que não li agora", "");
                if !self.fontes_error.is_empty() {
                    ui.label(RichText::new(&self.fontes_error).size(12.5).color(CORAL));
                }
                for error in &fontes.errors {
                    ui.label(RichText::new(error).size(12.5).color(c_muted()));
                }
            }
        });
    }
}
