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
                    ui.label(bold(format!("Plano {}", fontes::claude_plan(claude)), tipo::CORPO, c_ink()));
                    if !claude.account.is_empty() {
                        ui.label(RichText::new(format!("Conta {} · {}", claude.account, billing_name(&claude.billing))).size(tipo::CONTROLE).color(c_muted()));
                    }
                    for (window, name) in [(&claude.five, "5 h"), (&claude.week, "semana")] {
                        if let Some(window) = window {
                            linha_de_limite(ui, &format!("Janela de {name}"), window.pct, &format!("redefine em {}", window.resets));
                        }
                    }
                    ui.label(RichText::new(format!("Fonte: cache de uso do Claude Code (~/.claude.json), de {}.", claude.fetched_at)).size(tipo::SECUNDARIO).color(c_muted()));
                    if let Some(desktop) = &fontes.subs.desktop {
                        ui.add_space(espaco::S);
                        ui.label(bold("Claude Desktop", tipo::CORPO, c_ink()));
                        ui.label(RichText::new("Aplicativo instalado neste computador. O arquivo de uso não traz o nome do plano nem o preço.").size(tipo::SECUNDARIO).color(c_muted()));
                        for (window, name) in [(&desktop.five, "5 h"), (&desktop.week, "semana")] {
                            if let Some(window) = window {
                                linha_de_limite(ui, &format!("Janela de {name}"), window.pct, "");
                            }
                        }
                        ui.label(RichText::new("Fonte: plan-usage-history.json do Claude Desktop. Sem token e sem preço.").size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    ui.label(
                        RichText::new("O Claude Code renova este número sozinho enquanto está em uso; não há comando que force sem abrir sessão. Para atualizar na hora, use /usage dentro do Claude Code.")
                            .size(tipo::SECUNDARIO)
                            .color(c_muted()),
                    );
                }
            }
            Some("codex") => {
                if let Some(codex) = &fontes.subs.codex {
                    shown = true;
                    ui.label(bold(format!("Plano ChatGPT {}", plan_name(&codex.plan)), tipo::CORPO, c_ink()));
                    for window in [&codex.primary, &codex.secondary].into_iter().flatten() {
                        linha_de_limite(ui, &format!("Janela de {}", fontes::window_name(window, "uso")), window.pct, &format!("redefine em {}", window.resets));
                    }
                    if !codex.credits.is_empty() {
                        ui.label(RichText::new(format!("Créditos: {}", codex.credits)).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    let source = if codex.live {
                        format!("Fonte: a conta, pelo codex app-server (account/rateLimits/read), lida às {}. Não abre conversa nem gasta cota.", codex.at.rsplit(' ').next().unwrap_or(""))
                    } else {
                        format!("Fonte: último turno gravado do Codex (~/.codex/sessions), de {}. Clique em Atualizar agora para ler da conta.", codex.at)
                    };
                    ui.label(RichText::new(source).size(tipo::SECUNDARIO).color(c_muted()));
                    if !self.codex_note.is_empty() {
                        ui.label(RichText::new(format!("Não li da conta agora: {}", self.codex_note)).size(tipo::SECUNDARIO).color(c_perigo()));
                    }
                }
            }
            Some("opencode") => {
                if let Some(totals) = &fontes.subs.opencode {
                    shown = true;
                    totals_lines(ui, totals);
                    ui.label(RichText::new("Fonte: opencode.db, só leitura.").size(tipo::SECUNDARIO).color(c_muted()));
                }
            }
            Some("grok") => {
                if let Some(grok) = &fontes.subs.grok {
                    shown = true;
                    let plan = if grok.plan.is_empty() { "não informado no cache".to_owned() } else { grok.plan.clone() };
                    ui.label(bold(format!("Plano {plan}"), tipo::CORPO, c_ink()));
                    ui.label(
                        RichText::new(format!("{} sessões e {} mensagens nos últimos 30 dias", grok.sessions, grok.messages))
                            .size(tipo::CONTROLE),
                    );
                    if !grok.models.is_empty() {
                        let names: Vec<String> = grok.models.iter().map(|m| crate::ecosystem::pretty(m)).collect();
                        ui.label(RichText::new(format!("Modelos: {}", names.join(", "))).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    if let Some(uso) = &self.grok_uso.as_ref().filter(|u| u.sessoes > 0) {
                        ui.label(RichText::new(format!("{} de entrada · {} de saída · {} mensagens em {} sessões (30 dias, lido de ~/.grok)", human_tokens(uso.entrada), human_tokens(uso.saida), uso.mensagens, uso.sessoes)).size(tipo::CONTROLE));
                    }
                    if !grok.last_at.is_empty() {
                        ui.label(RichText::new(format!("Último uso: {}", grok.last_at)).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    ui.label(
                        RichText::new(format!("Fonte: cache da conta do Grok (~/.grok), atualizado em {}.", grok.fetched_at))
                            .size(tipo::SECUNDARIO)
                            .color(c_muted()),
                    );
                }
            }
            Some("hermes") => {
                if let Some(totals) = &fontes.subs.hermes {
                    shown = true;
                    totals_lines(ui, totals);
                    ui.label(RichText::new("Fonte: state.db do Hermes, só leitura.").size(tipo::SECUNDARIO).color(c_muted()));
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
            ui.label(bold(format!("{} bots · uso dos últimos 30 dias", fontes.bots.len()), tipo::CORPO, c_ink()));
            ui.label(RichText::new(usage_line(&total)).size(tipo::CONTROLE));
            for (runtime, sum) in by_runtime {
                ui.label(RichText::new(format!("{runtime}: {} turnos · {}", sum.turns, money(sum.cost))).size(tipo::SECUNDARIO).color(c_muted()));
            }
            ui.label(RichText::new("Os bots usam as contas dos runtimes (Claude, Codex, Grok…). O custo é a estimativa do OpenBot a preço de tabela.").size(tipo::SECUNDARIO).color(c_muted()));
        } else if let Some(runtime) = runtime
            && let Some((_, sum)) = fontes.usage_by_provider().into_iter().find(|(p, _)| p == runtime)
        {
            shown = true;
            ui.add_space(espaco::XS);
            ui.label(RichText::new(format!("Bots do OpenBot neste runtime, 30 dias: {}", usage_line(&sum))).size(tipo::SECUNDARIO).color(c_muted()));
        }
        if !shown {
            ui.label(bold("sem dado", tipo::CORPO, c_ink()));
            ui.label(RichText::new(no_data_hint(label)).size(tipo::SECUNDARIO).color(c_muted()));
        }
    }

    pub(in crate::desktop) fn apps(&mut self, ui: &mut Ui) {
        self.atalhos_do_uso(ui.ctx()); // ENCAIXE paineis: usage.period.*
        let subtitle = format!(
            "Assinaturas e uso lidos ao vivo, sem credenciais · {} bots · {} ferramentas de texto instaladas",
            self.fontes.as_ref().map(|f| f.bots.len()).unwrap_or(0),
            self.harnesses.len()
        );
        masthead_placa(ui, "Uso", "contas, bots e ferramentas", &subtitle, gravuras::Placa::Portal);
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
                ui.label(display("O que o Rizoma fez", tipo::TITULO_SECAO, c_ink()));
                ui.label(RichText::new(&self.atividade_cache).size(tipo::CORPO).color(c_ink()));
                ui.add_space(espaco::L);
            }
            ui.horizontal_wrapped(|ui| live_badge(ui, self));
            let fontes = self.fontes.clone().unwrap_or_default();
            let cli = self.cli_models.clone();
            ui.add_space(espaco::LINHA);
            // Conta do Claude, modelo da thread e limites ao vivo: o mesmo painel que abre dentro do Início.
            ui.label(display("Conta, modelo e limites ao vivo", tipo::TITULO_SECAO, c_ink()));
            ui.label(RichText::new("A conta e o modelo valem para a thread aberta no Início (ou para a próxima thread nova). Os limites do Claude vêm do próprio CLI (/usage, sem gastar cota) e de cada turno.").size(tipo::CONTROLE).color(c_muted()));
            ui.add_space(espaco::XS);
            let width = ui.available_width().min(760.0);
            ui.allocate_ui(vec2(width, 0.0), |ui| card(ui, |ui| self.usage_body(ui, false)));
            ui.add_space(espaco::L);
            self.history_ui(ui);
            ui.add_space(espaco::L);
            ui.horizontal_wrapped(|ui| {
                ui.label(display("Assinaturas e uso", tipo::TITULO_SECAO, c_ink()));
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
                .size(tipo::CONTROLE)
                .color(c_muted()),
            );
            ui.add_space(espaco::XS);
            let subs = real_accounts(&fontes);
            for (n, row) in subs.chunks(2).enumerate() {
                let group = format!("assinaturas-{n}");
                ui.columns(2, |cols| {
                    for (col, (title, runtime, logo)) in cols.iter_mut().zip(row) {
                        card_equal(col, &group, |ui| {
                            ui.horizontal(|ui| {
                                let (tile, _) = ui.allocate_exact_size(Vec2::splat(altura::PADRAO + espaco::XXS), Sense::hover());
                                crate::ecosystem::draw_logo(ui.painter(), &self.logos, *logo, tile, 1.0);
                                ui.label(bold(*title, tipo::CORPO, c_ink()));
                            });
                            let label = if runtime.is_none() { "OpenBot" } else { title };
                            self.subscription_block(ui, &fontes, label, *runtime);
                        });
                    }
                });
                ui.add_space(espaco::LINHA);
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
                ui.add_space(espaco::LINHA);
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
                                ui.label(bold(&runtime.name, tipo::CORPO, c_ink()));
                            });
                            ui.label(RichText::new(format!("versão {version}")).size(tipo::SECUNDARIO).color(c_muted()));
                            ui.label(RichText::new(format!("{bots} bot(s)")).size(tipo::SECUNDARIO).color(c_muted()));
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
                                    ui.label(bold(&harness.label, tipo::CORPO, c_ink()));
                                    let kind = match &harness.delivery {
                                        harness::Delivery::OpenBot => "App · times de bots",
                                        harness::Delivery::Cli { .. } => "CLI de agente",
                                        harness::Delivery::App(_) => "App de desktop",
                                    };
                                    ui.label(RichText::new(kind).size(tipo::SECUNDARIO).color(c_muted()));
                                });
                            });
                            let version = self
                                .inventory
                                .apps
                                .iter()
                                .find(|a| a.name == harness.label || a.name.starts_with(&harness.label))
                                .map(|a| a.detail.clone());
                            if let Some(version) = version {
                                ui.label(RichText::new(version).size(tipo::SECUNDARIO).color(c_muted()));
                            }
                            let model = match (&harness.delivery, cli.get(&harness.label)) {
                                (harness::Delivery::Cli { .. }, Some(model)) => format!("Modelo fixado: {}", crate::ecosystem::pretty(model)),
                                (harness::Delivery::Cli { .. }, None) => "Modelo padrão da conta".into(),
                                (harness::Delivery::OpenBot, _) => format!("{} bots · cada um com o seu modelo", fontes.bots.len()),
                                (harness::Delivery::App(_), _) => "Modelo escolhido dentro do app".into(),
                            };
                            ui.label(RichText::new(model).size(tipo::CONTROLE));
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
                ui.add_space(espaco::LINHA);
            }
            if !fontes.errors.is_empty() || !self.fontes_error.is_empty() {
                section_title(ui, "Fontes que não li agora", "");
                if !self.fontes_error.is_empty() {
                    ui.label(RichText::new(&self.fontes_error).size(tipo::SECUNDARIO).color(c_perigo()));
                }
                for error in &fontes.errors {
                    // A frase em português na tela; a exceção crua fica na dica, para diagnóstico.
                    ui.label(RichText::new(erro_de_fonte(error)).size(tipo::SECUNDARIO).color(c_muted()))
                        .on_hover_text(format!("Detalhe técnico: {error}"));
                }
            }
        });
    }
}

/// Cor da barra de um limite: neutra-menta e, perto do teto, âmbar (a partir de 80 % usado) e coral (90 %), os
/// mesmos cortes do `UsageRow` do T3 (`used >= 90` erro, `>= 80` aviso).
pub(in crate::desktop) fn cor_do_limite(usado: f64) -> Color32 {
    if usado >= 90.0 {
        c_perigo()
    } else if usado >= 80.0 {
        c_aviso()
    } else {
        c_sucesso()
    }
}

/// Largura do trecho cheio da barra: proporcional ao uso e nunca menor que 6 px quando há algum uso (o `max(fill%, 6px)`
/// do T3), para o 1 % não sumir.
pub(in crate::desktop) fn preenchimento_do_limite(usado: f64, largura: f32) -> f32 {
    let usado = usado.clamp(0.0, 100.0);
    if usado <= 0.0 { 0.0 } else { (largura * (usado / 100.0) as f32).max(6.0_f32.min(largura)) }
}

/// Uma janela de limite no desenho do `LimitWindows` do T3: nome em cinza com o "N% usado" encostado na coluna, a
/// barra arredondada de 12 px no meio e, à direita, quando a janela volta. Linha de 24 px, sem fundo.
pub(in crate::desktop) fn linha_de_limite(ui: &mut Ui, nome: &str, usado: f64, detalhe: &str) {
    let usado = usado.clamp(0.0, 100.0);
    let total = ui.available_width();
    let (rect, resposta) = ui.allocate_exact_size(vec2(total, altura::PEQUENO), Sense::hover());
    let apertada = total < 420.0;
    let coluna_a = if apertada { (total * 0.42).min(150.0) } else { 176.0_f32.min(total * 0.34) };
    let coluna_c = if detalhe.is_empty() || apertada { 0.0 } else { 176.0_f32.min(total * 0.3) };
    let folga = espaco::M;
    let pct = format!("{usado:.0}% usado");
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{nome}: {pct}")));
    let cinza = c_muted();
    let clip = ui.painter().with_clip_rect(Rect::from_min_max(rect.min, pos2(rect.left() + coluna_a, rect.bottom())));
    clip.text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, nome, font(tipo::SECUNDARIO, "dm"), cinza);
    ui.painter().text(pos2(rect.left() + coluna_a, rect.center().y), Align2::RIGHT_CENTER, &pct, font(tipo::SECUNDARIO, "dm-bold"), c_ink());
    let barra = Rect::from_min_max(
        pos2(rect.left() + coluna_a + folga, rect.center().y - 6.0),
        pos2((rect.right() - coluna_c - if coluna_c > 0.0 { folga } else { 0.0 }).max(rect.left() + coluna_a + folga + 12.0), rect.center().y + 6.0),
    );
    ui.painter().rect_filled(barra, 6, c_line().gamma_multiply(0.7));
    let cheio = preenchimento_do_limite(usado, barra.width());
    if cheio > 0.0 {
        ui.painter().rect_filled(Rect::from_min_size(barra.min, vec2(cheio, barra.height())), 6, cor_do_limite(usado));
    }
    if coluna_c > 0.0 {
        let clip = ui.painter().with_clip_rect(Rect::from_min_max(pos2(rect.right() - coluna_c, rect.top()), rect.right_bottom()));
        clip.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, detalhe, font(tipo::SECUNDARIO, "dm"), cinza);
    } else if !detalhe.is_empty() {
        ui.label(RichText::new(detalhe).size(tipo::SECUNDARIO).color(cinza));
    }
}

/// Uma linha de "Fontes que não li agora", em português. O leitor de fontes (`fontes::PROBE_PY`) devolve
/// `Fonte: TipoDaExceção: mensagem` do Python; a tela mostra a fonte e o motivo, sem o nome da exceção nem a mensagem
/// em inglês. Tipo desconhecido vira uma frase genérica (a exceção crua continua na dica do mouse).
pub(in crate::desktop) fn erro_de_fonte(bruto: &str) -> String {
    let (fonte, resto) = match bruto.split_once(": ") {
        Some((fonte, resto)) if resto.contains(": ") || resto.ends_with("Error") || resto.contains("Error") => (fonte.trim(), resto),
        _ => ("", bruto),
    };
    let (tipo_erro, mensagem) = resto.split_once(": ").unwrap_or((resto, ""));
    // O arquivo do `[Errno 2] No such file or directory: 'C:\\x\\y.json'`, só o nome.
    let arquivo = || {
        let caminho = mensagem.rsplit_once(": ").map(|(_, c)| c).unwrap_or("").trim().trim_matches(['\'', '"']);
        caminho.rsplit(['\\', '/']).find(|p| !p.is_empty()).unwrap_or("").to_owned()
    };
    let com_arquivo = |frase: &str| match arquivo() {
        nome if nome.is_empty() => frase.to_owned(),
        nome => format!("{frase} ({nome})"),
    };
    let motivo = match tipo_erro.trim() {
        "FileNotFoundError" => com_arquivo("arquivo não encontrado"),
        "PermissionError" => com_arquivo("sem permissão para ler o arquivo"),
        "IsADirectoryError" | "NotADirectoryError" => com_arquivo("o caminho não é o esperado"),
        "OperationalError" if mensagem.contains("unable to open database") => "não consegui abrir o banco de dados".to_owned(),
        "OperationalError" if mensagem.contains("locked") => "o banco de dados estava ocupado; leio de novo na próxima volta".to_owned(),
        "OperationalError" if mensagem.contains("no such table") || mensagem.contains("no such column") => {
            "o banco de dados está num formato que eu não conheço".to_owned()
        }
        "DatabaseError" => "o banco de dados está corrompido ou não é um banco".to_owned(),
        "JSONDecodeError" => "o arquivo não é um JSON válido".to_owned(),
        "UnicodeDecodeError" => "o arquivo tem caracteres que não consegui ler".to_owned(),
        "TimeoutError" => "a leitura demorou demais".to_owned(),
        _ => "não consegui ler esta fonte".to_owned(),
    };
    if fonte.is_empty() { motivo } else { format!("{fonte}: {motivo}") }
}

#[cfg(test)]
#[path = "../../../tests/regression/erros_das_fontes_em_ingles.rs"]
mod erros_das_fontes_em_ingles;

#[cfg(test)]
#[path = "../../../tests/regression/config-limite-de-uso-some-com-1-por-cento.rs"]
mod config_limite_de_uso_some_com_1_por_cento;
