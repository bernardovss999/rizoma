//! A fila de mensagens do compositor, com "enviar agora".
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ComposerQueuedMessages.tsx).

use super::*;

#[cfg(test)]
#[path = "../../../tests/regression/compositor-fila-tracejada.rs"]
mod compositor_fila_tracejada;

/// Contorno tracejado de um retângulo de cantos redondos (o `border-dashed` do balão da fila no t3code).
pub(in crate::desktop) fn contorno_tracejado(painter: &egui::Painter, rect: Rect, raio: f32, stroke: Stroke) {
    let pontos = pontos_do_contorno(rect.shrink(0.5), raio);
    painter.extend(egui::Shape::dashed_line(&pontos, stroke, 4.0, 3.0));
}

/// Os pontos do contorno de um retângulo de cantos redondos, em sentido horário, fechando no primeiro.
pub(in crate::desktop) fn pontos_do_contorno(rect: Rect, raio: f32) -> Vec<egui::Pos2> {
    let r = raio.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let cantos = [
        (pos2(rect.right() - r, rect.top() + r), -std::f32::consts::FRAC_PI_2),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), std::f32::consts::FRAC_PI_2),
        (pos2(rect.left() + r, rect.top() + r), std::f32::consts::PI),
    ];
    let mut pontos = Vec::new();
    for (centro, inicio) in cantos {
        for k in 0..=6 {
            let a = inicio + std::f32::consts::FRAC_PI_2 * k as f32 / 6.0;
            pontos.push(centro + vec2(a.cos(), a.sin()) * r);
        }
    }
    pontos.push(pontos[0]);
    pontos
}

/// A edição aberta de uma mensagem da fila. A mensagem é reconhecida por ela mesma, não pela posição: a fila anda
/// (envio, orientação devolvida, automação cancelada) com a edição aberta.
pub(in crate::desktop) struct EdicaoDaFila {
    posicao: usize,
    original: crate::threads::Queued,
    rascunho: String,
}

impl Desktop {
    /// Abre a edição da mensagem que está em `posicao` na fila da thread `index`.
    fn abrir_edicao_da_fila(&mut self, index: usize, posicao: usize) {
        let thread = &self.threads[index];
        let Some(original) = thread.queue.get(posicao).cloned() else { return };
        let rascunho = original.text.clone();
        self.ag.queue_edits.insert(thread.id.clone(), EdicaoDaFila { posicao, original, rascunho });
    }

    /// `thread.editQueuedMessage`: abre a edição da última mensagem no próprio balão da fila, com o foco nela. O
    /// rascunho do compositor e os anexos da mensagem ficam como estão; com uma edição já aberta, nada muda (T3
    /// `editLatest`).
    pub(in crate::desktop) fn editar_ultima_da_fila(&mut self, ctx: &egui::Context, index: usize) {
        if self.conferir_edicao_da_fila(index).is_some() {
            return;
        }
        let Some(ultima) = self.threads[index].queue.len().checked_sub(1) else { return };
        self.abrir_edicao_da_fila(index, ultima);
        ctx.memory_mut(|m| m.request_focus(campo_da_edicao(&self.threads[index].id)));
    }

    /// `thread.steerQueuedMessage`: a próxima da fila orienta o turno em andamento sem passar pelo compositor (T3
    /// `steerNext`). A mensagem só sai da fila se a orientação for enviada; senão fica lá, com aviso.
    pub(in crate::desktop) fn orientar_com_a_fila(&mut self, index: usize) {
        // Com uma edição aberta na fila, os atalhos de fila não mexem nela.
        if self.conferir_edicao_da_fila(index).is_some() {
            self.notice("Salve ou cancele a edição da fila antes de orientar.", true);
            return;
        }
        let thread = &self.threads[index];
        let Some(posicao) = thread.indice_da_proxima_da_fila() else { return };
        let item = &thread.queue[posicao];
        let impedimento = if !item.contexts.is_empty() || !item.images.is_empty() {
            Some("A orientação só leva texto: a mensagem com anexos continua na fila.")
        } else if !item.scheduled_task.is_empty() {
            Some("A tarefa agendada precisa de um turno próprio e continua na fila.")
        } else if thread.messages.last().is_some_and(|m| m.pending_orientation.is_some()) {
            // Uma por vez: a segunda tomaria o lugar da pendente, e uma recusa perderia a primeira.
            Some("A orientação anterior ainda não foi confirmada: a mensagem continua na fila.")
        } else {
            None
        };
        if let Some(aviso) = impedimento {
            self.notice(aviso, true);
            return;
        }
        let text = item.text.trim().to_owned();
        match self.orientar_turno(index, text) {
            Ok(()) => {
                self.threads[index].queue.remove(posicao);
                self.save_threads();
            }
            Err(error) => self.notice(format!("{error} A mensagem continua na fila."), true),
        }
    }

    /// Onde está agora a mensagem em edição na thread `index`. Se ela saiu da fila, a edição termina: o texto alterado
    /// vai para o compositor vazio da conversa aberta e, sem lugar para ele, é descartado com aviso (T3
    /// `recoverQueuedMessageEdit`).
    pub(in crate::desktop) fn conferir_edicao_da_fila(&mut self, index: usize) -> Option<usize> {
        let thread = &self.threads[index];
        let edicao = self.ag.queue_edits.get_mut(&thread.id)?;
        let achada = if thread.queue.get(edicao.posicao) == Some(&edicao.original) {
            Some(edicao.posicao)
        } else {
            thread.queue.iter().position(|item| *item == edicao.original)
        };
        if let Some(posicao) = achada {
            edicao.posicao = posicao;
            return achada;
        }
        let id = thread.id.clone();
        let edicao = self.ag.queue_edits.remove(&id)?;
        if !edicao.rascunho.trim().is_empty() && edicao.rascunho != edicao.original.text {
            if self.current.as_deref() == Some(id.as_str()) && self.composer.trim().is_empty() {
                self.composer = edicao.rascunho;
                self.notice("A mensagem saiu da fila. O texto que você editava foi para o compositor.", false);
            } else {
                self.notice("A mensagem saiu da fila e a edição não salva foi descartada.", true);
            }
        }
        None
    }

    /// Edita a fila sem usar o compositor nem disparar um turno.
    pub(in crate::desktop) fn queue_ui(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let editing = self.conferir_edicao_da_fila(index).is_some();
        // O turno acabou durante uma edição cuja mensagem já saiu da fila: a fila volta a andar.
        if !editing && self.ag.queue_ready.remove(&id) {
            self.drain_queue(ui.ctx(), &id);
        }
        let thread = &self.threads[index];
        if thread.queue.is_empty() {
            return;
        }
        let running = self.runs.contains_key(&id);
        let mut action = None;
        for (i, queued) in thread.queue.iter().enumerate() {
            let edit = self.ag.queue_edits.get_mut(&id).filter(|edicao| edicao.posicao == i);
            // `QueuedMessage` do t3code: balão sem preenchimento, borda tracejada (`border-muted-foreground/40`), raio de
            // 16, folga de 12 × 8 e texto cinza; em edição a borda sobe para a cor de destaque.
            let editando_esta = edit.is_some();
            let balao = Frame::new().corner_radius(raio::BOLHA).inner_margin(Margin::symmetric(espaco::M as i8, espaco::S as i8)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if let Some(EdicaoDaFila { rascunho: draft, .. }) = edit {
                    ui.add(egui::TextEdit::multiline(draft).id(campo_da_edicao(&id)).desired_width(f32::INFINITY).desired_rows(2));
                    // T3 #40945: editando, os anexos da mensagem continuam à vista (e continuam nela ao salvar).
                    let anexos = rotulos_dos_anexos(queued);
                    if !anexos.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for rotulo in &anexos {
                                ui.label(RichText::new(rotulo).size(tipo::META).color(c_muted())).on_hover_text("Anexo da mensagem na fila");
                            }
                        });
                    }
                    let valid = !draft.trim().is_empty() || !queued.contexts.is_empty() || !queued.images.is_empty();
                    ui.horizontal(|ui| {
                        if ui.add_enabled(valid, egui::Button::new("Salvar edição")).clicked() {
                            action = Some(QueueAction::SaveEdit);
                        }
                        if small_btn(ui, "Cancelar").clicked() {
                            action = Some(QueueAction::CancelEdit);
                        }
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Na fila {}", i + 1)).size(tipo::META).color(c_muted()));
                    ui.label(RichText::new(crate::t3::selecao::ROTULO_PENDENTE).size(tipo::META).color(c_muted()));
                    // ENCAIXE integração: automação usa o rótulo da tarefa; o resto, a prévia com links de arquivo em texto.
                    let text = if queued.scheduled_task.is_empty() {
                        let previa = crate::contratos::tokens_compositor::composer_file_links_to_plain_text(&queued.text);
                        previa.lines().next().unwrap_or_default().to_owned()
                    } else {
                        super::agenda_view::rotulo_da_fila(&self.agenda, queued)
                    };
                    ui.add(egui::Label::new(RichText::new(text).size(tipo::CORPO).color(c_muted())).truncate()).on_hover_text(&queued.text);
                });
            });
            let cor = if editando_esta { c_foco() } else { c_muted().gamma_multiply(0.4) };
            contorno_tracejado(ui.painter(), balao.response.rect, raio::BOLHA as f32, Stroke::new(1.0_f32, cor));
            if !editando_esta {
                // Ações embaixo e à direita, fantasmas de 24 px (`Button size="xs" variant="ghost-muted"`).
                ui.add_space(espaco::XS);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::XXS;
                    ui.add_enabled_ui(!editing, |ui| {
                        if !queued.scheduled_task.is_empty() && super::t3::ghost_button(ui, Icon::Calendar, "Abrir automação").clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("abrir-automacao"), queued.scheduled_task.clone())); // ENCAIXE automacoes
                        }
                        if super::t3::ghost_button(ui, Icon::Close, "Tirar").clicked() {
                            action = Some(QueueAction::Remove(i));
                        }
                        if super::t3::ghost_button(ui, Icon::Pencil, "Editar").clicked() {
                            action = Some(QueueAction::Edit(i));
                        }
                        if i == 0 {
                            let label = if running { "Enviar agora" } else { "Retomar fila" };
                            let hint = if running { "Interrompe o turno atual e envia esta mensagem." } else { "Envia a primeira mensagem que está na fila." };
                            if super::t3::ghost_button(ui, Icon::ArrowUp, label).on_hover_text(hint).clicked() {
                                action = Some(QueueAction::Send);
                            }
                        }
                    });
                });
            }
            ui.add_space(espaco::XS);
        }
        let Some(action) = action else { return };
        match action {
            QueueAction::Edit(i) => self.abrir_edicao_da_fila(index, i),
            QueueAction::SaveEdit | QueueAction::CancelEdit => {
                let posicao = self.conferir_edicao_da_fila(index);
                if let (Some(edicao), Some(i)) = (self.ag.queue_edits.remove(&id), posicao)
                    && matches!(action, QueueAction::SaveEdit)
                {
                    let text = edicao.rascunho.trim();
                    self.threads[index].queue[i].text = if text.is_empty() { "Leia os anexos.".into() } else { text.into() };
                    self.save_threads();
                }
                if self.ag.queue_ready.remove(&id) {
                    self.drain_queue(ui.ctx(), &id);
                }
            }
            QueueAction::Remove(i) => {
                self.threads[index].queue.remove(i);
                self.save_threads();
            }
            QueueAction::Send => {
                if let Some(run) = self.runs.get_mut(&id) {
                    run.restart_queue = true;
                    let is_cli = run.session.is_some();
                    self.stop_run(index);
                    if is_cli { return; }
                } else if self.cb.bg.abrindo.contains_key(&id) {
                    self.stop_run(index);
                }
                self.drain_queue(ui.ctx(), &id);
            }
        }
    }

    /// Envia a próxima mensagem após sucesso ou após uma retomada explícita.
    pub(in crate::desktop) fn drain_queue(&mut self, ctx: &egui::Context, id: &str) {
        let Some(index) = self.threads.iter().position(|t| t.id == id) else { return };
        if self.threads[index].queue.is_empty() || self.runs.contains_key(id) || self.cb.bg.abrindo.contains_key(id) {
            return;
        }
        // Se o turno terminar enquanto há uma edição, espera pelo salvar ou cancelar.
        if self.conferir_edicao_da_fila(index).is_some() {
            self.ag.queue_ready.insert(id.to_owned());
            return;
        }
        let Some(next) = self.threads[index].take_next_queued() else { return };
        let tarefa = next.scheduled_task.clone();
        self.preparar_tarefa_da_fila(index, &tarefa);
        self.dispatch_turn(ctx, index, next.text, next.contexts, next.images);
        self.marcar_mensagem_da_tarefa(index, &tarefa);
    }
}

/// O campo em que a mensagem da fila é editada.
fn campo_da_edicao(thread: &str) -> egui::Id {
    egui::Id::new(("fila-edicao", thread))
}

/// Rótulos dos anexos de uma mensagem na fila: contextos pelo título e imagens pelo nome do arquivo.
pub(crate) fn rotulos_dos_anexos(queued: &crate::threads::Queued) -> Vec<String> {
    let contextos = queued.contexts.iter().map(|c| c.title.clone());
    let imagens = queued.images.iter().map(|i| std::path::Path::new(i).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| i.clone()));
    contextos.chain(imagens).collect()
}
