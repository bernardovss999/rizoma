//! Automações (bots, rotinas e esteiras), IAs locais (ferramentas de texto, assinaturas e uso) e o painel
//! de detalhes do grafo de ferramentas. Tudo vem de [`Fontes`], lido ao vivo e só para leitura.

use super::inicio::plan_name;
use super::*;
use crate::fontes::{BotInfo, Totals, UsageSum, describe_schedule, human_tokens, money, status_ok, status_pt};

fn stat(ui: &mut Ui, value: &str, label: &str, note: &str) {
    card_equal(ui, "stat", |ui| {
        ui.label(display(value, 30.0, c_ink()));
        ui.label(bold(label, 14.0, c_ink()));
        if !note.is_empty() {
            ui.label(RichText::new(note).size(12.0).color(c_muted()));
        }
    });
}

pub(super) fn section_title(ui: &mut Ui, title: &str, note: &str) {
    ui.add_space(14.0);
    ui.label(display(title, 25.0, c_ink()));
    if !note.is_empty() {
        ui.label(RichText::new(note).size(13.0).color(c_muted()));
    }
    ui.add_space(4.0);
}

fn status_tag(ui: &mut Ui, status: &str) {
    let (fill, text) = match status_ok(status) {
        Some(true) => (MINT.gamma_multiply(0.55), DEEP),
        Some(false) => (CORAL.gamma_multiply(0.28), DEEP),
        None if status.is_empty() => (c_line().gamma_multiply(0.6), c_muted()),
        None => (AMBER.gamma_multiply(0.3), DEEP),
    };
    tag(ui, status_pt(status), fill, text);
}

fn usage_line(sum: &UsageSum) -> String {
    format!(
        "{} turnos · {} de entrada · {} em cache · {} de saída · {} estimados",
        sum.turns,
        human_tokens(sum.input),
        human_tokens(sum.cached),
        human_tokens(sum.output),
        money(sum.cost)
    )
}

fn totals_lines(ui: &mut Ui, totals: &Totals) {
    ui.label(RichText::new(format!("{} sessões nos últimos 30 dias", totals.sessions)).size(13.5));
    ui.label(
        RichText::new(format!(
            "{} de entrada · {} de saída · custo registrado {}",
            human_tokens(totals.input),
            human_tokens(totals.output),
            money(totals.cost)
        ))
        .size(13.0)
        .color(c_muted()),
    );
    if !totals.models.is_empty() {
        let names: Vec<String> = totals.models.iter().map(|m| crate::ecosystem::pretty(m)).collect();
        ui.label(RichText::new(format!("Modelos: {}", names.join(", "))).size(12.5).color(c_muted()));
    }
    if !totals.providers.is_empty() {
        ui.label(RichText::new(format!("Cobrança por: {}", totals.providers.join(", "))).size(12.5).color(c_muted()));
    }
    if !totals.last_at.is_empty() {
        ui.label(RichText::new(format!("Último uso: {}", totals.last_at)).size(12.5).color(c_muted()));
    }
}

fn billing_name(billing: &str) -> String {
    match billing {
        "google_play_subscription" => "assinatura pelo Google Play".into(),
        "apple_subscription" | "app_store_subscription" => "assinatura pela App Store".into(),
        "stripe_subscription" => "assinatura no site (cartão)".into(),
        "" => "sem dado".into(),
        other => other.replace('_', " "),
    }
}

impl Desktop {
    fn open_harness(&mut self, ctx: &egui::Context, label: &str) {
        let Some(harness) = self.harnesses.iter().find(|h| h.label == label).cloned() else {
            return;
        };
        let local = self.local.clone();
        let label = label.to_owned();
        // A pasta do cofre fica no Drive: abrir o processo nela é feito fora da thread da janela.
        self.background(ctx, move || {
            let result = match &harness.delivery {
                harness::Delivery::OpenBot => local.as_ref().ok_or_else(|| "Rizoma indisponível.".into()).and_then(Local::open_openbot),
                harness::Delivery::Cli { exe, .. } => {
                    let dir = local.as_ref().map(|l| l.vault().to_path_buf()).unwrap_or_default();
                    harness::open_cli(exe, &dir)
                }
                harness::Delivery::App(open) => harness::launch_app(open),
            };
            result.map_err(|e| e.to_string())
        }, move |d, result| match result {
            Ok(()) => d.notice(format!("{label} abrindo."), false),
            Err(error) => d.notice(error, true),
        });
    }

    /// Leva o harness para o compositor do Início.
    fn talk_to(&mut self, target: Target) {
        self.target = Some(target);
        self.current = None;
        self.page = Page::Home;
    }

    /// `group`: os cartões de uma mesma linha acompanham o mais alto (ver `card_equal`); `None` deixa cada um com o seu tamanho.
    fn bot_row(&mut self, ui: &mut Ui, fontes: &Fontes, bot: &BotInfo, group: Option<&str>) {
        card_with(ui, group, |ui| {
            ui.horizontal(|ui| {
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                let logo = crate::ecosystem::vendor(&bot.model).1;
                crate::ecosystem::draw_logo(ui.painter(), &self.logos, logo, tile, 1.0);
                ui.vertical(|ui| {
                    ui.label(bold(&bot.name, 15.0, c_ink()));
                    let mut line = vec![crate::ecosystem::pretty(&bot.model)];
                    if !bot.effort.is_empty() {
                        line.push(format!("esforço {}", bot.effort));
                    }
                    if !bot.provider.is_empty() {
                        line.push(format!("runtime {}", bot.provider));
                    }
                    ui.label(RichText::new(line.join(" · ")).size(12.5).color(c_muted()));
                });
            });
            if !bot.title.is_empty() {
                ui.label(RichText::new(&bot.title).size(12.5).color(c_muted()));
            }
            let routines = fontes.routines_of(&bot.id);
            if !routines.is_empty() {
                let active = routines.iter().filter(|r| r.active).count();
                ui.label(RichText::new(format!("{} rotinas, {active} ativas", routines.len())).size(12.5).strong());
                for routine in routines.iter().take(5) {
                    ui.label(
                        RichText::new(format!(
                            "{} · {}{}",
                            routine.name,
                            describe_schedule(&routine.schedule),
                            if routine.active { "" } else { " · pausada" }
                        ))
                        .size(12.0)
                        .color(c_muted()),
                    );
                }
            }
            if let Some((_, sum)) = fontes.usage_by_bot().into_iter().find(|(id, _)| *id == bot.id) {
                ui.label(RichText::new(format!("30 dias: {}", usage_line(&sum))).size(12.0).color(c_muted()));
            }
            if small_btn(ui, "Conversar no Início").clicked() {
                self.talk_to(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
            }
        });
    }

    /// O painel ao lado do grafo de ferramentas: conta, uso, modelos e bots.
    pub(super) fn pick_panel(&mut self, ui: &mut Ui, eco: &Ecosystem) {
        let Some(pick) = self.eco_pick.clone() else {
            return;
        };
        let fontes = self.fontes.clone().unwrap_or_default();
        let mut close = false;
        Frame::new()
            .fill(c_card())
            .stroke(Stroke::new(1.0_f32, TEAL.gamma_multiply(0.7)))
            .corner_radius(CONTROL_RADIUS)
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                egui::ScrollArea::vertical().id_salt("pick-panel").max_height(760.0).show(ui, |ui| match &pick {
                    Pick::Harness(label) => {
                        let node = eco.harnesses.iter().find(|h| &h.label == label).cloned();
                        ui.horizontal(|ui| {
                            let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            crate::ecosystem::draw_logo(ui.painter(), &self.logos, crate::ecosystem::harness_logo(label), tile, 1.0);
                            ui.vertical(|ui| {
                                ui.label(display(label, 24.0, c_ink()));
                                if let Some(node) = &node {
                                    ui.label(RichText::new(&node.note).size(13.0).color(c_muted()));
                                }
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            if label == "OpenBot" {
                                if primary(ui, "Conversar com um bot").clicked() {
                                    if let Some(bot) = fontes.bots.iter().find(|b| b.name == "Sett").or(fontes.bots.first()) {
                                        self.talk_to(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
                                    }
                                }
                            } else if inicio::provider_of(label).is_some() && primary(ui, "Conversar no Início").clicked() {
                                self.talk_to(Target::Cli { label: label.clone() });
                            }
                            if secondary(ui, "Abrir").clicked() {
                                self.open_harness(&ui.ctx().clone(), label);
                            }
                            if secondary(ui, "Fechar").clicked() {
                                close = true;
                            }
                        });
                        ui.separator();
                        let runtime = harness::runtime_of(label);
                        ui.label(bold("Conta e assinatura", 16.0, c_ink()));
                        self.subscription_block(ui, &fontes, label, runtime);
                        ui.separator();
                        ui.label(bold("Modelos", 16.0, c_ink()));
                        let links: Vec<_> = eco.edges.iter().filter(|e| eco.harnesses.get(e.harness).is_some_and(|h| &h.label == label)).collect();
                        if links.is_empty() {
                            ui.label(RichText::new("Sem modelo fixado: usa o padrão da conta ou escolhe dentro do app.").size(13.0).color(c_muted()));
                        }
                        for edge in links {
                            let model = &eco.models[edge.model];
                            ui.label(RichText::new(format!("{} · {} ({})", model.name, model.vendor, edge.label)).size(13.5));
                        }
                        ui.separator();
                        let bots: Vec<BotInfo> = if label == "OpenBot" {
                            fontes.bots.clone()
                        } else {
                            fontes.bots.iter().filter(|b| Some(b.provider.as_str()) == runtime).cloned().collect()
                        };
                        let title = if label == "OpenBot" {
                            format!("Bots criados · {}", bots.len())
                        } else {
                            format!("Bots do OpenBot neste runtime · {}", bots.len())
                        };
                        ui.label(bold(title, 16.0, c_ink()));
                        if bots.is_empty() {
                            ui.label(RichText::new("Nenhum bot do OpenBot roda neste runtime.").size(13.0).color(c_muted()));
                        }
                        for bot in &bots {
                            self.bot_row(ui, &fontes, bot, None);
                            ui.add_space(4.0);
                        }
                    }
                    Pick::Model(id) => {
                        let model = eco.models.iter().find(|m| &m.id == id).cloned();
                        let Some(model) = model else {
                            ui.label("Modelo fora do grafo atual.");
                            return;
                        };
                        ui.horizontal(|ui| {
                            let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            crate::ecosystem::draw_logo(ui.painter(), &self.logos, model.logo, tile, 1.0);
                            ui.vertical(|ui| {
                                ui.label(display(&model.name, 24.0, c_ink()));
                                ui.label(RichText::new(format!("{} · {}", model.vendor, model.id)).size(13.0).color(c_muted()));
                            });
                        });
                        if secondary(ui, "Fechar").clicked() {
                            close = true;
                        }
                        ui.separator();
                        ui.label(bold("Quem usa", 16.0, c_ink()));
                        for edge in eco.edges.iter().filter(|e| e.model == eco.models.iter().position(|m| m.id == model.id).unwrap_or(usize::MAX)) {
                            ui.label(RichText::new(format!("{} ({})", eco.harnesses[edge.harness].label, edge.label)).size(13.5));
                        }
                        ui.separator();
                        match fontes.usage_by_model().into_iter().find(|(m, _)| *m == model.id) {
                            Some((_, sum)) => {
                                ui.label(bold("Uso pelos bots · 30 dias", 16.0, c_ink()));
                                ui.label(RichText::new(usage_line(&sum)).size(13.0));
                                ui.label(RichText::new("Estimativa do OpenBot a preço de tabela. Com assinatura, não é o valor cobrado.").size(12.0).color(c_muted()));
                            }
                            None => {
                                ui.label(RichText::new("Nenhum uso deste modelo pelos bots nos últimos 30 dias.").size(13.0).color(c_muted()));
                            }
                        }
                        ui.separator();
                        let bots: Vec<BotInfo> = fontes.bots.iter().filter(|b| b.model == model.id).cloned().collect();
                        ui.label(bold(format!("Bots com este modelo · {}", bots.len()), 16.0, c_ink()));
                        for bot in &bots {
                            self.bot_row(ui, &fontes, bot, None);
                            ui.add_space(4.0);
                        }
                    }
                });
            });
        if close {
            self.eco_pick = None;
        }
    }

    /// Plano e uso da conta ligada a um harness, só com dados lidos de fontes locais.
    fn subscription_block(&mut self, ui: &mut Ui, fontes: &Fontes, label: &str, runtime: Option<&str>) {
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

    pub(super) fn apps(&mut self, ui: &mut Ui) {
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

    /// As duas seções da aba "Bots e automações": o que era "Automações" e o que era "Modelos".
    pub(super) fn bots_sections(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if chip(ui, "Rotinas e esteiras", self.page == Page::Auto).clicked() {
                self.page = Page::Auto;
            }
            if chip(ui, "Modelos e ferramentas", self.page == Page::Graph).clicked() {
                self.page = Page::Graph;
            }
        });
        ui.add_space(6.0);
    }

    pub(super) fn automations(&mut self, ui: &mut Ui) {
        masthead(ui, "Bots e", "automações", "Rotinas, execuções e entregas entre os bots da Sett, lidas ao vivo do OpenBot.", 3);
        content(ui, |ui| {
            self.bots_sections(ui);
            ui.horizontal_wrapped(|ui| {
                live_badge(ui, self);
                if secondary(ui, "Abrir o OpenBot").clicked() {
                    self.open_harness(&ui.ctx().clone(), "OpenBot");
                }
            });
            card(ui, |ui| {
                ui.label(bold("Criar aqui", 16.0, c_ink()));
                ui.label(
                    RichText::new("Aqui a gente cria agentes do Rizoma, rotinas e esteiras. Os bots do OpenBot continuam lá e são operados daqui: modelo, esforço, chat novo, rotina e ligação. Nada é copiado para fora do OpenBot.")
                        .size(13.0)
                        .color(c_muted()),
                );
                if !self.t3.agent_draft && ui.button("Novo agente do Rizoma").clicked() {
                    self.t3.agent_draft = true;
                    if self.t3.agent_cli.is_empty() {
                        self.t3.agent_cli = "Claude Code".into();
                    }
                }
                if self.t3.agent_draft {
                    self.agent_card(ui);
                }
            });
            self.changes_panel(ui);
            let Some(fontes) = self.fontes.clone() else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Lendo o OpenBot…");
                });
                return;
            };
            let active = fontes.routines.iter().filter(|r| r.active).count();
            let ok7: u32 = fontes.routines.iter().map(|r| r.ok7).sum();
            let bad7: u32 = fontes.routines.iter().map(|r| r.failed7).sum();
            let mut next: Vec<_> = fontes.routines.iter().filter(|r| r.active && !r.next_run.is_empty()).collect();
            next.sort_by_key(|r| fontes::stamp_key(&r.next_run));
            let messages: u32 = fontes.chains.iter().map(|c| c.count).sum();
            ui.add_space(6.0);
            ui.columns(5, |cols| {
                stat(&mut cols[0], &fontes.bots.len().to_string(), "bots", "no OpenBot");
                stat(&mut cols[1], &format!("{active}/{}", fontes.routines.len()), "rotinas ativas", "as outras estão pausadas");
                stat(&mut cols[2], &format!("{ok7} · {bad7}"), "execuções em 7 dias", "concluídas · com falha");
                match next.first() {
                    Some(r) => stat(&mut cols[3], r.next_run.rsplit(' ').next().unwrap_or(""), "próxima execução", &format!("{} · {}", r.name, r.next_run.split(' ').next().unwrap_or(""))),
                    None => stat(&mut cols[3], "—", "próxima execução", "nenhuma rotina ativa"),
                }
                stat(&mut cols[4], &messages.to_string(), "mensagens entre bots", &format!("{} esteiras em 30 dias · {} webhooks", fontes.chains.len(), fontes.webhooks));
            });
            section_title(ui, "Esteiras entre bots", "Quem entregou trabalho para quem nos últimos 30 dias. Clique num bot para ver só as esteiras dele e configurar: modelo, esforço, rotinas e ligações.");
            self.flow_section(ui, &fontes);
            ui.add_space(6.0);
            for chain in fontes.chains.iter().take(12) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to)), 14.0, c_ink()));
                    tag(ui, &format!("{} mensagens", chain.count), PALE.gamma_multiply(0.7), DEEP);
                    ui.label(RichText::new(format!("última {}", chain.last_at)).size(12.5).color(c_muted()));
                })
                .response
                .on_hover_text(&chain.sample);
            }
            section_title(ui, "Cadeias de rotina configuradas", "Quando a rotina roda, o resultado passa de um bot para o outro sozinho.");
            if fontes.flow_links.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "Nenhuma cadeia configurada no OpenBot e {} destinos externos de resultado. As esteiras acima são delegações feitas por mensagem.",
                        fontes.destinations
                    ))
                    .size(13.0)
                    .color(c_muted()),
                );
            }
            for link in &fontes.flow_links {
                let routine = fontes.routines.iter().find(|r| r.id == link.routine_id).map(|r| r.name.clone()).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(format!("{}{ARROW}{}", fontes.bot_label(&link.from), fontes.bot_label(&link.to)), 14.0, c_ink()));
                    if !routine.is_empty() {
                        tag(ui, &routine, PALE.gamma_multiply(0.7), DEEP);
                    }
                    ui.label(RichText::new(&link.instruction).size(12.5).color(c_muted()));
                });
            }
            section_title(ui, "Rotinas por bot", "Agenda, próxima execução, último resultado e saldo de 7 dias. Editar, pausar, retomar e ligar a outro bot passam pelo Sett, que aplica com as ferramentas oficiais do OpenBot; Rodar agora usa a API local. Tudo pede confirmação.");
            ui.horizontal_wrapped(|ui| {
                for (index, label) in ["Todas", "Ativas", "Pausadas", "Com falha"].into_iter().enumerate() {
                    if chip(ui, label, self.auto_filter == index as u8).clicked() {
                        self.auto_filter = index as u8;
                    }
                }
            });
            let filter = self.auto_filter;
            for bot in &fontes.bots {
                let routines: Vec<_> = fontes
                    .routines_of(&bot.id)
                    .into_iter()
                    .filter(|r| match filter {
                        1 => r.active,
                        2 => !r.active,
                        3 => r.failed7 > 0 || status_ok(&r.last_status) == Some(false),
                        _ => true,
                    })
                    .collect();
                if routines.is_empty() {
                    continue;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    crate::ecosystem::draw_logo(ui.painter(), &self.logos, crate::ecosystem::vendor(&bot.model).1, tile, 1.0);
                    ui.label(bold(&bot.name, 17.0, c_ink()));
                    ui.label(RichText::new(format!("{} · {} rotinas", crate::ecosystem::pretty(&bot.model), routines.len())).size(13.0).color(c_muted()));
                    if small_btn(ui, "Conversar").clicked() {
                        self.talk_to(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
                    }
                });
                for routine in routines {
                    card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if routine.active {
                                tag(ui, "ativa", TEAL.gamma_multiply(0.3), DEEP);
                            } else {
                                tag(ui, "pausada", c_line().gamma_multiply(0.7), c_muted());
                            }
                            ui.label(bold(&routine.name, 15.0, c_ink()));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(describe_schedule(&routine.schedule)).size(13.0));
                            if !routine.next_run.is_empty() {
                                ui.label(RichText::new(format!("· próxima {}", routine.next_run)).size(13.0).color(c_muted()));
                            }
                            ui.label(RichText::new("· última:").size(13.0).color(c_muted()));
                            status_tag(ui, &routine.last_status);
                            if !routine.last_at.is_empty() {
                                ui.label(RichText::new(&routine.last_at).size(12.5).color(c_muted()));
                            }
                            ui.label(RichText::new(format!("· 7 dias: {} ok, {} com falha", routine.ok7, routine.failed7)).size(12.5).color(c_muted()));
                        });
                        if !routine.last_error.is_empty() {
                            ui.label(RichText::new(format!("Erro: {}", routine.last_error)).size(12.5).color(CORAL));
                        }
                        if !routine.last_output.is_empty() {
                            ui.add(egui::Label::new(RichText::new(format!("Último resultado: {}", routine.last_output)).size(12.5).color(c_muted())).truncate())
                                .on_hover_text(&routine.last_output);
                        }
                        ui.add(egui::Label::new(RichText::new(&routine.instruction).size(12.0).color(c_muted())).truncate()).on_hover_text(&routine.instruction);
                        self.routine_actions(ui, &fontes, routine);
                    });
                    ui.add_space(3.0);
                }
            }
            section_title(ui, "Workflows", "Os fluxos visuais do OpenBot, com o gatilho e a última execução.");
            if fontes.workflows.is_empty() {
                ui.label(RichText::new("Nenhum workflow criado.").color(c_muted()));
            }
            for flow in &fontes.workflows {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(&flow.title, 15.0, c_ink()));
                        tag(ui, &format!("{} nós", flow.nodes), PALE.gamma_multiply(0.7), DEEP);
                        status_tag(ui, &flow.last_status);
                    });
                    let mut line = vec![describe_schedule(&flow.schedule), format!("{} execuções", flow.runs)];
                    if !flow.last_at.is_empty() {
                        line.push(format!("última {}", flow.last_at));
                    }
                    if !flow.next_run.is_empty() {
                        line.push(format!("próxima {}", flow.next_run));
                    }
                    ui.label(RichText::new(line.join(" · ")).size(13.0).color(c_muted()));
                    let agents: Vec<&str> = flow.agents.iter().map(|a| fontes.bot_name(a)).collect();
                    ui.label(
                        RichText::new(if agents.is_empty() { "Sem bot ligado: só o gatilho.".to_owned() } else { format!("Bots: {}", agents.join(", ")) })
                            .size(12.5)
                            .color(c_muted()),
                    );
                });
            }
            if !fontes.channel_routines.is_empty() {
                section_title(ui, "Rotinas de canal", "Rotinas que rodam num canal com vários bots.");
                for routine in &fontes.channel_routines {
                    ui.horizontal_wrapped(|ui| {
                        if routine.archived {
                            tag(ui, "canal arquivado", c_line().gamma_multiply(0.7), c_muted());
                        } else if routine.active {
                            tag(ui, "ativa", TEAL.gamma_multiply(0.3), DEEP);
                        } else {
                            tag(ui, "pausada", c_line().gamma_multiply(0.7), c_muted());
                        }
                        ui.label(bold(&routine.name, 14.0, c_ink()));
                        ui.label(RichText::new(format!("{} · {}", routine.channel, describe_schedule(&routine.schedule))).size(12.5).color(c_muted()));
                    });
                }
            }
        });
    }
}

/// As contas que têm dado real neste computador, na ordem da tela. Uma conta sem plano e sem uso não entra.
fn real_accounts(fontes: &Fontes) -> Vec<(&'static str, Option<&'static str>, crate::ecosystem::Logo)> {
    use crate::ecosystem::Logo;
    let used = |runtime: &str| fontes.usage.iter().any(|u| u.provider == runtime);
    let mut list = Vec::new();
    if fontes.subs.claude.is_some() {
        list.push(("Claude (Claude Code e Desktop)", Some("claude"), Logo::Claude));
    }
    if fontes.subs.codex.is_some() {
        list.push(("ChatGPT / Codex", Some("codex"), Logo::OpenAi));
    }
    if fontes.subs.grok.is_some() || used("grok") {
        list.push(("Grok", Some("grok"), Logo::Xai));
    }
    if !fontes.bots.is_empty() {
        list.push(("OpenBot", None, Logo::OpenBot));
    }
    if fontes.subs.hermes.is_some() {
        list.push(("Hermes Agent", Some("hermes"), Logo::Hermes));
    }
    if fontes.subs.opencode.is_some() {
        list.push(("OpenCode", Some("opencode"), Logo::OpenCode));
    }
    if used("antigravity") {
        list.push(("Google Antigravity / Gemini", Some("antigravity"), Logo::Antigravity));
    }
    list
}

/// Como conseguir o dado quando o app não grava plano nem uso em arquivo local.
fn no_data_hint(label: &str) -> String {
    let lower = label.to_lowercase();
    let what = if lower.contains("grok bot") {
        "O app Grok Bot não registra conta nem uso neste computador. A conta Grok (plano e uso) está no cartão Grok, em IAs locais."
    } else if lower.contains("grok") || lower.contains("xai") {
        "O Grok Bot e o runtime grok não gravam plano nem uso em arquivo local legível. O plano aparece nas configurações da conta no grok.com; o uso de API, no console da xAI."
    } else if lower.contains("antigravity") || lower.contains("gemini") {
        "O Antigravity não grava plano nem uso em arquivo local legível. O plano do Google aparece em one.google.com, na conta Google usada."
    } else if lower.contains("deepseek") || lower.contains("copilot") {
        "Esses apps não gravam plano nem uso em arquivo local legível. Consulte a página da conta de cada um."
    } else {
        "Nenhum arquivo local deste app registra plano ou uso."
    };
    format!("{what} Para trazer ao Rizoma, uma chave de leitura teria de entrar pelo Vault do OpenBot, nunca pelo chat.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cobranca_e_dica_sem_dado_em_portugues() {
        assert_eq!(billing_name("google_play_subscription"), "assinatura pelo Google Play");
        assert_eq!(billing_name(""), "sem dado");
        assert!(no_data_hint("Grok / xAI").contains("grok.com"));
        assert!(no_data_hint("Google Antigravity / Gemini").contains("one.google.com"));
        assert!(no_data_hint("x").contains("Vault"));
    }

    /// Pedido do Bernardo: só as contas com dado real; o Grok normal entra, o Grok Bot e os sem dado não.
    #[test]
    fn so_contas_com_dado_real_entram_nas_assinaturas() {
        let mut fontes = Fontes::default();
        assert!(real_accounts(&fontes).is_empty(), "sem fonte, nenhum cartão");
        fontes.subs.grok = Some(crate::fontes::Grok { plan: "SuperGrok Plus".into(), ..Default::default() });
        fontes.subs.claude = Some(Default::default());
        fontes.usage.push(crate::fontes::Usage { agent_id: "a".into(), provider: "antigravity".into(), ..Default::default() });
        let titles: Vec<&str> = real_accounts(&fontes).iter().map(|(t, _, _)| *t).collect();
        assert_eq!(titles, ["Claude (Claude Code e Desktop)", "Grok", "Google Antigravity / Gemini"]);
        assert!(titles.iter().all(|t| !t.contains("Grok Bot") && !t.contains("DeepSeek") && !t.contains("Copilot")));
    }

    #[test]
    fn linha_de_uso_mostra_tokens_e_custo() {
        let sum = UsageSum { turns: 3, input: 12_400, cached: 3_828_855, output: 950, cost: 0.61 };
        assert_eq!(usage_line(&sum), "3 turnos · 12,4 mil de entrada · 3,8 mi em cache · 950 de saída · US$ 0,61 estimados");
    }

    fn fontes_de_bots() -> Fontes {
        let mut fontes = Fontes::default();
        for n in 0..6 {
            fontes.bots.push(BotInfo { id: format!("b{n}"), name: format!("Sett Bot {n}"), title: "Resumo bem comprido do que o bot faz, para provar que a linha quebra dentro do cartão".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), effort: "high".into(), access: String::new() });
            for r in 0..3 {
                fontes.routines.push(crate::fontes::Routine {
                    id: format!("r{n}-{r}"),
                    agent_id: format!("b{n}"),
                    name: "Agendar post Google 17h a partir do Instagram, segunda, quarta e sexta 12h30".into(),
                    active: r == 0,
                    schedule: serde_json::json!({"kind": "weekdays", "time": "09:00"}),
                    ..Default::default()
                });
            }
            fontes.usage.push(crate::fontes::Usage { agent_id: format!("b{n}"), provider: "claude".into(), model: "claude-sonnet-5-5".into(), ..Default::default() });
        }
        fontes
    }

    /// Defeito (captura 10 do Bernardo): os cartões "Seus bots" estouravam à direita da janela e o texto não quebrava.
    #[test]
    fn cartoes_dos_bots_cabem_na_largura_da_janela() {
        use egui_kittest::kittest::Queryable;
        for (w, h) in [(1920.0_f32, 940.0_f32), (1280.0, 850.0), (1024.0, 700.0), (860.0, 620.0)] {
            let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_eframe(|cc| {
                let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
                app.motion_on = false;
                app.page = Page::Apps;
                app.fontes = Some(fontes_de_bots());
                app
            });
            harness.run_steps(8);
            let texts: Vec<_> = harness.get_all_by_label_contains("30 dias").map(|n| n.rect()).chain(harness.get_all_by_label_contains("Agendar post").map(|n| n.rect())).collect();
            assert!(!texts.is_empty());
            assert!(texts.iter().all(|r| r.max.x <= w + 0.5), "texto fora da janela de {w}x{h}: {texts:?}");
            let buttons: Vec<_> = harness.get_all_by_label("Conversar no Início").map(|n| n.rect()).collect();
            assert!(!buttons.is_empty(), "os bots aparecem em {w}x{h}");
            assert!(buttons.iter().all(|r| r.max.x <= w + 0.5), "botão fora da janela de {w}x{h}: {buttons:?}");
        }
    }

    /// Defeito (captura 06 e auditoria): colunas da tabela de rotinas do modal Automações passavam por baixo dos botões.
    #[test]
    fn colunas_da_tabela_de_rotinas_nao_passam_por_baixo_dos_botoes() {
        for width in [640.0_f32, 700.0, 820.0, 1000.0] {
            let actions = 290.0;
            let (next_x, state_x, name_room, next_room) = super::agentico::routine_columns(width, actions);
            assert!(16.0 + 26.0 + name_room <= next_x, "nome invade a próxima execução em {width}");
            assert!(next_x + next_room <= state_x, "próxima execução invade o estado em {width}");
            assert!(state_x + 100.0 <= width - actions, "estado invade os botões em {width}");
        }
    }

    /// Defeito (auditoria): em 860x620 a tabela do modal Automações aparecia só com o cabeçalho; os botões da linha
    /// têm de estar na janela.
    #[test]
    fn modal_de_automacoes_mostra_as_linhas_em_860_por_620() {
        use egui_kittest::kittest::Queryable;
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(860.0, 620.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.fontes = Some(fontes_de_bots());
            app.ag.overlay = Some(super::agentico::Overlay::Automacao);
            app
        });
        harness.run_steps(10);
        let rect = harness.get_all_by_label("Rodar agora").next().expect("a primeira rotina aparece").rect();
        assert!(rect.max.x <= 860.0 && rect.max.y <= 620.0 && rect.min.x >= 0.0, "botão fora da janela: {rect:?}");
    }

    /// Assistente "Nova rotina" no Início: do primeiro passo até o pedido, sem enviar nada (não há OpenBot nos testes).
    #[test]
    fn assistente_de_nova_rotina_leva_do_nome_ao_pedido() {
        use egui_kittest::kittest::Queryable;
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.fontes = Some(fontes_de_bots());
            app.ag.overlay = Some(super::agentico::Overlay::Automacao);
            app.creator = Some(esteiras_view::Creator::new(fontes_de_bots().bots[0].clone(), true));
            app
        });
        harness.run_steps(6);
        {
            let creator = harness.state_mut().creator.as_mut().unwrap();
            creator.name = "Resumo diário".into();
            creator.instruction = "Resuma o dia.".into();
        }
        harness.run_steps(3);
        harness.get_by_label("Próximo").click();
        harness.run_steps(4);
        harness.get_by_label("Sex").click();
        harness.run_steps(3);
        harness.get_by_label("08:00").click();
        harness.run_steps(3);
        {
            let c = harness.state().creator.as_ref().unwrap();
            assert_eq!((c.form.kind, c.form.weekday, c.form.time.as_str(), c.step), (crate::esteiras::Kind::Weekly, 5, "08:00", 1));
            let text = esteiras_view::wizard_request(c, "2026-11-19T10:00:00-03:00").unwrap();
            assert!(text.contains("Resumo diário") && text.contains("weekly"), "{text}");
        }
        harness.get_by_label("Próximo").click();
        harness.run_steps(4);
        assert_eq!(harness.state().creator.as_ref().unwrap().step, 2);
        harness.get_by_label("Criar rotina").click();
        harness.run_steps(4);
        assert!(harness.state().changes.is_empty(), "sem OpenBot, nada é enviado");
    }

    /// A prévia da próxima execução: dias úteis às 09:00 numa quinta-feira às 10:00 cai na sexta; mensal e uma vez também.
    #[test]
    fn previa_da_proxima_execucao_conta_certo() {
        use crate::esteiras::{Kind, ScheduleForm};
        let now = "2026-11-19 10:00:00"; // quinta-feira
        let form = |kind, time: &str| ScheduleForm { kind, time: time.into(), weekday: 1, day: 1, hours: 4, date: "2026-12-05".into() };
        let text = |f: &ScheduleForm| esteiras_view::next_run_minutes(f, now).map(|at| esteiras_view::describe_next_run(at, now));
        assert_eq!(text(&form(Kind::Weekdays, "09:00")).as_deref(), Some("amanhã, 09:00"));
        assert_eq!(text(&form(Kind::Daily, "18:00")).as_deref(), Some("hoje, 18:00"));
        assert_eq!(text(&form(Kind::Weekly, "09:30")).as_deref(), Some("segunda, 09:30"));
        assert_eq!(text(&form(Kind::Monthly, "07:00")).as_deref(), Some("01/12, 07:00"));
        assert_eq!(text(&form(Kind::Once, "12:00")).as_deref(), Some("05/12, 12:00"));
        assert_eq!(text(&form(Kind::Daily, "9h")), None, "hora mal escrita não tem prévia");
    }
}
