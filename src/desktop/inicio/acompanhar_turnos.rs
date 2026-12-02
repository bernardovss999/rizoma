//! O acompanhamento das execuções em andamento (eventos dos CLIs e dos bots chegando na conversa).

use super::*;

impl Desktop {
    /// Lê os eventos de cada conversa em andamento e atualiza a última mensagem da thread.
    pub(in crate::desktop) fn poll_runs(&mut self, ctx: &egui::Context, now: f64) {
        let mut finished = Vec::new();
        let mut changed = false;
        let mut save_now = false;
        let ids: Vec<String> = self.runs.keys().cloned().collect();
        self.t3.estado.esquecer_paradas_sem_run(&ids.iter().cloned().collect());
        for id in ids {
            let Some(index) = self.thread_index(&id) else {
                self.runs.remove(&id);
                continue;
            };
            let Some(run) = self.runs.get(&id) else { continue };
            if let Some(session) = &run.session {
                session.heartbeat();
            }
            let receiver = match &run.session {
                Some(session) => &session.events,
                None => &run.events,
            };
            let events = crate::sessions::drain_events(receiver);
            if events.is_empty() {
                continue;
            }
            changed = true;
            let started = self.runs.get(&id).map(|r| r.started).unwrap_or(now);
            let account = self.threads[index].account.clone();
            let mut rate: Vec<(String, f64, i64)> = Vec::new();
            let thread = &mut self.threads[index];
            let is_bot = matches!(thread.target, Target::Bot { .. });
            for event in events {
                let Some(message) = thread.messages.last_mut().filter(|m| m.role == Role::Agent) else {
                    break;
                };
                // O aviso do CLI é um passo como os outros (mesma lista e mesma atividade), sem repetir.
                let event = match event {
                    Event::Notice(text) => {
                        let text = text.trim().to_owned();
                        if text.is_empty() || message.tools.iter().any(|t| t.ends_with(&text)) {
                            continue;
                        }
                        Event::Tool { name: "aviso".into(), detail: text, output: String::new(), truncated: false }
                    }
                    outro => outro,
                };
                match event {
                    Event::Started { session_id } => {
                        crate::t3::paridade_b::sugestao_pedido::esquecer(&id); // ENCAIXE paridade-b: turno novo
                        if !is_bot && !session_id.is_empty() {
                            thread.session = Some(session_id);
                            save_now = true;
                        }
                    }
                    Event::FirstText(ms) => message.first_text_ms = Some(ms),
                    Event::ToolFailure => {
                        message.tool_failures += 1;
                        crate::t3::atividade_blocos::marcar_falha(&mut message.atividade);
                    }
                    Event::Verified(result) => message.verification = Some(result),
                    Event::TurnDiff(diff) => {
                        let count = crate::t3::diff::total(&crate::t3::diff::parse_unified(&diff));
                        thread.adds = count.additions;
                        thread.dels = count.deletions;
                        message.diff = diff;
                    }
                    Event::SteerAccepted(text) => {
                        message.pending_orientation = None;
                        message.orientations.push(text);
                        save_now = true;
                    }
                    Event::SteerRejected(_) => {
                        if let Some(text) = message.pending_orientation.take() {
                            thread.queue.insert(0, threads::Queued { text, ..Default::default() });
                            save_now = true;
                        }
                        if let Some(run) = self.runs.get_mut(&id) {
                            run.pause_queue = true;
                        }
                    }
                    Event::Verifying => {
                        if let Some(run) = self.runs.get_mut(&id) { run.verifying = true; }
                    }
                    Event::Notice(_) | Event::Wake => {}
                    Event::PromptSuggestion(texto) => crate::t3::paridade_b::sugestao_pedido::guardar(&id, &texto, thread.messages.len()), // ENCAIXE paridade-b
                    Event::Text(text) => {
                        if is_bot && message.first_text_ms.is_none() && !text.trim().is_empty() {
                            message.first_text_ms = Some(((now - started).max(0.0) * 1000.0).round() as u64);
                        }
                        if !text.trim().is_empty() {
                            crate::t3::resposta_saindo::marcar(ctx, &id, true);
                        }
                        message.text.push_str(&text);
                    }
                    Event::Tool { name, detail, output, truncated } => {
                        crate::t3::resposta_saindo::marcar(ctx, &id, false);
                        if crate::t3::atividade_blocos::eh_plano(&name) {
                            let texto = if output.is_empty() { detail.clone() } else { output.clone() };
                            if !texto.trim().is_empty() {
                                message.plano = texto;
                            }
                        }
                        crate::t3::atividade_blocos::notar_ferramenta_compactacao(&mut message.compactacao, &name, &detail);
                        if message.compactacao.is_none() && !output.is_empty() {
                            crate::t3::atividade_blocos::notar_ferramenta_compactacao(&mut message.compactacao, &name, &output);
                        }
                        let antes = message.atividade.len();
                        crate::t3::atividade_blocos::registrar(&mut message.atividade, &name, &detail, &output, truncated);
                        let fundiu = message.atividade.len() == antes;
                        if !crate::t3::atividade_blocos::so_saida(&name, &detail) && !fundiu {
                            let line = if detail.is_empty() { name } else { format!("{name} · {detail}") };
                            message.tools.push(line);
                        }
                    }
                    event @ (Event::Subagent { .. } | Event::SubagentStep { .. } | Event::SubagentDone { .. }) => {
                        crate::t3::resposta_saindo::marcar(ctx, &id, false);
                        crate::t3::subagentes::apply(&mut message.subagents, &event, threads::now_ms());
                    }
                    Event::FileChange { path } => {
                        if !message.files.contains(&path) {
                            message.files.push(path);
                        }
                    }
                    Event::Usage { input_tokens, output_tokens, cost_usd, details } => {
                        let mut usage = format!(
                            "{} de entrada · {} de saída",
                            fontes::human_tokens(input_tokens),
                            fontes::human_tokens(output_tokens)
                        );
                        if let Some(cost) = cost_usd {
                            usage.push_str(&format!(" · {}", fontes::money(cost)));
                        }
                        message.usage = usage;
                        message.usage_details = details;
                    }
                    Event::Done { ok, summary } => {
                        if !ok && message.run_errors == 0 && summary != crate::sessions::CANCELLED
                            && !message.verification.as_ref().is_some_and(|v| v.failed())
                        {
                            message.run_errors += 1;
                        }
                        if message.ok != Some(false) {
                            message.ok = Some(ok);
                        }
                        message.secs = (now - started).max(0.0) as f32;
                        message.finished_ms = threads::now_ms();
                        crate::t3::subagentes::apply(&mut message.subagents, &Event::Done { ok, summary: String::new() }, message.finished_ms);
                        if let Some(text) = message.pending_orientation.take() {
                            thread.queue.insert(0, threads::Queued { text, ..Default::default() });
                        }
                        if !summary.trim().is_empty() && (message.text.trim().is_empty() || !ok) {
                            if !message.text.is_empty() {
                                message.text.push_str("\n\n");
                            }
                            message.text.push_str(summary.trim());
                        }
                        finished.push((id.clone(), message.ok == Some(true)));
                        save_now = true;
                    }
                    Event::Error(error) => {
                        message.ok = Some(false);
                        message.run_errors += 1;
                        if !message.text.is_empty() {
                            message.text.push_str("\n\n");
                        }
                        message.text.push_str(&format!("Erro: {error}"));
                    }
                    Event::Thinking(text) => message.thinking.push_str(&text),
                    Event::Todo(list) => message.todos = list,
                    Event::Question(list) => message.questions = list,
                    Event::Context { model, used } => {
                        if let Some(c) = crate::t3::atividade_blocos::compactou(message.context_used, used) {
                            message.compactacao = Some(c);
                        }
                        message.context_used = used;
                        if !model.is_empty() {
                            message.model = model;
                        }
                    }
                    Event::Models(list) => {
                        // A janela de contexto do modelo que respondeu (o `modelUsage` do fim do turno).
                        if let Some(main) = list.iter().find(|m| m.model == message.model).or_else(|| list.iter().max_by(|a, b| a.cost_usd.total_cmp(&b.cost_usd))) {
                            message.context_window = main.context_window;
                            if message.model.is_empty() {
                                message.model = main.model.clone();
                            }
                        }
                        message.models = list;
                    }
                    Event::RateLimit { window, pct, resets_at } => rate.push((window, pct, resets_at)),
                }
            }
            thread.updated = crate::local::now_stamp();
            for (window, pct, resets_at) in rate {
                self.apply_rate_limit(&account, &window, pct, resets_at, now);
            }
        }
        if changed {
            self.threads_dirty_at.get_or_insert(now);
            ctx.request_repaint();
        }
        for (id, succeeded) in finished {
            self.ao_fim_do_turno(&id);
            let run = self.runs.remove(&id);
            let restart_queue = run.as_ref().is_some_and(|run| run.restart_queue);
            let pause_queue = run.is_some_and(|run| run.pause_queue);
            if let Some(index) = self.thread_index(&id) {
                let titulo = self.threads[index].title.clone();
                let destino = self.threads[index].target.label().to_string();
                self.registrar_atividade(succeeded, &titulo, &destino);
                let falha_real = self.threads[index].messages.last().is_some_and(|m| m.run_errors > 0);
                if succeeded {
                    self.avisar(ctx, crate::avisos::Tipo::Terminou, &titulo);
                } else if falha_real {
                    self.avisar(ctx, crate::avisos::Tipo::Falhou, &titulo);
                }
                if self.current.as_deref() != Some(id.as_str()) {
                    self.notice(format!("“{}” terminou.", self.threads[index].title), false);
                }
            }
            self.sent_at = Some(now);
            // Chat de várias IAs: a resposta que acabou de sair vai para a próxima IA (ou a cadeia termina).
            if self.t3.cadeias.contains_key(&id) {
                self.avancar_cadeia(ctx, &id, succeeded);
            }
            // Autocorreção: a verificação reprovou a entrega; o agente recebe o motivo uma vez, na mesma sessão.
            if !succeeded
                && std::env::var_os("RIZOMA_SEM_AUTOCORRECAO").is_none()
                && let Some(index) = self.thread_index(&id)
                && let Some(detail) = threads::autofix_due(&self.threads[index])
            {
                self.threads[index].messages.push(Message {
                    role: Role::Note,
                    text: "A verificação reprovou a entrega. O Rizoma pediu uma correção automática (uma tentativa).".into(),
                    at: crate::local::now_stamp(),
                    ok: Some(true),
                    ..Default::default()
                });
                self.dispatch_turn(ctx, index, crate::sessions::autofix_prompt(&detail), Vec::new(), Vec::new());
                if let Some(message) = self.threads[index].messages.last_mut() {
                    message.auto_fix = true;
                }
                continue;
            }
            if (succeeded && !pause_queue) || restart_queue {
                self.drain_queue(ctx, &id);
            }
        }
        // Agrupa os deltas de streaming, garantindo a gravação imediata do ID da sessão e do resultado.
        if let Some(dirty_at) = self.threads_dirty_at {
            let left = (1.0 - (now - dirty_at)).max(0.0);
            if save_now || left == 0.0 {
                self.save_threads();
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(left));
            }
        }
        if !self.runs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}
