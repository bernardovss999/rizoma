//! A janela de Uso do Início: limites ao vivo, modelo e esforço da thread nova.

use super::*;

impl Desktop {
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
        painter.rect_filled(area, 0, if crate::tema::escuro() { Color32::BLACK } else { NAVY }.gamma_multiply(veil * t));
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
                                ui.label(RichText::new(text).size(tipo::CONTROLE).color(c_muted()));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.add(egui::Label::new(RichText::new("Abrir a aba inteira").size(tipo::CONTROLE).color(crate::tema::c_link()).underline()).sense(Sense::click())).clicked() {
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
        // --- Contas do Claude: lista com a ativa marcada, um clique troca; adicionar passo a passo; remover confirma.
        let selected = self.current_account();
        self.accounts_list(ui, &selected);
        if !compact {
            ui.label(RichText::new("Trocar a conta de uma conversa abre uma sessão nova nela.").size(tipo::SECUNDARIO).color(c_muted()));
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
                                    let mut rotulos = vec!["Padrão".to_string()];
                                    let mut linhas = Vec::new();
                                    let padrao = menu_row(ui, &self.logos, None, "Padrão", self.t3.effort.is_empty());
                                    if padrao.clicked() {
                                        self.set_effort(String::new());
                                        ui.close();
                                    }
                                    linhas.push(padrao);
                                    for effort in &efforts {
                                        let rotulo = crate::t3::models::effort_label(effort);
                                        let linha = menu_row(ui, &self.logos, None, &rotulo, &self.t3.effort == effort).on_hover_text(effort_hint(effort));
                                        if linha.clicked() {
                                            self.set_effort(effort.clone());
                                            ui.close();
                                        }
                                        rotulos.push(rotulo);
                                        linhas.push(linha);
                                    }
                                    // T3 #40798: uma letra digitada leva à próxima linha cujo rótulo começa com ela.
                                    let atual = linhas.iter().position(|l| l.has_focus());
                                    let (letras, modificador) = ui.input(|i| (i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect::<Vec<_>>(), i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command));
                                    let refs: Vec<&str> = rotulos.iter().map(String::as_str).collect();
                                    for letra in letras {
                                        if let Some(i) = crate::contratos::typeahead_esforco::proxima_linha_esforco(&refs, atual, &letra, modificador, false) {
                                            linhas[i].request_focus();
                                        }
                                    }
                                });
                            });
                        });
                    }
                }
            });
            let note = if running { "Vale a partir da próxima mensagem; o turno atual continua no modelo dele." } else { "Vale a partir da próxima mensagem, na mesma conversa." };
            ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(c_muted()));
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
                                ui.label(RichText::new(format!("{label}  {}", fontes::human_tokens(value))).size(tipo::SECUNDARIO).color(c_muted()));
                            }
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    let attempts = format!("{} passos · {} falhas de ferramenta · {} erros do turno", last.tools.len(), last.tool_failures, last.run_errors);
                    ui.label(RichText::new(attempts).size(tipo::SECUNDARIO).color(c_muted()));
                    if let Some(ms) = last.idle_ms {
                        ui.label(RichText::new(format!("Após {} de pausa", crate::t3::timeline::duration_label(ms))).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    if let Some(ms) = last.first_text_ms {
                        ui.label(RichText::new(format!("Primeiro texto em {:.2} s", ms as f64 / 1000.0)).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                    if last.secs > 0.0 {
                        ui.label(RichText::new(format!("Turno em {:.2} s", last.secs)).size(tipo::SECUNDARIO).color(c_muted()));
                    }
                });
                if let Some(result) = &last.verification {
                    ui.label(bold(result.label(), 12.0, if result.failed() { c_perigo() } else { c_sucesso() }));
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
                        ui.label(bold(crate::t3::models::versioned_label(&m.model, ""), tipo::CORPO, c_ink()));
                        let input = ui.label(RichText::new(format!("{} entrada", limits::tokens_short(m.input_tokens))).size(tipo::SECUNDARIO).color(c_muted()));
                        if let Some(details) = &m.details {
                            let count = |n: Option<u64>| n.map(fontes::human_tokens).unwrap_or_else(|| "indisponível".into());
                            input.on_hover_text(format!("Sem leitura de cache {}\nCache lido {}\nCache gravado {}", count(details.uncached), count(details.cache_read), count(details.cache_write)));
                        }
                        ui.label(RichText::new(format!("{} saída", limits::tokens_short(m.output_tokens))).size(tipo::SECUNDARIO).color(c_muted()));
                        ui.label(RichText::new(fontes::money(m.cost_usd)).size(tipo::SECUNDARIO).color(c_muted())).on_hover_text("Preço de tabela que o CLI informa. Na assinatura, o que conta são os limites.");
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
            ui.label(RichText::new(note).size(tipo::SECUNDARIO).color(c_muted()));
        } else {
            limits_card(ui, &windows, now_secs, c_sucesso());
        }
        let codex = self.codex_live.clone().or_else(|| self.fontes.as_ref().and_then(|f| f.subs.codex.clone()));
        if let Some(codex) = codex {
            divider(ui);
            section_title(ui, &format!("ChatGPT / Codex · {}", plan_name(&codex.plan)));
            limits_card(ui, &codex_windows(&codex), now_secs, c_sucesso());
            let source = if codex.live { "da conta, agora" } else { "do último turno gravado" };
            ui.label(RichText::new(format!("lido {source} · {}", codex.at)).size(tipo::META).color(c_muted()));
        }
        // Claude Desktop: o último ponto de `plan-usage-history.json` (só percentuais, gravado pelo próprio app).
        if let Some(fontes) = self.fontes.as_ref() {
            divider(ui);
            section_title(ui, "Claude Desktop");
            match fontes.subs.desktop.clone() {
                Some(desktop) => {
                    let list = desktop_windows(&desktop);
                    limits_card(ui, &list, now_secs, c_sucesso());
                    let when = if desktop.fetched_at.is_empty() { "data desconhecida".to_owned() } else { desktop.fetched_at.clone() };
                    ui.label(RichText::new(format!("última leitura do app · {when}")).size(tipo::META).color(c_muted()))
                        .on_hover_text("O Claude Desktop grava o uso dele de tempos em tempos. Se o app está fechado há horas, o número pode estar velho.");
                }
                None => {
                    ui.label(RichText::new("Sem leitura: o Claude Desktop não gravou uso neste computador.").size(tipo::SECUNDARIO).color(c_muted()));
                }
            }
        }
    }

}

/// As janelas do Claude Desktop com ids próprios (`desktop_*`), para nunca dividir estado com as do Claude Code.
pub(in crate::desktop) fn desktop_windows(desktop: &fontes::Claude) -> Vec<Window> {
    [("five_hour", &desktop.five), ("seven_day", &desktop.week)]
        .into_iter()
        .filter_map(|(id, w)| {
            w.as_ref().map(|w| {
                let (label, minutes) = limits::claude_window(id);
                Window { id: format!("desktop_{id}"), label, used: w.pct, resets_at: None, minutes }
            })
        })
        .collect()
}

/// Passo do "Adicionar conta": nome, forma de pagamento, login.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(in crate::desktop) enum AddStep {
    #[default]
    Name,
    Kind,
    Login,
}

fn add_step_id() -> Id {
    Id::new("conta-adicionar-passo")
}

fn remove_id() -> Id {
    Id::new("conta-remover")
}

impl Desktop {
    /// A lista de contas do Claude, no jeito das listas do T3: uma linha por conta, a ativa com a bolinha cheia,
    /// um clique troca. "Adicionar conta" guia em três passos; remover pede confirmação.
    pub(in crate::desktop) fn accounts_list(&mut self, ui: &mut Ui, selected: &Account) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            section_title(ui, "Contas do Claude");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.ag.adding && outline_button(ui, Some(Icon::Plus), "Adicionar conta", false).clicked() {
                    self.ag.adding = true;
                    self.ag.new_account.clear();
                    ctx.data_mut(|d| d.insert_temp(add_step_id(), AddStep::Name));
                }
            });
        });
        let removing: Option<String> = ctx.data(|d| d.get_temp(remove_id()));
        for account in self.ag.accounts.clone() {
            let status = self.ag.status.get(&account.id).cloned();
            let active = account.id == selected.id;
            let name = contas::display_name(&account);
            let plan = match &status {
                Some(s) if !s.logged_in && s.error.is_empty() => "Sem login".to_owned(),
                Some(s) if s.logged_in => contas::plan_label(s),
                Some(_) => "Não li o estado".to_owned(),
                None if self.ag.loading.contains(&format!("claude:{}", account.id)) => "Lendo…".to_owned(),
                None => String::new(),
            };
            let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            row.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, active, format!("Conta {name}")));
            let hovered = ui.rect_contains_pointer(rect);
            let painter = ui.painter();
            if active || hovered {
                painter.rect_filled(rect, 6, if active { c_card() } else { c_card().gamma_multiply(0.6) });
            }
            let dot = pos2(rect.left() + 16.0, rect.center().y);
            if active {
                painter.circle_filled(dot, 5.0, c_destaque_texto());
                painter.circle_stroke(dot, 8.0, Stroke::new(1.5_f32, c_destaque_texto()));
            } else {
                painter.circle_stroke(dot, 8.0, Stroke::new(1.5_f32, c_muted()));
            }
            painter.text(pos2(rect.left() + 34.0, rect.center().y - 8.0), Align2::LEFT_CENTER, &name, font(14.0, "dm-bold"), c_ink());
            if !plan.is_empty() {
                let color = if plan == "Sem login" { c_perigo() } else { c_muted() };
                painter.text(pos2(rect.left() + 34.0, rect.center().y + 9.0), Align2::LEFT_CENTER, &plan, FontId::proportional(12.0), color);
            }
            if active {
                painter.text(pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, "Em uso", FontId::proportional(12.5), c_destaque_texto());
            }
            let mut acted = false;
            if !active && hovered {
                // Ações da linha, à direita, só no hover (como no T3).
                let mut right = rect.right() - 8.0;
                if !account.is_default() {
                    let r = Rect::from_min_max(pos2(right - 72.0, rect.top() + 7.0), pos2(right, rect.bottom() - 7.0));
                    if ui.put(r, egui::Button::new(RichText::new("Remover").size(tipo::SECUNDARIO)).small()).clicked() {
                        ctx.data_mut(|d| d.insert_temp(remove_id(), account.id.clone()));
                        acted = true;
                    }
                    right -= 78.0;
                }
                ui.painter().text(pos2(right - 4.0, rect.center().y), Align2::RIGHT_CENTER, "Usar esta", FontId::proportional(12.5), c_muted());
            }
            if plan == "Sem login" {
                let r = Rect::from_min_max(pos2(rect.right() - (if active { 130.0 } else { 240.0 }), rect.top() + 7.0), pos2(rect.right() - (if active { 70.0 } else { 172.0 }), rect.bottom() - 7.0));
                if ui.put(r, egui::Button::new(RichText::new("Entrar").size(tipo::SECUNDARIO)).small()).clicked() {
                    acted = true;
                    if let Some(exe) = self.claude_exe() {
                        match contas::open_login(&exe, &account, false) {
                            Ok(()) => self.notice("O login do Claude abriu num console. Depois de entrar, clique em Atualizar agora.", false),
                            Err(e) => self.notice(format!("Não abri o login: {e}"), true),
                        }
                    }
                }
            }
            let tip = match status.as_ref().map(|s| s.email.as_str()).filter(|e| !e.is_empty()) {
                Some(email) => format!("{name} · {email}"),
                None => name.clone(),
            };
            let row = row.on_hover_text(tip);
            if hovered && !active {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if row.clicked() && !acted && !active {
                self.set_account(&ctx, &account.id);
            }
            if removing.as_deref() == Some(account.id.as_str()) {
                ui.horizontal(|ui| {
                    ui.add_space(34.0);
                    ui.label(RichText::new(format!("Remover “{name}” do Rizoma?")).size(tipo::SECUNDARIO).color(c_ink()))
                        .on_hover_text("A pasta de login fica no disco; dá para adicionar de novo depois.");
                    if ui.add(egui::Button::new(bold("Remover", 12.5, crate::tema::texto_legivel(Color32::WHITE, c_perigo()))).fill(c_perigo()).corner_radius(CONTROL_RADIUS)).clicked() {
                        self.remove_account(&ctx, &account.id);
                        ctx.data_mut(|d| d.remove::<String>(remove_id()));
                    }
                    if small_btn(ui, "Cancelar").clicked() {
                        ctx.data_mut(|d| d.remove::<String>(remove_id()));
                    }
                });
            }
        }
        if self.ag.adding {
            self.add_account_steps(ui);
        }
    }

    /// "Adicionar conta" em três passos curtos, num cartão abaixo da lista.
    fn add_account_steps(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let step: AddStep = ctx.data(|d| d.get_temp(add_step_id())).unwrap_or_default();
        let mut cancel = false;
        ui.add_space(4.0);
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let n = match step {
                AddStep::Name => 1,
                AddStep::Kind => 2,
                AddStep::Login => 3,
            };
            ui.label(RichText::new(format!("Nova conta · passo {n} de 3")).size(tipo::SECUNDARIO).color(c_muted()));
            match step {
                AddStep::Name => {
                    ui.label(bold("Como quer chamar esta conta?", tipo::CORPO, c_ink()));
                    let edit = ui.add(egui::TextEdit::singleline(&mut self.ag.new_account).margin(Margin::symmetric(10, 7)).hint_text("ex.: Trabalho").desired_width(f32::INFINITY));
                    if !edit.has_focus() && self.ag.new_account.is_empty() {
                        edit.request_focus();
                    }
                    let ready = !self.ag.new_account.trim().is_empty();
                    ui.horizontal(|ui| {
                        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if ui.add_enabled(ready, egui::Button::new(bold("Continuar", tipo::CORPO, c_sobre_destaque())).fill(c_destaque()).corner_radius(CONTROL_RADIUS)).clicked() || (enter && ready) {
                            ctx.data_mut(|d| d.insert_temp(add_step_id(), AddStep::Kind));
                        }
                        if small_btn(ui, "Cancelar").clicked() {
                            cancel = true;
                        }
                    });
                }
                AddStep::Kind => {
                    ui.label(bold(format!("Como “{}” paga o Claude?", self.ag.new_account.trim()), tipo::CORPO, c_ink()));
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(bold("Assinatura (Pro ou Max)", tipo::CORPO, c_sobre_destaque())).fill(c_destaque()).corner_radius(CONTROL_RADIUS)).clicked() {
                            self.add_account(false);
                            ctx.data_mut(|d| d.insert_temp(add_step_id(), AddStep::Login));
                        }
                        if ui.add(egui::Button::new(bold("Console (API)", tipo::CORPO, c_ink())).fill(c_paper()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS)).on_hover_text("Conta cobrada por uso no Anthropic Console.").clicked() {
                            self.add_account(true);
                            ctx.data_mut(|d| d.insert_temp(add_step_id(), AddStep::Login));
                        }
                        if small_btn(ui, "Voltar").clicked() {
                            ctx.data_mut(|d| d.insert_temp(add_step_id(), AddStep::Name));
                        }
                    });
                }
                AddStep::Login => {
                    ui.label(bold("Entre na sua conta no console que abriu.", tipo::CORPO, c_ink()));
                    ui.label(RichText::new("Quando terminar, volte aqui e clique em Pronto.").size(tipo::SECUNDARIO).color(c_muted()));
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(bold("Pronto", tipo::CORPO, c_sobre_destaque())).fill(c_destaque()).corner_radius(CONTROL_RADIUS)).clicked() {
                            let account = self.account_of(&self.ag.account.clone());
                            self.ag.status.remove(&account.id);
                            self.refresh_claude(&ctx, &account);
                            cancel = true;
                        }
                        if small_btn(ui, "Abrir o login de novo").clicked() {
                            let account = self.account_of(&self.ag.account.clone());
                            if let Some(exe) = self.claude_exe() {
                                let _ = contas::open_login(&exe, &account, false);
                            }
                        }
                    });
                }
            }
        });
        if cancel {
            self.ag.adding = false;
            self.ag.new_account.clear();
            ctx.data_mut(|d| d.remove::<AddStep>(add_step_id()));
        }
    }

    /// Tira a conta da lista (a Padrão nunca sai). Se era a ativa, volta para a Padrão.
    pub(in crate::desktop) fn remove_account(&mut self, ctx: &egui::Context, id: &str) {
        if !contas::remove(&mut self.ag.accounts, id) {
            return;
        }
        self.save_accounts();
        self.ag.status.remove(id);
        // A conversa aberta que usava essa conta cai na Padrão (o `account_of` já faz isso); a escolha global também.
        if self.ag.account == id {
            self.set_account(ctx, "padrao");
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
