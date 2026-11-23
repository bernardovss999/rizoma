//! A lista "Tarefas agendadas" (`ScheduledTasksSettings` do T3): cabeçalho com "Nova tarefa", uma linha por tarefa
//! (título, prompt em duas linhas, agenda · próxima execução, selo do estado, conversa ligada, erro, interruptor e o
//! menu Editar / Executar agora / Apagar com confirmação), na ordem de criação. Extras do Rizoma: filtro por projeto,
//! modelos prontos, duplicar e o histórico de execuções com a saída.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/settings/ScheduledTasksSettings.tsx` (`ScheduledTaskRow`, `ScheduledTaskEnvironmentSection`).

use super::*;
use crate::automacoes::rotulos;

pub(super) enum Acao {
    Toggle(String, bool),
    RunNow(String),
    Edit(String),
    Duplicate(String),
    AskDelete(String, String),
    History(String),
    Open(String),
    Template(usize),
    New,
}

/// As duas primeiras linhas do prompt (`line-clamp-2`).
fn duas_linhas(texto: &str) -> String {
    let linhas: Vec<&str> = texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut out: String = linhas.iter().take(2).copied().collect::<Vec<_>>().join("\n");
    if out.chars().count() > 220 {
        out = out.chars().take(220).collect::<String>() + "…";
    } else if linhas.len() > 2 {
        out.push('…');
    }
    out
}

/// O selo do estado da última execução (`Badge` com `statusVariant`).
pub(super) fn selo(ui: &mut Ui, estado: agenda::Estado) -> egui::Response {
    let cor = match estado {
        agenda::Estado::Failed => crate::tema::c_del_fg(),
        agenda::Estado::Succeeded => crate::tema::c_add_fg(),
        agenda::Estado::Running => crate::tema::c_link(),
        agenda::Estado::Never => c_muted(),
    };
    let texto = estado.label();
    let galley = ui.painter().layout_no_wrap(texto.to_owned(), FontId::proportional(tipo::META), cor);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 12.0, galley.size().y + 4.0), Sense::click());
    ui.painter().rect_stroke(rect, raio::LINHA, Stroke::new(1.0_f32, cor.gamma_multiply(0.6)), egui::StrokeKind::Inside);
    ui.painter().galley(pos2(rect.left() + 6.0, rect.top() + 2.0), galley, cor);
    labeled(resp, texto)
}

impl Desktop {
    /// Os projetos que a tarefa pode usar: os conhecidos e os que só aparecem nas conversas. Fixados primeiro.
    pub(in crate::desktop) fn projetos_das_tarefas(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self.projects.iter().map(|p| (p.id.clone(), p.title.clone())).collect();
        for t in &self.threads {
            if !t.project.is_empty() && !out.iter().any(|(id, _)| *id == t.project) {
                out.push((t.project.clone(), t.project.clone()));
            }
        }
        let prefs = &self.t3.side.prefs;
        out.sort_by_key(|(id, _)| !prefs.is_pinned(id));
        out
    }

    /// A tarefa nova do T3 no projeto padrão: o do filtro, senão um fixado, senão o primeiro; sem projeto conhecido,
    /// o da conversa aberta.
    pub(in crate::desktop) fn nova_tarefa(&self) -> Form {
        let projeto = if !self.agenda.project_filter.is_empty() {
            self.agenda.project_filter.clone()
        } else {
            let escolhas: Vec<rascunho::ProjetoEscolha> = self
                .projetos_das_tarefas()
                .into_iter()
                .map(|(id, _)| rascunho::ProjetoEscolha { pinned: self.t3.side.prefs.is_pinned(&id), id, archived: false })
                .collect();
            let padrao = rascunho::projeto_padrao(&escolhas, false);
            if padrao.is_empty() { self.current.as_deref().and_then(|c| self.thread_index(c)).map(|i| self.threads[i].project.clone()).unwrap_or_default() } else { padrao }
        };
        Form::nova(projeto)
    }

    /// A conversa sugerida nos modelos antigos: a aberta, senão a mais recente não arquivada.
    pub(in crate::desktop) fn default_automation_thread(&self) -> String {
        if let Some(current) = &self.current
            && self.thread_index(current).is_some()
        {
            return current.clone();
        }
        self.threads.iter().filter(|t| !t.archived).max_by(|a, b| a.updated.cmp(&b.updated)).map(|t| t.id.clone()).unwrap_or_default()
    }

    /// Na janela Automações: as tarefas, as issues e, abaixo, o título das rotinas dos bots do OpenBot.
    pub(in crate::desktop) fn agenda_section(&mut self, ui: &mut Ui) {
        if self.agenda_path().is_none() {
            return;
        }
        self.agenda_area(ui);
        super::agentico::divider(ui);
        self.issues_section(ui);
        super::agentico::divider(ui);
        ui.label(display("Rotinas dos bots do OpenBot", 18.0, c_ink()));
        ui.label(RichText::new("Rodam no OpenBot; editar, pausar e ligar passam pelo bot coordenador.").size(12.5).color(c_muted()));
        ui.add_space(6.0);
    }

    pub(in crate::desktop) fn issues_section(&mut self, ui: &mut Ui) {
        let Some(dir) = self.agenda_dir() else { return };
        self.issues_t3(ui, &dir);
    }

    /// A lista com o título "Tarefas agendadas" (aba Bots e automações e janela Automações).
    pub(in crate::desktop) fn agenda_area(&mut self, ui: &mut Ui) {
        self.lista_de_tarefas(ui, true);
    }

    /// A lista de tarefas. `titulo`: mostra o título da seção (a página de Ajustes já tem o dela).
    pub(in crate::desktop) fn lista_de_tarefas(&mut self, ui: &mut Ui, titulo: bool) {
        let Some(path) = self.agenda_path() else { return };
        let ctx = ui.ctx().clone();
        let now = now_ms();
        let offset = crate::automacoes::fuso::offset_at(now);
        let formato = self.padroes().extras.formato_hora.clone();
        let mut list = self.agenda.list(&path);
        agenda::sort_for_list(&mut list);
        let mut acoes: Vec<Acao> = Vec::new();
        ui.horizontal(|ui| {
            if titulo {
                ui.label(display("Tarefas agendadas", 18.0, c_ink())).on_hover_text("Rode um prompt automaticamente num intervalo, num horário fixo ou uma vez numa data.");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if super::super::t3::ghost_button(ui, Icon::Plus, "Nova tarefa").clicked() {
                    acoes.push(Acao::New);
                }
                let models = outline_button(ui, None, "Modelos", false);
                egui::Popup::menu(&models).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                    ui.set_min_width(260.0);
                    for (i, m) in agenda::MODELOS.iter().enumerate() {
                        if ui.button(m.name).clicked() {
                            acoes.push(Acao::Template(i));
                            ui.close();
                        }
                    }
                });
            });
        });
        ui.add_space(6.0);
        let projetos = self.projetos_das_tarefas();
        let em_uso: Vec<(String, String)> = projetos.iter().filter(|(id, _)| list.iter().any(|a| a.project == *id)).cloned().collect();
        if em_uso.len() > 1 {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Projeto").size(12.5).color(c_muted()));
                let shown = if self.agenda.project_filter.is_empty() { "Todos".to_owned() } else { projetos.iter().find(|(id, _)| *id == self.agenda.project_filter).map(|(_, t)| t.clone()).unwrap_or_else(|| self.agenda.project_filter.clone()) };
                egui::ComboBox::from_id_salt("automacao-projeto").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.agenda.project_filter, String::new(), "Todos");
                    for (id, title) in &em_uso {
                        ui.selectable_value(&mut self.agenda.project_filter, id.clone(), title);
                    }
                });
            });
            ui.add_space(4.0);
        } else {
            self.agenda.project_filter.clear();
        }
        let shown: Vec<Agendado> = agenda::of_project(&list, &self.agenda.project_filter).into_iter().cloned().collect();
        // "Could not load scheduled tasks": o arquivo existe e não se lê.
        if let Some(erro) = self.agenda.erro_leitura.clone() {
            ui.label(bold("Não consegui carregar as tarefas agendadas", tipo::CORPO, c_perigo()));
            ui.label(RichText::new(erro).size(tipo::SECUNDARIO).color(c_muted()));
        } else if shown.is_empty() {
            gravuras::vazio(ui, gravuras::Placa::Mao, RichText::new("Nenhuma tarefa agendada").size(13.0).color(c_ink()));
            ui.label(RichText::new(if list.is_empty() { "Crie uma tarefa ou comece por um modelo:" } else { "Nenhuma tarefa neste projeto." }).size(tipo::SECUNDARIO).color(c_muted()));
            if list.is_empty() {
                for (i, m) in agenda::MODELOS.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if small_btn(ui, "Usar").clicked() {
                            acoes.push(Acao::Template(i));
                        }
                        ui.label(RichText::new(m.name).size(13.0).color(c_ink()));
                        let mut demo = Agendado::default();
                        m.apply(&mut demo);
                        ui.label(RichText::new(rotulos::agenda(&demo, &formato, None)).size(12.5).color(c_muted()));
                    });
                }
            }
        } else {
            let line = |ui: &mut Ui| {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
            };
            line(ui);
            for a in &shown {
                self.linha_tarefa(ui, a, now, offset, &formato, &mut acoes);
                if self.agenda.history.as_deref() == Some(a.id.as_str()) {
                    self.history_rows(ui, a, now, offset, &mut acoes);
                }
                line(ui);
            }
        }
        if !self.agenda.note.is_empty() {
            ui.label(RichText::new(&self.agenda.note).size(12.0).color(crate::tema::c_del_fg()));
        }
        for acao in acoes {
            self.apply_acao(&ctx, &list, acao, now);
        }
    }

    /// Uma linha da lista (`ScheduledTaskRow`).
    fn linha_tarefa(&mut self, ui: &mut Ui, a: &Agendado, now: i64, offset: i64, formato: &str, acoes: &mut Vec<Acao>) {
        let ocupada = self.agenda.busy.as_deref() == Some(a.id.as_str());
        ui.add_space(espaco::S);
        ui.horizontal_top(|ui| {
            let largura = ui.available_width();
            let controles = 30.0 + 26.0 + 3.0 * ui.spacing().item_spacing.x + 8.0;
            ui.vertical(|ui| {
                ui.set_width((largura - controles).max(160.0));
                ui.spacing_mut().item_spacing.y = 2.0;
                let titulo = ui.add(egui::Label::new(bold(a.title(), 13.5, if a.enabled { c_ink() } else { c_muted() })).truncate().sense(Sense::click()));
                if titulo.on_hover_text("Ver o histórico").clicked() {
                    acoes.push(Acao::History(a.id.clone()));
                }
                ui.add(egui::Label::new(RichText::new(duas_linhas(&a.prompt)).size(tipo::SECUNDARIO).color(c_muted())).wrap());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let proxima = a.next_run_no_fuso(now, &crate::automacoes::fuso::offset_at);
                    ui.label(RichText::new(rotulos::linha_lista(a, proxima, now, formato, offset)).size(tipo::SECUNDARIO).color(c_muted()));
                    if a.last_status != agenda::Estado::Never && selo(ui, a.last_status).on_hover_text("Ver o histórico").clicked() {
                        acoes.push(Acao::History(a.id.clone()));
                    }
                    if let Some(conversa) = a.bound_thread() {
                        let titulo = self.thread_index(conversa).map(|i| self.threads[i].title.trim().to_owned()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Abrir conversa".into());
                        let fit = super::super::agentico::fit_text(ui, &titulo, FontId::proportional(tipo::SECUNDARIO), 256.0);
                        if ui.add(egui::Label::new(RichText::new(fit).size(tipo::SECUNDARIO).color(c_muted()).underline()).sense(Sense::click())).on_hover_text(&titulo).clicked() {
                            acoes.push(Acao::Open(conversa.to_owned()));
                        }
                    }
                    if !a.last_error.is_empty() {
                        ui.label(RichText::new(&a.last_error).size(tipo::SECUNDARIO).color(c_perigo()));
                    }
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (more_rect, more) = ui.allocate_exact_size(vec2(26.0, 26.0), if ocupada { Sense::hover() } else { Sense::click() });
                if more.hovered() {
                    ui.painter().rect_filled(more_rect, CONTROL_RADIUS - 2, c_line().gamma_multiply(0.6));
                }
                super::super::icones::icon(ui.painter(), Rect::from_center_size(more_rect.center(), Vec2::splat(14.0)), Icon::More, c_ink());
                let more = labeled(more, &format!("Ações de {}", a.title()));
                egui::Popup::menu(&more).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                    ui.set_min_width(170.0);
                    let historico = if self.agenda.history.as_deref() == Some(a.id.as_str()) { "Fechar o histórico" } else { "Histórico" };
                    for (label, acao) in [("Editar", Acao::Edit(a.id.clone())), ("Executar agora", Acao::RunNow(a.id.clone())), ("Duplicar", Acao::Duplicate(a.id.clone())), (historico, Acao::History(a.id.clone()))] {
                        if ui.button(label).clicked() {
                            acoes.push(acao);
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("Apagar").clicked() {
                        acoes.push(Acao::AskDelete(a.id.clone(), a.title()));
                        ui.close();
                    }
                });
                let mut on = a.enabled;
                ui.add_enabled_ui(!ocupada, |ui| {
                    if super::super::ajustes::chave(ui, &mut on, &format!("Ativar {}", a.title())).changed() {
                        acoes.push(Acao::Toggle(a.id.clone(), on));
                    }
                });
            });
        });
        ui.add_space(espaco::S);
    }

    /// O histórico de execuções (extra do Rizoma): hora, estado, gatilho, duração, conversa e a saída.
    fn history_rows(&self, ui: &mut Ui, a: &Agendado, now: i64, offset: i64, acoes: &mut Vec<Acao>) {
        ui.indent(("historico", &a.id), |ui| {
            ui.add_space(2.0);
            if a.runs.is_empty() {
                ui.label(RichText::new("Ainda sem execuções.").size(12.5).color(c_muted()));
            }
            for (i, run) in a.runs.iter().rev().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(agenda::when_label(run.at_ms, now, offset)).size(12.5).color(c_ink()));
                    ui.label(RichText::new(run.status.label()).size(12.5).color(status_color(run.status)));
                    let mut meta = vec![run.trigger.label().to_owned()];
                    if run.end_ms > run.at_ms {
                        meta.push(agenda::duration_label(run.end_ms - run.at_ms));
                    }
                    ui.label(RichText::new(meta.join(" · ")).size(12.0).color(c_muted()));
                    if !run.thread.is_empty() && self.thread_index(&run.thread).is_some() && ui.add(egui::Label::new(RichText::new("Abrir a conversa").size(12.0).color(crate::tema::c_link()).underline()).sense(Sense::click())).clicked() {
                        acoes.push(Acao::Open(run.thread.clone()));
                    }
                });
                if !run.output.is_empty() {
                    let short: String = run.output.lines().filter(|l| !l.trim().is_empty()).take(3).collect::<Vec<_>>().join("\n");
                    ui.add(egui::Label::new(RichText::new(short).size(12.0).color(c_muted())).wrap()).on_hover_text(&run.output);
                }
                if i + 1 < a.runs.len() {
                    ui.add_space(4.0);
                }
            }
            ui.add_space(4.0);
        });
    }

    /// Liga ou desliga (`setEnabled`): ligar recalcula a próxima a partir de agora; uma data única passada recusa.
    pub(in crate::desktop) fn ligar_tarefa(&mut self, ctx: &egui::Context, id: &str, on: bool) {
        let now = now_ms();
        let mut erro = None;
        let mut changed = None;
        self.agenda_modify(id, |a| {
            if a.enabled == on {
                return;
            }
            let mut teste = a.clone();
            teste.enabled = on;
            if let Err(e) = teste.require_future_once(now) {
                erro = Some(e);
                return;
            }
            a.enabled = on;
            // Retomar não dispara o horário que passou enquanto estava pausada.
            if on {
                a.last_ms = a.last_ms.max(now);
            }
            changed = Some(a.clone());
        });
        if let Some(e) = erro {
            self.notice(format!("Não consegui atualizar a tarefa agendada: {e}"), true);
        }
        if let Some(item) = changed {
            self.sync_task(ctx, item, false);
        }
    }

    /// Executar agora (`runNow`). Uma tarefa ainda começando recusa a segunda execução.
    pub(in crate::desktop) fn executar_tarefa_agora(&mut self, ctx: &egui::Context, item: Agendado) {
        if item.last_status == agenda::Estado::Running {
            self.notice(format!("Não consegui rodar a tarefa agendada: {}", rascunho::ERRO_JA_RODANDO), true);
            return;
        }
        self.fire_automation(ctx, Disparo { item, trigger: Gatilho::Manual });
    }

    fn apply_acao(&mut self, ctx: &egui::Context, list: &[Agendado], acao: Acao, now: i64) {
        let find = |id: &str| list.iter().find(|a| a.id == id).cloned();
        match acao {
            Acao::New => self.agenda.form = Some(self.nova_tarefa()),
            Acao::Template(i) => {
                let mut form = self.nova_tarefa();
                agenda::MODELOS[i].apply(&mut form.item);
                let modelo = &agenda::MODELOS[i];
                if !modelo.new_thread {
                    // O modelo roda na conversa aberta, continuando.
                    let conversa = self.default_automation_thread();
                    if let Some(idx) = self.thread_index(&conversa) {
                        let projeto = self.threads[idx].project.clone();
                        rascunho::mover_para_conversa(&mut form.item, &conversa, &projeto);
                    }
                }
                let kind = Form::from_item(form.item.clone(), false).kind;
                form.kind = kind;
                form.time = format!("{:02}:{:02}", form.item.hour, form.item.minute);
                if kind == Kind::Intervalo {
                    form.interval = rascunho::campo_do_intervalo(form.item.interval_ms());
                }
                if form.item.weekdays.is_empty() {
                    form.item.weekdays = if kind == Kind::Diaria { (0..7).collect() } else { vec![1, 2, 3, 4, 5] };
                }
                self.agenda.form = Some(form);
            }
            Acao::Toggle(id, on) => self.ligar_tarefa(ctx, &id, on),
            Acao::RunNow(id) => {
                if let Some(item) = find(&id) {
                    self.executar_tarefa_agora(ctx, item);
                }
            }
            Acao::Edit(id) => {
                if let Some(item) = find(&id) {
                    self.agenda.form = Some(Form::from_item(item, true));
                }
            }
            Acao::Duplicate(id) => {
                if let (Some(item), Some(path)) = (find(&id), self.agenda_path()) {
                    let copy = item.duplicate(format!("a{now}"), now);
                    if let Err(error) = agenda::update(&path, |list| {
                        let at = list.iter().position(|a| a.id == id).map_or(list.len(), |i| i + 1);
                        list.insert(at, copy);
                    }) {
                        self.agenda.note = format!("Não consegui gravar a agenda: {error}");
                    }
                    self.agenda.cache = None;
                    self.notice("Tarefa duplicada (pausada). Edite e ligue quando quiser.", false);
                }
            }
            Acao::AskDelete(id, title) => self.agenda.confirm_delete = Some((id, title)),
            Acao::History(id) => {
                self.agenda.history = if self.agenda.history.as_deref() == Some(id.as_str()) { None } else { Some(id) };
            }
            Acao::Open(thread) => {
                self.current = Some(thread);
                self.page = Page::Home;
            }
        }
    }

    /// As janelas da agenda, desenhadas por cima de qualquer página: o editor e a confirmação de apagar.
    pub(in crate::desktop) fn janelas_da_agenda(&mut self, ctx: &egui::Context) {
        if self.agenda.form.is_some() {
            self.editor_de_tarefa(ctx);
        }
        let Some((id, title)) = self.agenda.confirm_delete.clone() else { return };
        let mut decisao = None;
        let modal = egui::Modal::new(egui::Id::new("tarefa-apagar")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(bold(format!("Apagar «{title}»?"), tipo::CORPO, c_ink()));
            ui.label(RichText::new("Isso não pode ser desfeito.").size(tipo::SECUNDARIO).color(c_muted()));
            ui.add_space(espaco::M);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Confirmar").color(c_perigo()))).clicked() {
                        decisao = Some(true);
                    }
                    if outline_button(ui, None, "Cancelar", false).clicked() {
                        decisao = Some(false);
                    }
                });
            });
        });
        if modal.should_close() && decisao.is_none() {
            decisao = Some(false);
        }
        match decisao {
            Some(true) => {
                self.agenda.confirm_delete = None;
                if self.apagar_tarefa(&id).is_some() && self.agenda.history.as_deref() == Some(id.as_str()) {
                    self.agenda.history = None;
                }
            }
            Some(false) => self.agenda.confirm_delete = None,
            None => {}
        }
    }
}
