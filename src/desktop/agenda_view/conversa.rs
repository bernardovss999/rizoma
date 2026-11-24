//! As automações dentro da conversa:
//! - a seção "Automações" dos detalhes da conversa (`ThreadAutomationsPanel`): as tarefas ligadas à conversa, cada
//!   uma com o ponto do estado, título e agenda (com a dica completa), Editar, Executar agora e o interruptor; some
//!   quando não há nenhuma. O Rizoma não tem o cartão de detalhes do T3: a seção abre de um botão no cabeçalho;
//! - a mensagem de automação dobrada na linha do tempo (`AutomationMessageRow`): "Automação" com o título da tarefa,
//!   o corpo só ao abrir (ou com a busca ativa) e "Abrir automação";
//! - o rótulo "Automação" do pedido na fila (`QueuedRunsControl`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/chat/ThreadAutomationsPanel.tsx`, `TimelineUserMessageRow.tsx` e `QueuedRunsControl.tsx`.

use super::*;
use crate::automacoes::rotulos;

/// Altura máxima da lista do painel (`max-h-[13.5rem]`): com muitas automações, ela rola por dentro.
pub(in crate::desktop) const ALTURA_LISTA: f32 = 216.0;

/// A hora (HH:MM) de um carimbo RFC 3339.
fn hora_do_carimbo(stamp: &str) -> &str {
    stamp.get(11..16).unwrap_or("")
}

/// A cor do ponto de estado (`STATUS_DOT_CLASS`).
fn cor_do_ponto(estado: agenda::Estado) -> Color32 {
    match estado {
        agenda::Estado::Never => c_muted().gamma_multiply(0.4),
        agenda::Estado::Running => crate::tema::c_link(),
        agenda::Estado::Succeeded => crate::tema::c_add_fg(),
        agenda::Estado::Failed => c_perigo(),
    }
}

impl Desktop {
    /// As tarefas ligadas a uma conversa, na ordem da lista, e o erro de leitura do arquivo, se houver.
    pub(in crate::desktop) fn tarefas_da_conversa(&mut self, conversa: &str) -> (Vec<Agendado>, Option<String>) {
        let Some(path) = self.agenda_path() else { return (Vec::new(), None) };
        let mut list = self.agenda.list(&path);
        agenda::sort_for_list(&mut list);
        let erro = self.agenda.erro_leitura.clone();
        (list.into_iter().filter(|a| a.bound_thread() == Some(conversa)).collect(), erro)
    }

    /// Abre a página "Tarefas agendadas" dos Ajustes (`/settings/scheduled-tasks`), com o editor da tarefa, se dada.
    pub(in crate::desktop) fn abrir_tarefas_agendadas(&mut self, ctx: &egui::Context, tarefa: Option<&str>) {
        self.page = Page::Settings;
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("ajustes-pagina"), "tarefas".to_owned());
            d.insert_temp(egui::Id::new("ajustes-busca"), String::new());
        });
        if let Some(id) = tarefa {
            match self.agenda_path().map(|p| agenda::load(&p)).and_then(|l| l.into_iter().find(|a| a.id == id)) {
                // Um editor que a pessoa já abriu ganha: o link não troca o rascunho dela.
                Some(item) if self.agenda.form.is_none() => self.agenda.form = Some(Form::from_item(item, true)),
                Some(_) => {}
                None => self.notice("Tarefa indisponível: ela foi apagada ou pertence a outro projeto.", true),
            }
        }
    }

    /// O botão "Automações" do cabeçalho da conversa: só aparece com tarefas ligadas; abre a seção.
    pub(in crate::desktop) fn botao_automacoes_da_conversa(&mut self, ui: &mut Ui, conversa: &str) {
        // O item "Automações" dos detalhes pode ser escondido em Ajustes (visível por padrão, como no T3).
        if !self.t3.padroes.as_ref().is_none_or(|p| p.extras.detalhes_automacoes) {
            return;
        }
        let (tarefas, erro) = self.tarefas_da_conversa(conversa);
        if tarefas.is_empty() && erro.is_none() {
            return;
        }
        let botao =botao_icone(ui, Icon::Calendar, true);
        let botao = labeled(botao, "Automações da conversa").on_hover_text(format!("Automações ({})", tarefas.len()));
        egui::Popup::menu(&botao).align(egui::RectAlign::BOTTOM_END).gap(6.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(340.0);
            self.secao_automacoes(ui, conversa);
        });
    }

    /// A seção "Automações" (`ThreadAutomationsPanel`).
    pub(in crate::desktop) fn secao_automacoes(&mut self, ui: &mut Ui, conversa: &str) {
        let (tarefas, erro) = self.tarefas_da_conversa(conversa);
        if tarefas.is_empty() && erro.is_none() {
            return;
        }
        let ctx = ui.ctx().clone();
        let now = now_ms();
        let offset = crate::automacoes::fuso::offset_at(now);
        let formato = self.padroes().extras.formato_hora.clone();
        ui.horizontal(|ui| {
            ui.label(bold("Automações", tipo::SECUNDARIO, c_muted()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = botao_icone(ui, Icon::Gear, true);
                if labeled(b, "Gerenciar tarefas agendadas").on_hover_text("Gerenciar tarefas agendadas").clicked() {
                    self.abrir_tarefas_agendadas(&ctx, None);
                }
            });
        });
        let mut acao: Option<(u8, Agendado, bool)> = None;
        egui::ScrollArea::vertical().id_salt(("automacoes-da-conversa", conversa)).max_height(ALTURA_LISTA).auto_shrink([false, true]).show(ui, |ui| {
            for a in &tarefas {
                let ocupada = self.agenda.busy.is_some();
                ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    let (icone, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    super::super::icones::icon(ui.painter(), icone.shrink(1.0), Icon::Calendar, c_muted());
                    ui.painter().circle_filled(pos2(icone.right() + 1.0, icone.top() - 1.0), 2.5, cor_do_ponto(a.last_status));
                    let linha = rotulos::linha_painel(a, a.next_run_no_fuso(now, &crate::automacoes::fuso::offset_at), now, &formato, offset);
                    let largura = (ui.available_width() - 3.0 * 26.0 - 30.0).max(80.0);
                    let texto = ui.allocate_ui_with_layout(vec2(largura, 32.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(largura);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(RichText::new(a.title()).size(tipo::SECUNDARIO).color(c_ink())).truncate());
                        ui.add(egui::Label::new(RichText::new(&linha).size(tipo::META).color(c_muted())).truncate());
                    });
                    // A dica mostra o título e a agenda inteiros.
                    texto.response.on_hover_ui(|ui| {
                        ui.label(bold(a.title(), tipo::SECUNDARIO, c_ink()));
                        ui.label(RichText::new(&linha).size(tipo::META).color(c_muted()));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut on = a.enabled;
                        let rotulo = if a.enabled { format!("Pausar {}", a.title()) } else { format!("Retomar {}", a.title()) };
                        ui.add_enabled_ui(!ocupada, |ui| {
                            if super::super::ajustes::chave(ui, &mut on, &rotulo).changed() {
                                acao = Some((0, a.clone(), on));
                            }
                        });
                        let pode_rodar = !ocupada && a.last_status != agenda::Estado::Running;
                        let rodar = botao_icone(ui, Icon::Play, pode_rodar);
                        if labeled(rodar, &format!("Executar {} agora", a.title())).on_hover_text("Executar agora").clicked() && pode_rodar {
                            acao = Some((1, a.clone(), false));
                        }
                        let editar = botao_icone(ui, Icon::Pencil, true);
                        if labeled(editar, &format!("Editar {}", a.title())).on_hover_text("Editar automação").clicked() {
                            acao = Some((2, a.clone(), false));
                        }
                    });
                });
            }
        });
        // Por último, como no T3: o cartão trata uma seção cujo último filho está vazio como vazia.
        if let Some(e) = erro {
            ui.label(RichText::new(format!("Não consegui carregar as automações: {e}")).size(tipo::META).color(c_perigo()));
        }
        match acao {
            Some((0, a, on)) => {
                self.agenda.busy = Some(a.id.clone());
                self.ligar_tarefa(&ctx, &a.id, on);
                self.agenda.busy = None;
            }
            Some((1, a, _)) => {
                self.agenda.busy = Some(a.id.clone());
                self.executar_tarefa_agora(&ctx, a);
                self.agenda.busy = None;
            }
            Some((_, a, _)) => {
                if self.agenda.form.is_none() {
                    self.agenda.form = Some(Form::from_item(a, true));
                }
            }
            None => {}
        }
    }

    /// O título da tarefa que mandou a mensagem (`useScheduledTaskTitle`), se ela ainda existe.
    pub(in crate::desktop) fn titulo_da_tarefa(&mut self, tarefa: &str) -> Option<String> {
        let path = self.agenda_path()?;
        self.agenda.list(&path).into_iter().find(|a| a.id == tarefa).map(|a| a.title())
    }

    /// A mensagem de uma automação na linha do tempo, dobrada (`AutomationMessageRow`): o prompt é um roteiro longo
    /// e repetido, então só o título aparece até a pessoa abrir. A busca na conversa abre o corpo.
    pub(in crate::desktop) fn mensagem_de_automacao(&mut self, ui: &mut Ui, message: &crate::threads::Message, lane: f32, key: &str, thread_id: &str, editable: Option<usize>) {
        let id = egui::Id::new(("automacao-aberta", key));
        let mut aberta: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
        let busca = self.t3.busca.0;
        let texto = crate::t3::selecao::texto_da_bolha(&message.text);
        let resumo = self.titulo_da_tarefa(&message.scheduled_task).unwrap_or_else(|| texto.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_owned());
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let r = raio::BOLHA;
            Frame::new().fill(crate::tema::c_bubble()).corner_radius(egui::CornerRadius { nw: r, ne: r, sw: r, se: raio::LINHA }).inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
                let largura = lane * 0.8 - 28.0;
                if aberta || busca {
                    ui.set_width(largura);
                } else {
                    ui.set_max_width(largura);
                }
                // O cabeçalho dobrável (`FoldedMessageHeader`): um botão só, com ícone, "Automação", o resumo e a seta.
                let rotulo = galley_de(ui, "Automação", font(tipo::SECUNDARIO, "dm-bold"), c_muted());
                let largura_max = (ui.available_width()).max(120.0);
                let resumo_curto = super::super::agentico::fit_text(ui, &resumo, FontId::proportional(tipo::SECUNDARIO), (largura_max - rotulo.size().x - 60.0).max(40.0));
                let texto_resumo = galley_de(ui, &resumo_curto, FontId::proportional(tipo::SECUNDARIO), c_ink());
                let largura = (14.0 + 6.0 + rotulo.size().x + 6.0 + texto_resumo.size().x + 6.0 + 14.0).min(largura_max);
                let (rect, clique) = ui.allocate_exact_size(vec2(if aberta || busca { largura_max } else { largura }, 22.0), Sense::click());
                let mut x = rect.left();
                super::super::icones::icon(ui.painter(), Rect::from_min_size(pos2(x, rect.center().y - 7.0), Vec2::splat(14.0)), Icon::Calendar, c_muted());
                x += 20.0;
                ui.painter().galley(pos2(x, rect.center().y - rotulo.size().y / 2.0), rotulo.clone(), c_muted());
                x += rotulo.size().x + 6.0;
                ui.painter().galley(pos2(x, rect.center().y - texto_resumo.size().y / 2.0), texto_resumo.clone(), c_ink());
                x += texto_resumo.size().x + 6.0;
                super::super::icones::icon(ui.painter(), Rect::from_min_size(pos2(x, rect.center().y - 7.0), Vec2::splat(14.0)), if aberta { Icon::ChevronDown } else { Icon::ChevronRight }, c_muted());
                let clique = labeled(clique, &format!("Automação {resumo}"));
                // Uma conversa pode ser desenhada duas vezes no quadro (medida e desenho): só a primeira alterna.
                let quadro = ui.ctx().cumulative_frame_nr();
                if clique.clicked() && ui.data(|d| d.get_temp::<u64>(id.with("quadro"))) != Some(quadro) {
                    ui.data_mut(|d| d.insert_temp(id.with("quadro"), quadro));
                    aberta = !aberta;
                }
                if aberta || busca {
                    ui.add_space(espaco::XS);
                    // Com a busca ativa, o corpo fica inteiro à mostra (sem rolagem) para o achado aparecer.
                    egui::ScrollArea::vertical().id_salt(id.with("corpo")).max_height(if busca { f32::INFINITY } else { 384.0 }).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&texto).size(tipo::LEITURA).color(c_ink())).wrap().selectable(true));
                    });
                }
            });
        });
        if aberta {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = espaco::XS;
                    ui.add_space(espaco::XS);
                    ui.label(RichText::new(hora_do_carimbo(&message.at)).size(tipo::META).color(c_muted()));
                    if super::super::t3::ghost_button_rotulado(ui, Icon::Copy, "Copiar", "Copiar este pedido").clicked() {
                        ui.ctx().copy_text(texto.clone());
                        self.notice("Pedido copiado.", false);
                    }
                    if let Some(at) = editable
                        && super::super::t3::ghost_button_rotulado(ui, Icon::Branch, "Voltar até aqui", "Voltar a conversa até esta mensagem").clicked()
                    {
                        self.pedir_volta(thread_id, at);
                    }
                    if !message.scheduled_task.is_empty()
                        && ui.add(egui::Label::new(RichText::new("Abrir automação").size(tipo::META).color(c_muted()).underline()).sense(Sense::click())).clicked()
                    {
                        let tarefa = message.scheduled_task.clone();
                        self.abrir_tarefas_agendadas(&ui.ctx().clone(), Some(&tarefa));
                    }
                });
            });
        }
        ui.data_mut(|d| d.insert_temp(id, aberta));
    }

    /// A seta para cima/baixo no compositor (`composerPromptHistory`): com o compositor vazio (ou com o texto que a
    /// própria seta trouxe), anda pelas mensagens que a pessoa digitou nesta conversa; automações ficam de fora.
    pub(in crate::desktop) fn historico_do_compositor(&mut self, ui: &mut Ui, current: Option<usize>) {
        let Some(index) = current.filter(|i| *i < self.threads.len()) else { return };
        let campo = egui::Id::new(super::super::agentico::COMPOSER_ID);
        if !self.ag.menu.is_empty() || !ui.memory(|m| m.has_focus(campo)) {
            return;
        }
        let (cima, baixo) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp) && i.modifiers.is_none(), i.key_pressed(egui::Key::ArrowDown) && i.modifiers.is_none()));
        // Num texto de várias linhas, as setas andam entre as linhas.
        if !(cima || baixo) || self.composer.contains('\n') {
            return;
        }
        let thread = &self.threads[index];
        let mensagens: Vec<crate::contratos::mensagem_usuario::MensagemUsuario> = thread
            .messages
            .iter()
            .enumerate()
            .map(|(i, m)| crate::contratos::mensagem_usuario::MensagemUsuario {
                id: Some(format!("{}#{i}", thread.id)),
                role: if m.role == Role::User { "user".into() } else { "assistant".into() },
                text: m.text.clone(),
                scheduled_task_id: (!m.scheduled_task.is_empty()).then(|| m.scheduled_task.clone()),
                ..Default::default()
            })
            .collect();
        let entradas = crate::automacoes::historico::entradas(&mensagens);
        let chave = egui::Id::new(("historico-compositor", thread.id.clone()));
        let posicao: Option<crate::automacoes::historico::Posicao> = ui.data(|d| d.get_temp::<(String, String)>(chave)).map(|(entry_id, recalled)| crate::automacoes::historico::Posicao { entry_id, recalled });
        let Some(passo) = crate::automacoes::historico::passo(cima, &entradas, posicao.as_ref(), &self.composer) else { return };
        ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, if cima { egui::Key::ArrowUp } else { egui::Key::ArrowDown });
        });
        // As menções de conversa (anexadas como contexto) voltam como chip, como os registros do T3.
        let original = passo.posicao.as_ref().and_then(|p| p.entry_id.rsplit_once('#')).and_then(|(_, i)| i.parse::<usize>().ok()).and_then(|i| self.threads[index].messages.get(i)).map(|m| m.text.clone()).unwrap_or_default();
        for (titulo, fonte) in crate::automacoes::historico::mencoes_de_conversa(&original) {
            let Some(id) = fonte.strip_prefix("conversa:") else { continue };
            if self.contexts.iter().any(|c| c.source == fonte) {
                continue;
            }
            let trecho = self.threads.iter().find(|t| t.id == id).and_then(|t| t.messages.iter().rev().find(|m| !m.text.trim().is_empty())).map(|m| m.text.chars().take(1_500).collect()).unwrap_or_default();
            self.push_context(crate::threads::Context { title: titulo, source: fonte, text: trecho });
        }
        self.composer = passo.prompt;
        ui.data_mut(|d| match passo.posicao {
            Some(p) => d.insert_temp(chave, (p.entry_id, p.recalled)),
            None => d.remove::<(String, String)>(chave),
        });
        let ctx = ui.ctx().clone();
        let mut state = egui::TextEdit::load_state(&ctx, campo).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(self.composer.chars().count()))));
        state.store(&ctx, campo);
    }

}

/// O texto de um pedido da fila (`QueuedRunsControl`): o de uma tarefa aparece dobrado como "Automação · título";
/// os outros, pela primeira linha.
pub(in crate::desktop) fn rotulo_da_fila(agenda: &AgendaUi, item: &crate::threads::Queued) -> String {
    let primeira = item.text.lines().next().unwrap_or("").trim().to_owned();
    if item.scheduled_task.is_empty() {
        return primeira;
    }
    let titulo = agenda.cache.as_ref().and_then(|(_, l)| l.iter().find(|a| a.id == item.scheduled_task)).map(|a| a.title()).unwrap_or(primeira);
    format!("Automação · {titulo}")
}

/// Botão de ícone de 24 px sem moldura (`ThreadDetailsControl size="icon-xs" variant="ghost"`), ainda sem rótulo:
/// quem chama dá o nome com `labeled` (o nome do botão é a ação, não o ícone).
fn botao_icone(ui: &mut Ui, qual: Icon, ativo: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(altura::PEQUENO), if ativo { Sense::click() } else { Sense::hover() });
    if ativo && resp.hovered() {
        ui.painter().rect_filled(rect, raio::LINHA, c_line().gamma_multiply(0.6));
    }
    let cor = if ativo { if resp.hovered() { c_ink() } else { c_muted() } } else { c_muted().gamma_multiply(0.4) };
    super::super::icones::icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(14.0)), qual, cor);
    resp
}

fn galley_de(ui: &Ui, texto: &str, fonte: FontId, cor: Color32) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(texto.to_owned(), fonte, cor)
}
