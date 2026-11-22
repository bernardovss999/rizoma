//! Edição das esteiras na tela Automações: editar, pausar, retomar e rodar uma rotina, e ligar ou desligar
//! a passagem de um bot para outro. Cada ação passa por uma confirmação; a alteração vai como pedido exato ao bot
//! coordenador (ver `crate::esteiras`), e “Rodar agora” usa a rota oficial da API local.

use super::*;
use crate::esteiras::{KINDS, Kind, RoutineEdit, ScheduleForm, create_request, link_request, unlink_request};
use crate::fontes::{BotInfo, FlowLink, Routine, describe_schedule};
use crate::sessions::Event;

/// O formulário de edição de uma rotina.
pub(super) struct Editor {
    routine: Routine,
    agent_name: String,
    name: String,
    form: ScheduleForm,
    active: bool,
    instruction: String,
    error: String,
    /// A prévia já foi mostrada: o próximo clique envia.
    review: Option<RoutineEdit>,
}

/// Ligar a resposta do bot de uma rotina a outro bot.
pub(super) struct Linker {
    pub routine: Routine,
    pub to: Option<String>,
    pub instruction: String,
}

/// Uma ação que espera confirmação antes de sair do Rizoma.
pub(super) enum Confirm {
    Run(Routine),
    Unlink(Routine, FlowLink),
    Toggle(Routine),
    /// Mudar o modelo e o esforço de um bot, direto pela API local.
    Settings { bot: BotInfo, model: String, effort: String },
    /// Começar um chat novo no bot, direto pela API local.
    NewChat(BotInfo),
}

/// O formulário de uma rotina nova.
pub(super) struct Creator {
    pub bot: BotInfo,
    pub name: String,
    pub form: ScheduleForm,
    pub instruction: String,
    pub error: String,
    /// Passo do assistente: 0 o que fazer, 1 quando, 2 conferir.
    pub step: u8,
    /// Desenhado dentro da janela Automações do Início, e não numa janela solta.
    pub inline: bool,
}

impl Creator {
    pub(super) fn new(bot: BotInfo, inline: bool) -> Self {
        Self {
            bot,
            name: String::new(),
            form: ScheduleForm::from_value(&serde_json::json!({"kind": "weekdays", "time": "09:00"})),
            instruction: String::new(),
            error: String::new(),
            step: 0,
            inline,
        }
    }
}

/// Uma alteração enviada, acompanhada até a resposta do bot.
pub(super) struct Change {
    label: String,
    via: String,
    events: Option<mpsc::Receiver<Event>>,
    status: String,
    answer: String,
    ok: Option<bool>,
}

impl Desktop {
    /// O bot que aplica as alterações: o coordenador Sett, ou o dono da rotina se o Sett não existir.
    fn coordinator(&self, fontes: &Fontes, owner: &str) -> Option<(String, String)> {
        fontes
            .bots
            .iter()
            .find(|b| b.name == "Sett")
            .or_else(|| fontes.bots.iter().find(|b| b.id == owner))
            .map(|b| (b.id.clone(), b.name.clone()))
    }

    /// Uma ação direta na API local (sem passar por um bot), acompanhada no painel de alterações.
    fn direct(&mut self, ctx: &egui::Context, label: String, work: impl FnOnce(Local) -> Result<String> + Send + 'static) {
        let Some(local) = self.local.clone() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let wake = ctx.clone();
        thread::spawn(move || {
            match work(local) {
                Ok(text) => {
                    let _ = sender.send(Event::Text(text));
                    let _ = sender.send(Event::Done { ok: true, summary: String::new() });
                }
                Err(error) => {
                    let _ = sender.send(Event::Error(error.to_string()));
                    let _ = sender.send(Event::Done { ok: false, summary: String::new() });
                }
            }
            wake.request_repaint();
        });
        self.changes.insert(
            0,
            Change { label, via: "API local".into(), events: Some(receiver), status: "aplicando".into(), answer: String::new(), ok: None },
        );
    }

    fn dispatch(&mut self, ctx: &egui::Context, label: String, text: String, owner: &str) {
        let Some(fontes) = self.fontes.clone() else {
            return;
        };
        let (Some(local), Some((bot_id, bot_name))) = (self.local.clone(), self.coordinator(&fontes, owner)) else {
            self.notice("Não há bot coordenador para aplicar a alteração.", true);
            return;
        };
        let events = super::inicio::follow_bot(local, bot_id, text, ctx.clone());
        self.changes.insert(
            0,
            Change { label, via: bot_name, events: Some(events), status: "enviando".into(), answer: String::new(), ok: None },
        );
    }

    pub(super) fn poll_changes(&mut self) {
        let mut refresh = false;
        for change in &mut self.changes {
            let Some(receiver) = &change.events else { continue };
            loop {
                match receiver.try_recv() {
                    Ok(Event::Tool { detail, .. }) => change.status = detail,
                    Ok(Event::Text(text)) => change.answer.push_str(&text),
                    Ok(Event::Error(error)) => {
                        change.ok = Some(false);
                        change.answer.push_str(&error);
                    }
                    Ok(Event::Done { ok, summary }) => {
                        if change.ok != Some(false) {
                            change.ok = Some(ok);
                        }
                        if change.answer.is_empty() {
                            change.answer = summary;
                        }
                        let run = change.label.starts_with("Rodar");
                        change.status = match (ok, run) {
                            (true, true) => "concluída".into(),
                            (true, false) => "aplicada".into(),
                            (false, true) => "não concluída".into(),
                            (false, false) => "não aplicada".into(),
                        };
                        change.events = None;
                        refresh = true;
                        break;
                    }
                    Ok(_) => {}
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        change.events = None;
                        break;
                    }
                }
            }
        }
        if refresh {
            self.fontes_wanted = true;
            self.fontes_last = -100.0;
        }
        self.changes.truncate(8);
    }

    /// As alterações enviadas nesta sessão, com o estado e a resposta do bot.
    pub(super) fn changes_panel(&mut self, ui: &mut Ui) {
        if self.changes.is_empty() {
            return;
        }
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.label(bold("Alterações enviadas", 16.0, c_ink()));
            for change in &self.changes {
                ui.horizontal_wrapped(|ui| {
                    match change.ok {
                        None => {
                            ui.spinner();
                            tag(ui, &change.status, c_aviso().gamma_multiply(0.3), DEEP);
                        }
                        Some(true) => tag(ui, &change.status, c_destaque().gamma_multiply(0.6), DEEP),
                        Some(false) => tag(ui, &change.status, c_perigo().gamma_multiply(0.3), DEEP),
                    }
                    ui.label(bold(&change.label, 14.0, c_ink()));
                    ui.label(RichText::new(format!("via {}", change.via)).size(12.5).color(c_muted()));
                });
                if !change.answer.trim().is_empty() {
                    ui.label(RichText::new(change.answer.trim()).size(12.5).color(c_muted()));
                }
            }
            ui.label(
                RichText::new("O bot aplica com as ferramentas oficiais do OpenBot; a lista abaixo se atualiza sozinha quando o banco muda.")
                    .size(12.0)
                    .color(c_muted()),
            );
        });
    }

    pub(super) fn open_editor(&mut self, fontes: &Fontes, routine: &Routine) {
        self.editor = Some(Editor {
            routine: routine.clone(),
            agent_name: fontes.bot_label(&routine.agent_id),
            name: routine.name.clone(),
            form: ScheduleForm::from_value(&routine.schedule),
            active: routine.active,
            instruction: routine.instruction.clone(),
            error: String::new(),
            review: None,
        });
    }

    /// Os botões de uma rotina e as ligações dela para outros bots.
    pub(super) fn routine_actions(&mut self, ui: &mut Ui, fontes: &Fontes, routine: &Routine) {
        let links: Vec<FlowLink> = fontes.flow_links.iter().filter(|l| l.routine_id == routine.id).cloned().collect();
        for link in &links {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Passa para{ARROW}{}", fontes.bot_label(&link.to)))
                        .size(12.5)
                        .strong(),
                );
                if !link.instruction.is_empty() {
                    ui.label(RichText::new(&link.instruction).size(12.0).color(c_muted()));
                }
                if small_btn(ui, "Desligar").clicked() {
                    self.confirm = Some(Confirm::Unlink(routine.clone(), link.clone()));
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if small_btn(ui, "Editar").clicked() {
                self.open_editor(fontes, routine);
            }
            if small_btn(ui, if routine.active { "Pausar" } else { "Retomar" }).clicked() {
                self.confirm = Some(Confirm::Toggle(routine.clone()));
            }
            if small_btn(ui, "Rodar agora").clicked() {
                self.confirm = Some(Confirm::Run(routine.clone()));
            }
            if small_btn(ui, "Ligar a outro bot").clicked() {
                self.linker = Some(Linker { routine: routine.clone(), to: None, instruction: String::new() });
            }
        });
    }

    /// As janelas de edição, ligação e confirmação.
    pub(super) fn esteira_dialogs(&mut self, ctx: &egui::Context) {
        let Some(fontes) = self.fontes.clone() else {
            return;
        };
        self.editor_window(ctx, &fontes);
        self.creator_window(ctx, &fontes);
        self.linker_window(ctx, &fontes);
        self.confirm_window(ctx, &fontes);
    }

    fn editor_window(&mut self, ctx: &egui::Context, fontes: &Fontes) {
        let Some(mut editor) = self.editor.take() else {
            return;
        };
        let mut open = true;
        let mut send = None;
        let coordinator = self.coordinator(fontes, &editor.routine.agent_id).map(|c| c.1).unwrap_or_default();
        egui::Window::new(format!("Editar rotina · {}", editor.agent_name))
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(640.0)
            .collapsible(false)
            .show(ctx, |ui| {
                if let Some(edit) = editor.review.clone() {
                    ui.label(display("Confira antes de enviar", tipo::TITULO_SECAO, c_ink()));
                    for line in edit.summary(&editor.routine) {
                        ui.label(RichText::new(format!("•  {line}")).size(14.0));
                    }
                    if let Some(instruction) = &edit.instruction {
                        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                            ui.label(RichText::new(instruction).size(13.0).color(c_muted()));
                        });
                    }
                    ui.label(
                        RichText::new(format!(
                            "{coordinator} recebe o pedido pela API local e aplica com openbot.update_routine. Nada mais muda."
                        ))
                        .size(12.5)
                        .color(c_muted()),
                    );
                    ui.horizontal(|ui| {
                        if primary(ui, "Enviar alteração").clicked() {
                            send = Some(edit.clone());
                        }
                        if secondary(ui, "Voltar e mudar").clicked() {
                            editor.review = None;
                        }
                    });
                    return;
                }
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(&mut editor.name).margin(Margin::symmetric(10, 7)).desired_width(f32::INFINITY));
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Agenda atual: {}", describe_schedule(&editor.routine.schedule))).size(13.0).color(c_muted()));
                ui.horizontal_wrapped(|ui| schedule_fields(ui, &mut editor.form, true));
                ui.checkbox(&mut editor.active, "Rotina ativa");
                ui.add_space(4.0);
                ui.label("Instrução de cada execução");
                self.compositor_no_texto(ui, &mut editor.instruction, egui::Id::new("esteira-editor-instrucao"));
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut editor.instruction).id(egui::Id::new("esteira-editor-instrucao")).desired_rows(10).desired_width(f32::INFINITY));
                });
                if !editor.error.is_empty() {
                    ui.label(RichText::new(&editor.error).color(c_perigo()));
                }
                ui.horizontal(|ui| {
                    if primary(ui, "Revisar alteração").clicked() {
                        let anchor = crate::local::now_stamp().replace(' ', "T") + "-03:00";
                        match editor.form.to_value(&anchor) {
                            Err(error) => editor.error = error,
                            Ok(schedule) => {
                                let edit = RoutineEdit::from_form(
                                    &editor.routine,
                                    &editor.agent_name,
                                    &editor.name,
                                    schedule,
                                    editor.active,
                                    &editor.instruction,
                                );
                                if edit.is_empty() {
                                    editor.error = "Nada mudou.".into();
                                } else {
                                    editor.error.clear();
                                    editor.review = Some(edit);
                                }
                            }
                        }
                    }
                });
            });
        if let Some(edit) = send {
            let label = format!("Editar “{}”", editor.routine.name);
            let owner = editor.routine.agent_id.clone();
            self.dispatch(ctx, label, edit.request(), &owner);
            return;
        }
        if open {
            self.editor = Some(editor);
        }
    }

    fn creator_window(&mut self, ctx: &egui::Context, fontes: &Fontes) {
        let Some(mut creator) = self.creator.take() else {
            return;
        };
        if creator.inline {
            // Desenhado no Início; se a janela Automações fechou, o assistente some junto.
            if self.ag.overlay == Some(super::agentico::Overlay::Automacao) {
                self.creator = Some(creator);
            }
            return;
        }
        let mut open = true;
        let mut out = WizardOut::Nothing;
        let coordinator = self.coordinator(fontes, &creator.bot.id).map(|c| c.1).unwrap_or_default();
        let now = crate::local::now_stamp();
        egui::Window::new(format!("Nova rotina · {}", creator.bot.name))
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(620.0)
            .collapsible(false)
            .show(ctx, |ui| {
                self.compositor_no_texto(ui, &mut creator.instruction, egui::Id::new("esteira-criar-instrucao"));
                out = wizard_ui(ui, &mut creator, &fontes.bots, &coordinator, &now);
            });
        match out {
            WizardOut::Create { label, text, owner } => {
                self.dispatch(ctx, label, text, &owner);
                return;
            }
            WizardOut::Cancel => return,
            WizardOut::Nothing => {}
        }
        if open {
            self.creator = Some(creator);
        }
    }

    /// O assistente "Nova rotina" dentro da janela Automações do Início. Devolve verdadeiro quando ele está aberto.
    pub(super) fn wizard_inline(&mut self, ui: &mut Ui, fontes: &Fontes) -> bool {
        if !self.creator.as_ref().is_some_and(|c| c.inline) {
            return false;
        }
        let Some(mut creator) = self.creator.take() else {
            return false;
        };
        let coordinator = self.coordinator(fontes, &creator.bot.id).map(|c| c.1).unwrap_or_default();
        let now = crate::local::now_stamp();
        let mut out = WizardOut::Nothing;
        card(ui, |ui| {
            ui.label(display("Nova rotina", 22.0, c_ink()));
            ui.add_space(4.0);
            self.compositor_no_texto(ui, &mut creator.instruction, egui::Id::new("esteira-criar-instrucao"));
            out = wizard_ui(ui, &mut creator, &fontes.bots, &coordinator, &now);
        });
        match out {
            WizardOut::Create { label, text, owner } => {
                let ctx = ui.ctx().clone();
                self.dispatch(&ctx, label, text, &owner);
            }
            WizardOut::Cancel => {}
            WizardOut::Nothing => self.creator = Some(creator),
        }
        true
    }

    fn linker_window(&mut self, ctx: &egui::Context, fontes: &Fontes) {
        let Some(mut linker) = self.linker.take() else {
            return;
        };
        let mut open = true;
        let mut send = false;
        let from_name = fontes.bot_label(&linker.routine.agent_id);
        egui::Window::new("Ligar a outro bot")
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(560.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(RichText::new(format!("Quando “{}” rodar, a resposta de {from_name} segue para:", linker.routine.name)).size(14.0));
                let chosen = linker.to.as_deref().map(|id| fontes.bot_label(id)).unwrap_or_else(|| "Escolha o bot".into());
                egui::ComboBox::from_id_salt("ligar-para").selected_text(chosen).width(260.0).show_ui(ui, |ui| {
                    for bot in fontes.bots.iter().filter(|b| b.id != linker.routine.agent_id) {
                        if ui.selectable_label(linker.to.as_deref() == Some(bot.id.as_str()), &bot.name).clicked() {
                            linker.to = Some(bot.id.clone());
                        }
                    }
                });
                ui.label("O que ele faz com a resposta (opcional)");
                self.compositor_no_texto(ui, &mut linker.instruction, egui::Id::new("esteira-ligacao-instrucao"));
                ui.add(
                    egui::TextEdit::multiline(&mut linker.instruction)
                        .id(egui::Id::new("esteira-ligacao-instrucao"))
                        .hint_text("Ex.: revise o texto e devolva pronto para publicar.")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                ui.label(RichText::new("Vale para as próximas execuções. As ligações que já existem continuam.").size(12.5).color(c_muted()));
                send = ui.add_enabled_ui(linker.to.is_some(), |ui| primary(ui, "Enviar ligação")).inner.clicked();
            });
        if send && let Some(to) = linker.to.clone() {
            let to_name = fontes.bot_label(&to);
            let text = link_request(&linker.routine, (&linker.routine.agent_id, &from_name), (&to, &to_name), &linker.instruction);
            let label = format!("Ligar “{}”: {from_name}{ARROW}{to_name}", linker.routine.name);
            let owner = linker.routine.agent_id.clone();
            self.dispatch(ctx, label, text, &owner);
            return;
        }
        if open {
            self.linker = Some(linker);
        }
    }

    fn confirm_window(&mut self, ctx: &egui::Context, fontes: &Fontes) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        let (title, body) = match &confirm {
            Confirm::Run(r) => (
                "Rodar agora?".to_owned(),
                format!(
                    "“{}” de {} roda agora, fora da agenda, e faz tudo o que a instrução manda (inclusive publicar ou enviar, se for o caso).",
                    r.name,
                    fontes.bot_label(&r.agent_id)
                ),
            ),
            Confirm::Toggle(r) => (
                if r.active { "Pausar a rotina?" } else { "Retomar a rotina?" }.to_owned(),
                format!(
                    "“{}” de {} vai ficar {}.",
                    r.name,
                    fontes.bot_label(&r.agent_id),
                    if r.active { "pausada até você retomar" } else { "ativa de novo, na agenda salva" }
                ),
            ),
            Confirm::Settings { bot, model, effort } => (
                "Aplicar a configuração?".to_owned(),
                format!(
                    "{} passa a usar {} com esforço {}. Vale a partir da próxima mensagem do bot.",
                    bot.name,
                    crate::ecosystem::pretty(model),
                    if effort.is_empty() { "padrão" } else { effort }
                ),
            ),
            Confirm::NewChat(bot) => (
                "Começar um chat novo?".to_owned(),
                format!("{} esquece a conversa atual. A configuração, as rotinas e as memórias ficam. Não dá para desfazer.", bot.name),
            ),
            Confirm::Unlink(r, link) => (
                "Desligar a passagem?".to_owned(),
                format!(
                    "Na rotina “{}”, a resposta de {} deixa de seguir para {}.",
                    r.name,
                    fontes.bot_label(&link.from),
                    fontes.bot_label(&link.to)
                ),
            ),
        };
        let mut open = true;
        let mut go = false;
        let mut cancel = false;
        egui::Window::new(title)
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(460.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(RichText::new(body).size(14.5));
                ui.horizontal(|ui| {
                    go = primary(ui, "Confirmar").clicked();
                    if secondary(ui, "Cancelar").clicked() {
                        cancel = true;
                    }
                });
            });
        if go {
            match confirm {
                Confirm::Run(r) => self.run_now(ctx, r),
                Confirm::Toggle(r) => {
                    let edit = RoutineEdit {
                        agent_id: r.agent_id.clone(),
                        agent_name: fontes.bot_label(&r.agent_id),
                        routine_id: r.id.clone(),
                        routine_name: r.name.clone(),
                        active: Some(!r.active),
                        ..Default::default()
                    };
                    let label = format!("{} “{}”", if r.active { "Pausar" } else { "Retomar" }, r.name);
                    self.dispatch(ctx, label, edit.request(), &r.agent_id);
                }
                Confirm::Settings { bot, model, effort } => {
                    let label = format!("Configurar {}", bot.name);
                    let id = bot.id.clone();
                    self.direct(ctx, label, move |local| {
                        local.bot_settings(&id, &model, Some(&effort), None).map(|saved| format!("Salvo: {saved}."))
                    });
                }
                Confirm::NewChat(bot) => {
                    let label = format!("Chat novo em {}", bot.name);
                    let id = bot.id.clone();
                    self.direct(ctx, label, move |local| local.bot_new_chat(&id).map(|()| "Chat novo iniciado.".to_owned()));
                }
                Confirm::Unlink(r, link) => {
                    let text = unlink_request(&r.name, &link.link_id, &fontes.bot_label(&link.from), &fontes.bot_label(&link.to));
                    let label = format!("Desligar “{}”{ARROW}{}", r.name, fontes.bot_label(&link.to));
                    self.dispatch(ctx, label, text, &r.agent_id);
                }
            }
            return;
        }
        if open && !cancel {
            self.confirm = Some(confirm);
        }
    }

    /// Dispara a rotina pela rota oficial `POST /v1/agents/{id}/routines/{id}/run` e acompanha a entrega.
    fn run_now(&mut self, ctx: &egui::Context, routine: Routine) {
        let Some(local) = self.local.clone() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let wake = ctx.clone();
        let (agent, id) = (routine.agent_id.clone(), routine.id.clone());
        thread::spawn(move || {
            let send = |event: Event| {
                let _ = sender.send(event);
                wake.request_repaint();
            };
            match local.run_routine(&agent, &id) {
                Err(error) => {
                    send(Event::Error(error.to_string()));
                    send(Event::Done { ok: false, summary: String::new() });
                }
                Ok(delivery) => {
                    send(Event::Tool { name: "OpenBot".into(), detail: "rodando".into(), output: String::new(), truncated: false });
                    for _ in 0..1080 {
                        thread::sleep(Duration::from_millis(2500));
                        let Ok(state) = local.openbot_delivery(&agent, &delivery) else { continue };
                        if state.ended() {
                            let ok = state.status == "completed";
                            if let Some(answer) = state.answer {
                                send(Event::Text(answer));
                            }
                            send(Event::Done { ok, summary: state.error.unwrap_or_default() });
                            return;
                        }
                    }
                    send(Event::Done { ok: false, summary: "Sem resposta em 45 minutos. A execução continua no OpenBot.".into() });
                }
            }
        });
        let via = self.fontes.as_ref().map(|f| f.bot_label(&routine.agent_id)).unwrap_or_default();
        self.changes.insert(
            0,
            Change {
                label: format!("Rodar “{}”", routine.name),
                via,
                events: Some(receiver),
                status: "disparando".into(),
                answer: String::new(),
                ok: None,
            },
        );
    }
}

/// Os campos da agenda: tipo, dia e hora. `keep` mostra a opção de manter a agenda atual.
fn schedule_fields(ui: &mut Ui, form: &mut ScheduleForm, keep: bool) {
    egui::ComboBox::from_id_salt("agenda-tipo")
        .selected_text(KINDS.iter().find(|(k, _)| *k == form.kind).map(|(_, l)| *l).unwrap_or(""))
        .width(200.0)
        .show_ui(ui, |ui| {
            for (kind, label) in KINDS {
                if keep || kind != Kind::Keep {
                    ui.selectable_value(&mut form.kind, kind, label);
                }
            }
        });
    match form.kind {
        Kind::Weekly => {
            egui::ComboBox::from_id_salt("agenda-dia").selected_text(WEEKDAY_NAMES[form.weekday as usize % 7]).show_ui(ui, |ui| {
                for (index, day) in WEEKDAY_NAMES.iter().enumerate() {
                    ui.selectable_value(&mut form.weekday, index as u8, *day);
                }
            });
        }
        Kind::Monthly => {
            ui.label("dia");
            ui.add(egui::DragValue::new(&mut form.day).range(1..=31));
        }
        Kind::Interval => {
            ui.label("a cada");
            ui.add(egui::DragValue::new(&mut form.hours).range(1..=168));
            ui.label("horas");
        }
        Kind::Once => {
            ui.label("data");
            ui.add(egui::TextEdit::singleline(&mut form.date).margin(Margin::symmetric(10, 7)).hint_text("AAAA-MM-DD").desired_width(110.0));
        }
        _ => {}
    }
    if !matches!(form.kind, Kind::Keep | Kind::Interval) {
        ui.label("às");
        ui.add(egui::TextEdit::singleline(&mut form.time).margin(Margin::symmetric(10, 7)).hint_text("HH:MM").desired_width(60.0));
    }
}

const WEEKDAY_NAMES: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];

// ---------------------------------------------------------------------------------------------------------------
// Assistente "Nova rotina": bot e instrução, quando roda (chips de dia e de hora), prévia e criar.
// ---------------------------------------------------------------------------------------------------------------

const WIZARD_STEPS: [&str; 3] = ["O que fazer", "Quando", "Conferir"];
const DAY_CHIPS: [(&str, u8); 7] = [("Seg", 1), ("Ter", 2), ("Qua", 3), ("Qui", 4), ("Sex", 5), ("Sáb", 6), ("Dom", 0)];
const TIME_CHIPS: [&str; 6] = ["07:00", "08:00", "09:00", "12:00", "15:00", "18:00"];
const DAY_NAMES_SHORT: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];

/// O que o assistente pede à tela depois de um quadro.
pub(super) enum WizardOut {
    Nothing,
    Cancel,
    /// Rótulo do painel de alterações, pedido ao coordenador e dono da rotina.
    Create { label: String, text: String, owner: String },
}

/// Dias desde 1970 de uma data civil (algoritmo de Howard Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Minutos desde 1970 de `aaaa-mm-dd hh:mm[:ss]`.
fn stamp_minutes(stamp: &str) -> Option<i64> {
    let num = |range: std::ops::Range<usize>| stamp.get(range).and_then(|t| t.parse::<i64>().ok());
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d) * 1440 + num(11..13)? * 60 + num(14..16)?)
}

fn parse_hhmm(time: &str) -> Option<i64> {
    let (h, m) = time.split_once(':')?;
    let (h, m) = (h.trim().parse::<i64>().ok()?, m.trim().parse::<i64>().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// A próxima execução de uma agenda a partir de `now` (`aaaa-mm-dd hh:mm:ss`, hora local), em minutos desde 1970.
/// `None` quando a agenda ainda não é válida (hora ou data mal escrita) ou nunca acontece.
pub(super) fn next_run_minutes(form: &ScheduleForm, now: &str) -> Option<i64> {
    let now_min = stamp_minutes(now)?;
    let today = now_min.div_euclid(1440);
    match form.kind {
        Kind::Keep => None,
        Kind::Interval => (form.hours > 0).then(|| now_min + i64::from(form.hours) * 60),
        Kind::Once => {
            let at = stamp_minutes(&format!("{} {}", form.date, form.time))?;
            (at > now_min).then_some(at)
        }
        Kind::Daily | Kind::Weekdays | Kind::Weekly | Kind::Monthly => {
            let time = parse_hhmm(&form.time)?;
            (0..400).map(|offset| today + offset).find_map(|day| {
                let weekday = (day + 4).rem_euclid(7) as u8; // 1/1/1970 foi quinta-feira; 0 = domingo
                let matches = match form.kind {
                    Kind::Daily => true,
                    Kind::Weekdays => (1..=5).contains(&weekday),
                    Kind::Weekly => weekday == form.weekday,
                    _ => civil_from_days(day).2 == i64::from(form.day),
                };
                let at = day * 1440 + time;
                (matches && at > now_min).then_some(at)
            })
        }
    }
}

/// "hoje, 09:00", "amanhã, 09:00", "segunda, 09:30" ou "25/11, 09:00".
pub(super) fn describe_next_run(at: i64, now: &str) -> String {
    let today = stamp_minutes(now).unwrap_or(0).div_euclid(1440);
    let (day, minute) = (at.div_euclid(1440), at.rem_euclid(1440));
    let time = format!("{:02}:{:02}", minute / 60, minute % 60);
    match day - today {
        0 => format!("hoje, {time}"),
        1 => format!("amanhã, {time}"),
        2..=6 => format!("{}, {time}", DAY_NAMES_SHORT[(day + 4).rem_euclid(7) as usize]),
        _ => {
            let (_, m, d) = civil_from_days(day);
            format!("{d:02}/{m:02}, {time}")
        }
    }
}

/// O pedido que o modal "Nova rotina" já enviava: valida o nome, a instrução e a agenda e monta o texto para o bot
/// coordenador. Não envia nada.
pub(super) fn wizard_request(creator: &Creator, anchor: &str) -> std::result::Result<String, String> {
    if creator.name.trim().is_empty() || creator.instruction.trim().is_empty() {
        return Err("Preencha o nome e a instrução.".into());
    }
    match creator.form.to_value(anchor)? {
        None => Err("Escolha quando a rotina roda.".into()),
        Some(schedule) => Ok(create_request((&creator.bot.id, &creator.bot.name), &creator.name, &schedule, &creator.instruction)),
    }
}

/// Uma linha de chips que quebra; devolve o índice clicado.
fn chip_row(ui: &mut Ui, labels: &[(String, bool)]) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for (index, (label, on)) in labels.iter().enumerate() {
            if chip(ui, label, *on).clicked() {
                clicked = Some(index);
            }
        }
    });
    clicked
}

/// O corpo do assistente, no Início e na janela. Só mexe no `creator`; quem chama envia o pedido.
pub(super) fn wizard_ui(ui: &mut Ui, creator: &mut Creator, bots: &[BotInfo], coordinator: &str, now: &str) -> WizardOut {
    let mut out = WizardOut::Nothing;
    ui.horizontal_wrapped(|ui| {
        for (index, name) in WIZARD_STEPS.iter().enumerate() {
            let label = format!("{}  {name}", index + 1);
            if chip(ui, &label, creator.step as usize == index).clicked() && (index <= creator.step as usize || !creator.name.trim().is_empty()) {
                creator.step = index as u8;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if small_btn(ui, "Cancelar").clicked() {
                out = WizardOut::Cancel;
            }
        });
    });
    ui.add_space(8.0);
    match creator.step {
        0 => {
            ui.label(bold("Qual bot cuida disso?", 14.0, c_ink()));
            egui::ComboBox::from_id_salt("wiz-bot").selected_text(creator.bot.name.clone()).width(260.0).show_ui(ui, |ui| {
                for bot in bots {
                    if ui.selectable_label(bot.id == creator.bot.id, &bot.name).clicked() {
                        creator.bot = bot.clone();
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(bold("Nome da rotina", 14.0, c_ink()));
            ui.add(egui::TextEdit::singleline(&mut creator.name).margin(Margin::symmetric(10, 7)).hint_text("Ex.: Resumo diário de leads").desired_width(f32::INFINITY));
            ui.add_space(4.0);
            ui.label(bold("O que fazer em cada execução", 14.0, c_ink()));
            ui.add(
                egui::TextEdit::multiline(&mut creator.instruction)
                    .id(egui::Id::new("esteira-criar-instrucao"))
                    .hint_text("Escreva para alguém que não viu a conversa: o serviço, a conta, os passos, o que relatar e quando não relatar nada.")
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );
            let ready = !creator.name.trim().is_empty() && !creator.instruction.trim().is_empty();
            if !creator.error.is_empty() {
                ui.label(RichText::new(&creator.error).color(c_perigo()));
            }
            ui.add_space(6.0);
            if ui.add_enabled_ui(ready, |ui| primary(ui, "Próximo")).inner.clicked() {
                creator.error.clear();
                creator.step = 1;
            }
        }
        1 => {
            ui.label(bold("Em quais dias?", 14.0, c_ink()));
            let kind = creator.form.kind;
            let mut labels = vec![("Todo dia".to_owned(), kind == Kind::Daily), ("Dias úteis".to_owned(), kind == Kind::Weekdays)];
            labels.extend(DAY_CHIPS.iter().map(|(name, day)| ((*name).to_owned(), kind == Kind::Weekly && creator.form.weekday == *day)));
            labels.push(("Outro…".to_owned(), matches!(kind, Kind::Monthly | Kind::Interval | Kind::Once)));
            match chip_row(ui, &labels) {
                Some(0) => creator.form.kind = Kind::Daily,
                Some(1) => creator.form.kind = Kind::Weekdays,
                Some(index @ 2..=8) => {
                    creator.form.kind = Kind::Weekly;
                    creator.form.weekday = DAY_CHIPS[index - 2].1;
                }
                Some(_) => {
                    if !matches!(kind, Kind::Monthly | Kind::Interval | Kind::Once) {
                        creator.form.kind = Kind::Monthly;
                    }
                }
                None => {}
            }
            if matches!(creator.form.kind, Kind::Monthly | Kind::Interval | Kind::Once) {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| schedule_fields(ui, &mut creator.form, false));
            }
            if creator.form.kind != Kind::Interval {
                ui.add_space(6.0);
                ui.label(bold("A que horas?", 14.0, c_ink()));
                let labels: Vec<(String, bool)> = TIME_CHIPS.iter().map(|t| ((*t).to_owned(), creator.form.time == *t)).collect();
                if let Some(index) = chip_row(ui, &labels) {
                    creator.form.time = TIME_CHIPS[index].to_owned();
                }
                ui.horizontal(|ui| {
                    ui.label("ou digite");
                    ui.add(egui::TextEdit::singleline(&mut creator.form.time).margin(Margin::symmetric(10, 7)).hint_text("HH:MM").desired_width(70.0));
                });
            }
            ui.add_space(8.0);
            let next = next_run_minutes(&creator.form, now);
            let preview = match next {
                Some(at) => format!("Próxima execução: {}", describe_next_run(at, now)),
                None => "Próxima execução: complete a data e a hora (HH:MM).".to_owned(),
            };
            ui.label(RichText::new(preview).size(13.5).color(if next.is_some() { c_ink() } else { c_muted() }));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if secondary(ui, "Voltar").clicked() {
                    creator.step = 0;
                }
                if ui.add_enabled_ui(next.is_some(), |ui| primary(ui, "Próximo")).inner.clicked() {
                    creator.step = 2;
                }
            });
        }
        _ => {
            ui.label(display(creator.name.trim(), tipo::TITULO_SECAO, c_ink()));
            ui.label(RichText::new(format!("Bot: {}", creator.bot.name)).size(13.5));
            ui.label(RichText::new(format!("Quando: {}", describe_form(&creator.form))).size(13.5));
            if let Some(at) = next_run_minutes(&creator.form, now) {
                ui.label(RichText::new(format!("Próxima execução: {}", describe_next_run(at, now))).size(13.5));
            }
            ui.label(RichText::new(creator.instruction.trim()).size(12.5).color(c_muted()));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("{coordinator} recebe o pedido e cria a rotina com openbot.create_routine. Ela nasce ativa.")).size(12.5).color(c_muted()));
            if !creator.error.is_empty() {
                ui.label(RichText::new(&creator.error).color(c_perigo()));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if secondary(ui, "Voltar").clicked() {
                    creator.step = 1;
                }
                if primary(ui, "Criar rotina").clicked() {
                    let anchor = format!("{}-03:00", now.replace(' ', "T"));
                    match wizard_request(creator, &anchor) {
                        Err(error) => creator.error = error,
                        Ok(text) => {
                            let label = format!("Criar “{}” em {}", creator.name.trim(), creator.bot.name);
                            out = WizardOut::Create { label, text, owner: creator.bot.id.clone() };
                        }
                    }
                }
            });
        }
    }
    out
}

/// A agenda do formulário em palavras: "Dias úteis às 09:00".
fn describe_form(form: &ScheduleForm) -> String {
    let at = format!("às {}", form.time);
    match form.kind {
        Kind::Daily => format!("Todo dia {at}"),
        Kind::Weekdays => format!("Dias úteis {at}"),
        Kind::Weekly => format!("Toda {} {at}", DAY_NAMES_SHORT[form.weekday as usize % 7]),
        Kind::Monthly => format!("Todo dia {} do mês {at}", form.day),
        Kind::Interval => format!("A cada {} horas", form.hours),
        Kind::Once => format!("Uma vez, em {} {at}", form.date),
        Kind::Keep => "Agenda atual".into(),
    }
}
