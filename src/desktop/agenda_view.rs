//! Automações do Rizoma (janela Automações e aba "Bots e automações"): lista única com estado, próxima e última
//! execução, resultado, executar agora, pausar/retomar, editar, duplicar, histórico com a saída e criação por modelos
//! prontos ou formulário. A conferência roda numa thread própria a cada 20 s; a janela só recebe o que venceu e dispara
//! pelo caminho normal (`dispatch_turn`), na conversa escolhida ou numa conversa nova copiada dela.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/settings/ScheduledTasksSettings.tsx` (campos do formulário, modos da conversa, estados).

use super::agentico::{mint_button, outline_button};
use super::icones::Icon;
use super::*;
use crate::agenda::{self, Agendado, Disparo, Execucao, Freq, Gatilho, Status};
use crate::threads::{Message, Role};

pub(super) enum Msg {
    Fire(Disparo),
    Synced(std::result::Result<(), String>),
}

/// Tipo de agenda no formulário.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Diaria,
    Semanal,
    Intervalo,
    Data,
    Cron,
}

const KINDS: [(Kind, &str); 5] = [
    (Kind::Diaria, "Todo dia"),
    (Kind::Semanal, "Dias da semana"),
    (Kind::Intervalo, "A cada N minutos"),
    (Kind::Data, "Uma vez, numa data"),
    (Kind::Cron, "Cron"),
];
const DIAS: [&str; 7] = ["D", "S", "T", "Q", "Q", "S", "S"];
const DIAS_NOME: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];

/// O formulário de criar ou editar uma automação.
#[derive(Clone, Debug)]
pub(super) struct Form {
    pub item: Agendado,
    pub editing: bool,
    pub kind: Kind,
    pub time: String,
    pub date: String,
    pub cron: String,
    pub error: String,
}

impl Form {
    pub(super) fn new(thread: String) -> Self {
        let item = Agendado { thread, hour: 8, minute: 0, enabled: true, weekdays: vec![1, 2, 3, 4, 5], ..Default::default() };
        Self::from_item(item, false)
    }

    pub(super) fn from_item(item: Agendado, editing: bool) -> Self {
        let kind = match item.freq() {
            Freq::Diaria => Kind::Diaria,
            Freq::Semanal(_) => Kind::Semanal,
            Freq::Intervalo(_) => Kind::Intervalo,
            Freq::Data(_) => Kind::Data,
            Freq::Cron(_) => Kind::Cron,
        };
        let offset = crate::ledger::local_offset_secs();
        let date = if item.once_ms > 0 {
            let (y, m, d, ..) = agenda::civil(item.once_ms + offset * 1000);
            format!("{d:02}/{m:02}/{y}")
        } else {
            String::new()
        };
        let time = format!("{:02}:{:02}", item.hour, item.minute);
        let cron = item.cron.clone();
        let mut item = item;
        if item.weekdays.is_empty() {
            item.weekdays = if item.weekdays_only { vec![1, 2, 3, 4, 5] } else { vec![1, 2, 3, 4, 5] };
        }
        Self { item, editing, kind, time, date, cron, error: String::new() }
    }

    /// Valida e monta a automação. `now_ms` e `offset_secs` só para a data única e a primeira contagem.
    pub(super) fn build(&self, now_ms: i64, offset_secs: i64) -> std::result::Result<Agendado, String> {
        let mut a = self.item.clone();
        a.prompt = a.prompt.trim().to_owned();
        a.name = a.name.trim().to_owned();
        a.model = a.model.trim().to_owned();
        if a.prompt.is_empty() {
            return Err("Escreva a instrução que vai rodar.".into());
        }
        if a.thread.is_empty() {
            return Err("Escolha a conversa (agente, pasta e acesso vêm dela).".into());
        }
        a.weekdays_only = false;
        a.every_minutes = 0;
        a.once_ms = 0;
        a.cron.clear();
        if self.kind != Kind::Intervalo && self.kind != Kind::Cron {
            let (h, m) = parse_time(&self.time).ok_or("Horário inválido: use 07:30 ou 7h30.")?;
            (a.hour, a.minute) = (h, m);
        }
        match self.kind {
            Kind::Diaria => a.weekdays.clear(),
            Kind::Semanal => {
                a.weekdays.sort_unstable();
                a.weekdays.dedup();
                if a.weekdays.is_empty() {
                    return Err("Marque pelo menos um dia da semana.".into());
                }
                if a.weekdays.len() == 7 {
                    a.weekdays.clear();
                }
            }
            Kind::Intervalo => {
                a.weekdays.clear();
                a.every_minutes = self.item.every_minutes.clamp(5, 1440);
            }
            Kind::Data => {
                a.weekdays.clear();
                a.closed_too = false;
                let at = agenda::parse_date(&self.date, a.hour, a.minute, now_ms, offset_secs).ok_or("Data inválida: use 25/12/2026.")?;
                if at <= now_ms {
                    return Err("Essa data e hora já passaram.".into());
                }
                a.once_ms = at;
            }
            Kind::Cron => {
                let cron = agenda::Cron::parse(&self.cron)?;
                a.cron = cron.canonical();
                a.weekdays.clear();
                if let (Some(hour), Some(minute)) = (cron.single_hour(), cron.single_minute()) {
                    (a.hour, a.minute) = (hour, minute);
                }
                if a.closed_too && cron.windows_days().is_none() {
                    return Err("Essa expressão cron não cabe no Agendador do Windows. Desmarque «app fechado» para rodá-la com o app aberto.".into());
                }
            }
        }
        if !a.new_thread {
            a.worktree = false;
            a.cli.clear();
        } else {
            a.fresh_session = false;
        }
        Ok(a)
    }
}

pub(super) struct AgendaUi {
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    started: bool,
    pub form: Option<Form>,
    note: String,
    /// A lista lida e a data do arquivo: o painel aberto não relê o arquivo a cada quadro.
    cache: Option<(Option<std::time::SystemTime>, Vec<Agendado>)>,
    pub loads: usize,
    /// Pasta da agenda nos testes de interface (o app de teste roda sem pasta local).
    pub dir_override: Option<PathBuf>,
    /// A automação com o histórico aberto.
    pub history: Option<String>,
    /// Execuções em andamento: (automação, início, conversa).
    pub active: Vec<(String, i64, String)>,
    adopted: bool,
    /// Vazio = todos os projetos.
    project_filter: String,
    issue_title: String,
    issue_body: String,
    issue_url: String,
    issue_note: String,
    issue_filter: crate::contratos::issues::ListState,
    issue_open: Option<String>,
    issue_comment: String,
}

impl AgendaUi {
    /// A lista do arquivo; só relê (e reanalisa) quando a data do arquivo mudou.
    pub(super) fn list(&mut self, path: &std::path::Path) -> Vec<Agendado> {
        let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some((seen, list)) = &self.cache
            && *seen == stamp
        {
            return list.clone();
        }
        let list = agenda::load(path);
        self.loads += 1;
        self.cache = Some((stamp, list.clone()));
        list
    }
}

impl Default for AgendaUi {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            started: false,
            form: None,
            note: String::new(),
            cache: None,
            loads: 0,
            dir_override: None,
            history: None,
            active: Vec::new(),
            adopted: false,
            project_filter: String::new(),
            issue_title: String::new(),
            issue_body: String::new(),
            issue_url: String::new(),
            issue_note: String::new(),
            issue_filter: crate::contratos::issues::ListState::Open,
            issue_open: None,
            issue_comment: String::new(),
        }
    }
}

/// "7", "07:30", "7h30" → (hora, minuto).
pub(super) fn parse_time(text: &str) -> Option<(u8, u8)> {
    let t = text.trim().to_lowercase().replace('h', ":");
    let (h, m) = match t.split_once(':') {
        Some((h, m)) => (h.trim(), if m.trim().is_empty() { "0" } else { m.trim() }),
        None => (t.as_str(), "0"),
    };
    let (h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// A célula "Próxima" da tabela.
pub(super) fn next_label(a: &Agendado, now_ms: i64, offset_secs: i64) -> String {
    if !a.enabled {
        return "pausada".into();
    }
    match a.next_run(now_ms, offset_secs) {
        Some(t) if t <= now_ms + 30_000 => "agora".into(),
        Some(t) => agenda::when_label(t, now_ms, offset_secs),
        None => "—".into(),
    }
}

/// O estado de uma execução, na cor do tema.
fn status_color(status: Status) -> Color32 {
    match status {
        Status::Ok => crate::tema::c_add_fg(),
        Status::Falhou | Status::Perdida | Status::Interrompida => crate::tema::c_del_fg(),
        Status::Rodando => crate::tema::c_link(),
        Status::Pulada => c_muted(),
    }
}

fn now_ms() -> i64 {
    crate::threads::now_ms() as i64
}

/// O resultado de um turno terminado: estado e texto da última resposta do agente.
pub(super) fn turn_result(thread: &Thread) -> Option<(Status, String)> {
    let last = thread.messages.iter().rev().find(|m| m.role == Role::Agent)?;
    match last.ok {
        None => None,
        Some(ok) => Some((if ok { Status::Ok } else { Status::Falhou }, last.text.clone())),
    }
}

enum Acao {
    Toggle(String, bool),
    RunNow(String),
    Edit(String),
    Duplicate(String),
    Remove(String),
    History(String),
    Open(String),
    Template(usize),
    New,
}

impl Desktop {
    fn agenda_dir(&self) -> Option<PathBuf> {
        self.agenda.dir_override.clone().or_else(|| self.local.as_ref().map(|l| l.data_path("")))
    }

    fn agenda_path(&self) -> Option<PathBuf> {
        self.agenda_dir().map(|d| d.join(agenda::FILE))
    }

    /// Grava uma alteração na automação `id` partindo do disco (nunca da lista em cache).
    fn agenda_modify(&mut self, id: &str, change: impl FnOnce(&mut Agendado)) {
        let Some(path) = self.agenda_path() else { return };
        if let Err(error) = agenda::modify(&path, id, change) {
            self.agenda.note = format!("Não consegui gravar a agenda: {error}");
        }
        self.agenda.cache = None;
    }

    fn record_run(&mut self, id: &str, run: Execucao) {
        if run.status == Status::Rodando {
            self.agenda.active.push((id.to_owned(), run.at_ms, run.thread.clone()));
        }
        self.agenda_modify(id, |a| a.push_run(run));
    }

    /// Liga a conferência e o carimbo de vida (uma vez), dispara o que venceu e fecha as execuções que terminaram.
    pub(super) fn poll_agenda(&mut self, ctx: &egui::Context) {
        if !self.agenda.started
            && self.local.is_some()
            && let Some(dir) = self.agenda_dir()
        {
            self.agenda.started = true;
            agenda::start_heartbeat(dir.clone());
            let (tx, wake) = (self.agenda.tx.clone(), ctx.clone());
            let offset = crate::ledger::local_offset_secs();
            let _ = thread::Builder::new().name("agenda".into()).spawn(move || {
                loop {
                    for fire in agenda::collect_runs(&dir, now_ms(), offset) {
                        if tx.send(Msg::Fire(fire)).is_err() {
                            return;
                        }
                        wake.request_repaint();
                    }
                    std::thread::sleep(std::time::Duration::from_secs(20));
                }
            });
        }
        #[cfg(feature = "preview")]
        if !self.agenda.adopted {
            // Capturas da documentação: RIZOMA_PREVIEW_AUTOMACAO=form, modelo ou historico:<id>.
            match std::env::var("RIZOMA_PREVIEW_AUTOMACAO").ok().as_deref() {
                Some("form") => self.agenda.form = Some(Form::new(self.default_automation_thread())),
                Some("editar") => {
                    if let Some(item) = self.agenda_path().map(|p| agenda::load(&p)).and_then(|l| l.into_iter().next()) {
                        self.agenda.form = Some(Form::from_item(item, true));
                    }
                }
                Some(other) if other.starts_with("historico:") => self.agenda.history = Some(other["historico:".len()..].to_owned()),
                _ => {}
            }
        }
        self.adopt_runs();
        while let Ok(msg) = self.agenda.rx.try_recv() {
            match msg {
                Msg::Fire(fire) => self.fire_automation(ctx, fire),
                Msg::Synced(Err(error)) => self.agenda.note = error,
                Msg::Synced(Ok(())) => {}
            }
        }
        self.finish_runs();
    }

    /// Ao abrir: as execuções gravadas como "rodando" voltam a ser acompanhadas se a conversa existe (o executor
    /// continua o turno com o app fechado); sem a conversa, viram "interrompida".
    fn adopt_runs(&mut self) {
        if self.agenda.adopted {
            return;
        }
        let Some(path) = self.agenda_path() else { return };
        self.agenda.adopted = true;
        if !path.exists() {
            return;
        }
        let known: Vec<String> = self.threads.iter().map(|t| t.id.clone()).collect();
        let mut adopt = Vec::new();
        let _ = agenda::update(&path, |list| {
            for a in list.iter_mut() {
                for run in a.runs.iter_mut().filter(|r| r.status == Status::Rodando) {
                    if known.contains(&run.thread) {
                        adopt.push((a.id.clone(), run.at_ms, run.thread.clone()));
                    } else {
                        run.status = Status::Interrompida;
                        run.end_ms = now_ms();
                        run.output = "O Rizoma fechou antes do fim do turno.".into();
                    }
                }
            }
        });
        self.agenda.active.extend(adopt);
        self.agenda.cache = None;
    }

    /// Fecha no histórico as execuções cujo turno terminou, com o estado e o trecho da resposta.
    pub(super) fn finish_runs(&mut self) {
        if self.agenda.active.is_empty() {
            return;
        }
        let now = now_ms();
        let mut done = Vec::new();
        for (i, (id, at, thread)) in self.agenda.active.iter().enumerate() {
            let result = match self.thread_index(thread) {
                None => Some((Status::Falhou, "A conversa foi removida.".to_owned())),
                Some(_) if self.runs.contains_key(thread) => None,
                Some(index) => match turn_result(&self.threads[index]) {
                    Some(result) => Some(result),
                    // Sem turno vivo e sem resposta há 15 min: o turno não vai mais terminar.
                    None if now - at > 15 * 60_000 => Some((Status::Interrompida, "O turno parou sem resposta.".to_owned())),
                    None => None,
                },
            };
            if let Some((status, output)) = result {
                done.push((i, id.clone(), *at, status, output));
            }
        }
        for (i, id, at, status, output) in done.into_iter().rev() {
            self.agenda.active.remove(i);
            let name = self.agenda.cache.as_ref().and_then(|(_, l)| l.iter().find(|a| a.id == id)).map(|a| a.title()).unwrap_or_else(|| "Automação".into());
            self.notice(format!("Automação «{name}»: {}.", status.label()), status != Status::Ok);
            self.agenda_modify(&id, |a| {
                a.finish_run(at, now, status, &output);
            });
        }
    }

    /// Dispara uma automação: na própria conversa ou numa conversa nova copiada dela (opcionalmente numa worktree).
    pub(super) fn fire_automation(&mut self, ctx: &egui::Context, fire: Disparo) {
        let Disparo { item, trigger } = fire;
        let now = now_ms();
        let Some(base) = self.thread_index(&item.thread) else {
            self.record_run(&item.id, Execucao { at_ms: now, end_ms: now, status: Status::Falhou, trigger, output: "A conversa base não existe mais. Edite a automação e escolha outra.".into(), ..Default::default() });
            return;
        };
        if !item.new_thread {
            let id = self.threads[base].id.clone();
            if self.runs.contains_key(&id) || self.threads[base].running() || !self.threads[base].queue.is_empty() {
                // Como no T3: a ocorrência é pulada, sem enfileirar cópias do pedido.
                self.note_thread(base, format!("Automação «{}» pulada: a conversa estava ocupada com outro turno.", item.title()));
                self.record_run(&item.id, Execucao { at_ms: now, end_ms: now, status: Status::Pulada, trigger, thread: id, output: "A conversa estava ocupada com outro turno.".into() });
                if trigger == Gatilho::Manual {
                    self.notice("A conversa está ocupada com outro turno. Tente quando ele terminar.", true);
                }
                return;
            }
            if !item.model.is_empty() {
                self.threads[base].model = item.model.clone();
            }
            if item.fresh_session {
                self.threads[base].session = None;
                self.note_thread(base, format!("Automação «{}»: sessão nova do agente.", item.title()));
            }
            self.note_thread(base, format!("Automação «{}» disparada pelo Rizoma ({}).", item.title(), trigger.label()));
            self.record_run(&item.id, Execucao { at_ms: now, status: Status::Rodando, trigger, thread: id, ..Default::default() });
            self.dispatch_turn(ctx, base, item.prompt.clone(), Vec::new(), Vec::new());
            return;
        }
        let id = format!("t{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id());
        self.record_run(&item.id, Execucao { at_ms: now, status: Status::Rodando, trigger, thread: id.clone(), ..Default::default() });
        if item.worktree {
            let cwd = self.threads[base].cwd.clone();
            let base_id = self.threads[base].id.clone();
            let (wt_id, wake) = (id.clone(), ctx.clone());
            self.background(ctx, move || crate::worktree::create(std::path::Path::new(&cwd), &wt_id).map(|p| p.to_string_lossy().into_owned()), move |d, result| match (result, d.thread_index(&base_id)) {
                (Ok(path), Some(base)) => d.start_automation_thread(&wake, base, &item, trigger, id, Some(path), now),
                (Err(error), _) => {
                    d.agenda_modify(&item.id, |a| {
                        a.finish_run(now, now_ms(), Status::Falhou, &format!("Não consegui criar a worktree: {error}"));
                    });
                    d.agenda.active.retain(|(_, at, t)| !(*at == now && *t == id));
                }
                (Ok(_), None) => {}
            });
            return;
        }
        self.start_automation_thread(ctx, base, &item, trigger, id, None, now);
    }

    /// A conversa nova de uma execução: mesmo agente, pasta, acesso e modo da conversa base, sem o histórico dela.
    #[allow(clippy::too_many_arguments)]
    fn start_automation_thread(&mut self, ctx: &egui::Context, base: usize, item: &Agendado, trigger: Gatilho, id: String, worktree: Option<String>, now: i64) {
        let stamp = crate::local::now_stamp();
        let mut t = self.threads[base].clone();
        t.id = id;
        t.title = format!("{} · {}", item.title(), agenda::when_label(now, now, crate::ledger::local_offset_secs()));
        t.titled = true;
        t.messages.clear();
        t.session = None;
        t.queue.clear();
        t.notice_next.clear();
        t.watch_pr.clear();
        t.watch_fix = false;
        t.watch_seen.clear();
        t.pinned = false;
        t.archived = false;
        t.forked_from.clear();
        t.group.clear();
        t.import_metadata = None;
        (t.adds, t.dels) = (0, 0);
        t.worktree_from.clear();
        if let Some(path) = worktree {
            t.worktree_from = std::mem::replace(&mut t.cwd, path);
        }
        if !item.cli.is_empty() && t.target.label() != item.cli {
            // Outro agente: a conversa nova fala com o CLI escolhido (sem a conta do Claude da base).
            t.target = Target::Cli { label: item.cli.clone() };
            t.account.clear();
            t.model.clear();
            t.effort.clear();
        }
        if !item.model.is_empty() {
            t.model = item.model.clone();
        }
        (t.created, t.updated) = (stamp.clone(), stamp.clone());
        t.messages.push(Message { role: Role::Note, text: format!("Criada pela automação «{}» ({}).", item.title(), trigger.label()), ok: Some(true), at: stamp, ..Default::default() });
        self.threads.push(t);
        let index = self.threads.len() - 1;
        self.save_threads();
        self.dispatch_turn(ctx, index, item.prompt.clone(), Vec::new(), Vec::new());
    }

    fn sync_task(&self, ctx: &egui::Context, item: Agendado, remove: bool) {
        let (tx, wake) = (self.agenda.tx.clone(), ctx.clone());
        let exe = std::env::current_exe().unwrap_or_default();
        thread::spawn(move || {
            let result = if remove {
                agenda::remove_windows_task(&item.id);
                Ok(())
            } else {
                agenda::sync_windows_task(&item, &exe)
            };
            let _ = tx.send(Msg::Synced(result));
            wake.request_repaint();
        });
    }

    /// Na janela Automações: a área do Rizoma e, abaixo, o título das rotinas dos bots do OpenBot.
    pub(super) fn agenda_section(&mut self, ui: &mut Ui) {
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

    /// A área de automações: cabeçalho, tabela, histórico aberto e o formulário.
    pub(super) fn agenda_area(&mut self, ui: &mut Ui) {
        let Some(path) = self.agenda_path() else { return };
        let ctx = ui.ctx().clone();
        let now = now_ms();
        let offset = crate::ledger::local_offset_secs();
        let list = self.agenda.list(&path);
        let mut acoes: Vec<Acao> = Vec::new();
        ui.horizontal(|ui| {
            ui.label(display("Automações do Rizoma", 18.0, c_ink())).on_hover_text("Turnos do próprio Rizoma no horário, com o app aberto. Nada roda sem você criar.");
            let active = list.iter().filter(|a| a.enabled).count();
            if !list.is_empty() {
                ui.label(RichText::new(format!("{active} ativas de {}", list.len())).size(12.5).color(c_muted()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if self.agenda.form.is_none() {
                    if mint_button(ui, Icon::Plus, "Nova automação").clicked() {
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
                }
            });
        });
        ui.add_space(6.0);
        if self.agenda.form.is_some() {
            self.automation_form(ui, &path, &ctx);
            ui.add_space(8.0);
        }
        if list.is_empty() && self.agenda.form.is_none() {
            gravuras::vazio(ui, gravuras::Placa::Mao, RichText::new("Nenhuma automação ainda. Comece por um modelo:").size(13.0).color(c_ink()));
            for (i, m) in agenda::MODELOS.iter().enumerate() {
                ui.horizontal(|ui| {
                    if small_btn(ui, "Usar").clicked() {
                        acoes.push(Acao::Template(i));
                    }
                    ui.label(RichText::new(m.name).size(13.0).color(c_ink()));
                    let mut demo = Agendado::default();
                    m.apply(&mut demo);
                    ui.label(RichText::new(demo.describe_at(offset)).size(12.5).color(c_muted()));
                });
            }
        }
        let projects: Vec<String> = {
            let mut seen = Vec::new();
            for item in &list {
                if !item.project.is_empty() && !seen.contains(&item.project) {
                    seen.push(item.project.clone());
                }
            }
            seen
        };
        if projects.len() > 1 {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Projeto").size(12.5).color(c_muted()));
                let shown = if self.agenda.project_filter.is_empty() { "Todos".to_owned() } else { self.agenda.project_filter.clone() };
                egui::ComboBox::from_id_salt("automacao-projeto").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.agenda.project_filter, String::new(), "Todos");
                    for project in &projects {
                        ui.selectable_value(&mut self.agenda.project_filter, project.clone(), project);
                    }
                });
            });
            ui.add_space(4.0);
        } else {
            self.agenda.project_filter.clear();
        }
        let shown = agenda::of_project(&list, &self.agenda.project_filter).into_iter().cloned().collect::<Vec<_>>();
        if !shown.is_empty() {
            self.automation_table(ui, &shown, now, offset, &mut acoes);
        }
        if !self.agenda.note.is_empty() {
            ui.label(RichText::new(&self.agenda.note).size(12.0).color(crate::tema::c_del_fg()));
        }
        for acao in acoes {
            self.apply_acao(&ctx, &list, acao, now);
        }
    }

    fn issues_section(&mut self, ui: &mut Ui) {
        let Some(dir) = self.agenda_dir() else { return };
        let path = dir.join(crate::contratos::issues::FILE);
        let mut list = crate::contratos::issues::load(&path);
        let now = now_ms();
        ui.label(display("Issues", 18.0, c_ink()));
        ui.label(RichText::new("Quadro local. Uma URL do Linear entra como ficha, sem chamar a API.").size(12.5).color(c_muted()));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (label, state) in [("Abertas", crate::contratos::issues::ListState::Open), ("Fechadas", crate::contratos::issues::ListState::Closed), ("Todas", crate::contratos::issues::ListState::All)] {
                if ui.selectable_label(self.agenda.issue_filter == state, label).clicked() {
                    self.agenda.issue_filter = state;
                }
            }
        });
        ui.add_space(4.0);
        let shown: Vec<crate::contratos::issues::Issue> = crate::contratos::issues::list_filtered(&list, self.agenda.issue_filter).into_iter().cloned().collect();
        if shown.is_empty() {
            ui.label(RichText::new("Nenhuma issue nesta lista.").size(12.5).color(c_muted()));
        }
        let mut changed = false;
        for issue in &shown {
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                ui.label(RichText::new(&issue.key).size(12.5).color(c_muted()));
                ui.label(RichText::new(&issue.title).size(13.0).color(c_ink()));
                ui.label(RichText::new(&issue.state).size(12.0).color(c_muted()));
                let toggle = if issue.category == crate::contratos::issues::Category::Open { "Fechar" } else { "Reabrir" };
                if small_btn(ui, toggle).clicked() {
                    let next = if issue.category == crate::contratos::issues::Category::Open {
                        crate::contratos::issues::Category::Closed
                    } else {
                        crate::contratos::issues::Category::Open
                    };
                    changed = crate::contratos::issues::set_category(&mut list, &issue.key, next, now);
                }
                if small_btn(ui, "Comentário").clicked() {
                    self.agenda.issue_open = Some(issue.key.clone());
                }
            });
            if self.agenda.issue_open.as_deref() == Some(issue.key.as_str()) {
                ui.indent(("issue", &issue.key), |ui| {
                    if issue.body.is_empty() {
                        ui.label(RichText::new("Sem descrição.").size(12.0).color(c_muted()));
                    } else {
                        ui.label(RichText::new(&issue.body).size(12.5).color(c_ink()));
                    }
                    for comment in &issue.comments {
                        ui.label(RichText::new(format!("· {}", comment.body)).size(12.0).color(c_muted()));
                    }
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.agenda.issue_comment).hint_text("Comentário").desired_width(280.0));
                        if small_btn(ui, "Publicar").clicked() {
                            match crate::contratos::issues::comment(&mut list, &issue.key, &self.agenda.issue_comment, now) {
                                Ok(()) => {
                                    self.agenda.issue_comment.clear();
                                    self.agenda.issue_note.clear();
                                    changed = true;
                                }
                                Err(error) => self.agenda.issue_note = error,
                            }
                        }
                    });
                });
            }
        }
        ui.add_space(6.0);
        ui.label(bold("Nova issue", 13.5, c_ink()));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.agenda.issue_title).hint_text("Título").desired_width(220.0));
            ui.add(egui::TextEdit::singleline(&mut self.agenda.issue_url).hint_text("https://linear.app/espaço/issue/EQUIPE-1").desired_width(320.0));
        });
        ui.add(egui::TextEdit::multiline(&mut self.agenda.issue_body).hint_text("Descrição").desired_rows(2).desired_width(ui.available_width()));
        if small_btn(ui, "Criar issue").clicked() {
            let thread = self.default_automation_thread();
            let project = self.thread_index(&thread).map(|i| self.threads[i].project.clone()).unwrap_or_default();
            match crate::contratos::issues::create(&mut list, &self.agenda.issue_title, &self.agenda.issue_body, &self.agenda.issue_url, &thread, &project, now) {
                Ok(_) => {
                    self.agenda.issue_title.clear();
                    self.agenda.issue_body.clear();
                    self.agenda.issue_url.clear();
                    self.agenda.issue_note.clear();
                    changed = true;
                }
                Err(error) => self.agenda.issue_note = error,
            }
        }
        if !self.agenda.issue_note.is_empty() {
            ui.label(RichText::new(&self.agenda.issue_note).size(12.0).color(crate::tema::c_del_fg()));
        }
        if changed {
            if let Err(error) = crate::contratos::issues::save(&path, &list) {
                self.agenda.issue_note = format!("Não consegui gravar as issues: {error}");
            }
        }
    }

    fn automation_table(&mut self, ui: &mut Ui, list: &[Agendado], now: i64, offset: i64, acoes: &mut Vec<Acao>) {
        let width = ui.available_width();
        let (next_w, last_w, actions_w) = (118.0_f32, 170.0_f32, 158.0_f32);
        let name_w = (width - 30.0 - next_w - last_w - actions_w - 24.0).max(140.0);
        let line = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
        };
        {
            let (head, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
            let item_spacing = ui.spacing().item_spacing.x;
            let mut x = head.left() + 22.0 + item_spacing + 4.0 + item_spacing;
            for (text, w) in [("Automação", name_w), ("Próxima", next_w), ("Última", last_w)] {
                ui.painter().text(pos2(x, head.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), c_muted());
                x += w + item_spacing;
            }
        }
        line(ui);
        for a in list {
            ui.horizontal(|ui| {
                ui.set_min_height(40.0);
                let mut on = a.enabled;
                let hint = if a.enabled { "Pausar" } else { "Retomar" };
                let toggle = labeled(ui.add_sized([22.0, 22.0], egui::Checkbox::without_text(&mut on)), hint).on_hover_text(hint);
                if toggle.changed() {
                    acoes.push(Acao::Toggle(a.id.clone(), on));
                }
                ui.add_space(4.0);
                ui.allocate_ui_with_layout(vec2(name_w, 36.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(name_w);
                    let title = ui.add(egui::Label::new(bold(a.title(), 13.5, if a.enabled { c_ink() } else { c_muted() })).truncate().sense(Sense::click()));
                    if title.on_hover_text("Ver o histórico").clicked() {
                        acoes.push(Acao::History(a.id.clone()));
                    }
                    let place = match self.thread_index(&a.thread) {
                        Some(i) => {
                            let t = &self.threads[i];
                            let base = if t.title.trim().is_empty() { "conversa sem título" } else { t.title.as_str() };
                            if a.new_thread { format!("conversa nova de «{base}»{}{}", if a.cli.is_empty() { String::new() } else { format!(" com {}", a.cli) }, if a.worktree { " · worktree" } else { "" }) } else if a.fresh_session { format!("em «{base}», sessão nova") } else { format!("em «{base}»") }
                        }
                        None => "conversa removida".into(),
                    };
                    let project = if a.project.is_empty() { String::new() } else { format!(" · {}", a.project) };
                    ui.add(egui::Label::new(RichText::new(format!("{} · {place}{project}", a.describe_at(offset))).size(12.0).color(c_muted())).truncate());
                });
                ui.allocate_ui_with_layout(vec2(next_w, 36.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_width(next_w);
                    ui.add(egui::Label::new(RichText::new(next_label(a, now, offset)).size(12.5).color(c_ink())).truncate());
                });
                ui.allocate_ui_with_layout(vec2(last_w, 36.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(last_w);
                    match a.last_run() {
                        Some(run) => {
                            let r = ui.add(egui::Label::new(RichText::new(run.status.label()).size(12.5).color(status_color(run.status))).sense(Sense::click()));
                            let r = if run.output.is_empty() { r } else { r.on_hover_text(&run.output) };
                            if r.clicked() {
                                acoes.push(Acao::History(a.id.clone()));
                            }
                            ui.label(RichText::new(agenda::when_label(run.at_ms, now, offset)).size(12.0).color(c_muted()));
                        }
                        None => {
                            ui.label(RichText::new("nunca rodou").size(12.5).color(c_muted()));
                        }
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (more_rect, more) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                    if more.hovered() {
                        ui.painter().rect_filled(more_rect, CONTROL_RADIUS - 2, c_line().gamma_multiply(0.6));
                    }
                    super::icones::icon(ui.painter(), Rect::from_center_size(more_rect.center(), Vec2::splat(14.0)), Icon::More, c_ink());
                    let more = labeled(more, "Mais ações").on_hover_text("Editar, duplicar, histórico, remover");
                    egui::Popup::menu(&more).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                        ui.set_min_width(170.0);
                        for (label, acao) in [
                            ("Editar", Acao::Edit(a.id.clone())),
                            ("Duplicar", Acao::Duplicate(a.id.clone())),
                            (if self.agenda.history.as_deref() == Some(a.id.as_str()) { "Fechar o histórico" } else { "Histórico" }, Acao::History(a.id.clone())),
                            ("Remover", Acao::Remove(a.id.clone())),
                        ] {
                            if ui.button(label).clicked() {
                                acoes.push(acao);
                                ui.close();
                            }
                        }
                    });
                    let running = self.agenda.active.iter().any(|(id, ..)| id == &a.id);
                    if running {
                        ui.spinner().on_hover_text("Rodando agora");
                    } else if small_btn(ui, "Executar agora").clicked() {
                        acoes.push(Acao::RunNow(a.id.clone()));
                    }
                });
            });
            if self.agenda.history.as_deref() == Some(a.id.as_str()) {
                self.history_rows(ui, a, now, offset, acoes);
            }
            line(ui);
        }
    }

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

    fn apply_acao(&mut self, ctx: &egui::Context, list: &[Agendado], acao: Acao, now: i64) {
        let find = |id: &str| list.iter().find(|a| a.id == id).cloned();
        match acao {
            Acao::New => self.agenda.form = Some(Form::new(self.default_automation_thread())),
            Acao::Template(i) => {
                let mut form = Form::new(self.default_automation_thread());
                agenda::MODELOS[i].apply(&mut form.item);
                let kind = Form::from_item(form.item.clone(), false).kind;
                form.kind = kind;
                form.time = format!("{:02}:{:02}", form.item.hour, form.item.minute);
                if form.item.weekdays.is_empty() {
                    form.item.weekdays = vec![1, 2, 3, 4, 5];
                }
                self.agenda.form = Some(form);
            }
            Acao::Toggle(id, on) => {
                let mut changed = None;
                // Retomar não dispara o horário que passou enquanto estava pausada.
                self.agenda_modify(&id, |a| {
                    a.enabled = on;
                    if on {
                        a.last_ms = a.last_ms.max(now);
                    }
                    changed = Some(a.clone());
                });
                if let Some(item) = changed {
                    self.sync_task(ctx, item, false);
                }
            }
            Acao::RunNow(id) => {
                if let Some(item) = find(&id) {
                    self.fire_automation(ctx, Disparo { item, trigger: Gatilho::Manual });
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
                    self.notice("Automação duplicada (pausada). Edite e ligue quando quiser.", false);
                }
            }
            Acao::Remove(id) => {
                if let Some(path) = self.agenda_path() {
                    let mut gone = None;
                    let _ = agenda::update(&path, |list| {
                        if let Some(i) = list.iter().position(|a| a.id == id) {
                            gone = Some(list.remove(i));
                        }
                    });
                    self.agenda.cache = None;
                    if let Some(item) = gone {
                        self.sync_task(ctx, item, true);
                        self.notice("Automação removida.", false);
                    }
                }
            }
            Acao::History(id) => {
                self.agenda.history = if self.agenda.history.as_deref() == Some(id.as_str()) { None } else { Some(id) };
            }
            Acao::Open(thread) => {
                self.current = Some(thread);
                self.page = Page::Home;
            }
        }
    }

    /// A conversa sugerida no formulário: a aberta, senão a mais recente não arquivada.
    fn default_automation_thread(&self) -> String {
        if let Some(current) = &self.current
            && self.thread_index(current).is_some()
        {
            return current.clone();
        }
        self.threads.iter().filter(|t| !t.archived).max_by(|a, b| a.updated.cmp(&b.updated)).map(|t| t.id.clone()).unwrap_or_default()
    }

    fn automation_form(&mut self, ui: &mut Ui, path: &std::path::Path, ctx: &egui::Context) {
        let Some(mut form) = self.agenda.form.take() else { return };
        let mut close = false;
        let mut save = false;
        let offset = crate::ledger::local_offset_secs();
        let now = now_ms();
        let threads: Vec<(String, String)> = self
            .threads
            .iter()
            .filter(|t| !t.archived || t.id == form.item.thread)
            .map(|t| {
                let title = if t.title.trim().is_empty() { "conversa sem título" } else { t.title.trim() };
                let label = if t.project.is_empty() { format!("{title} · {}", t.target.label()) } else { format!("{title} · {} · {}", t.project, t.target.label()) };
                (t.id.clone(), label)
            })
            .collect();
        let base_cli = self.thread_index(&form.item.thread).map(|i| self.threads[i].target.label().to_owned()).unwrap_or_default();
        let clis: Vec<String> = self.harnesses.iter().filter(|h| matches!(h.delivery, harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();
        let cli = if form.item.new_thread && !form.item.cli.is_empty() { form.item.cli.clone() } else { base_cli.clone() };
        let models: Vec<String> = self.t3.catalog(&cli).map(|c| c.models.iter().map(|m| m.id.clone()).collect()).unwrap_or_default();
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold(if form.editing { "Editar automação" } else { "Nova automação" }, 14.5, c_ink()));
            ui.add_space(4.0);
            let field_w = (ui.available_width() - 130.0).max(200.0);
            egui::Grid::new("automacao-form").num_columns(2).spacing([12.0, 8.0]).min_col_width(110.0).show(ui, |ui| {
                let label = |ui: &mut Ui, text: &str| {
                    ui.label(RichText::new(text).size(12.5).color(c_muted()));
                };
                label(ui, "Nome");
                ui.add(egui::TextEdit::singleline(&mut form.item.name).hint_text("Ex.: Revisão diária").desired_width(field_w));
                ui.end_row();
                label(ui, "Instrução");
                self.compositor_no_texto(ui, &mut form.item.prompt, egui::Id::new("automacao-instrucao"));
                ui.add(egui::TextEdit::multiline(&mut form.item.prompt).id(egui::Id::new("automacao-instrucao")).hint_text("O pedido que o agente vai receber no horário").desired_rows(3).desired_width(field_w));
                ui.end_row();
                label(ui, "Conversa");
                let shown = threads.iter().find(|(id, _)| *id == form.item.thread).map(|(_, l)| l.clone()).unwrap_or_else(|| "Escolha uma conversa".into());
                egui::ComboBox::from_id_salt("automacao-conversa").selected_text(shown).width(field_w.min(420.0)).show_ui(ui, |ui| {
                    for (id, l) in &threads {
                        ui.selectable_value(&mut form.item.thread, id.clone(), l);
                    }
                });
                ui.end_row();
                label(ui, "Onde roda");
                ui.vertical(|ui| {
                    let mut mode = if form.item.new_thread { 2 } else if form.item.fresh_session { 1 } else { 0 };
                    ui.radio_value(&mut mode, 0, "Na própria conversa, continuando a conversa");
                    ui.radio_value(&mut mode, 1, "Na própria conversa, começando uma sessão nova do agente");
                    ui.radio_value(&mut mode, 2, "Numa conversa nova a cada execução (mesmo agente, pasta e acesso)");
                    form.item.new_thread = mode == 2;
                    form.item.fresh_session = mode == 1;
                    if form.item.new_thread {
                        ui.checkbox(&mut form.item.worktree, "Em worktree nova (a pasta precisa ser um repositório git)");
                    }
                });
                ui.end_row();
                if form.item.new_thread && !clis.is_empty() {
                    label(ui, "Agente");
                    let shown = if form.item.cli.is_empty() { format!("O da conversa ({base_cli})") } else { form.item.cli.clone() };
                    let before = form.item.cli.clone();
                    egui::ComboBox::from_id_salt("automacao-agente").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut form.item.cli, String::new(), format!("O da conversa ({base_cli})"));
                        for c in &clis {
                            ui.selectable_value(&mut form.item.cli, c.clone(), c);
                        }
                    });
                    if form.item.cli != before {
                        form.item.model.clear();
                    }
                    ui.end_row();
                }
                label(ui, "Modelo");
                if models.is_empty() {
                    ui.add(egui::TextEdit::singleline(&mut form.item.model).hint_text("o da conversa").desired_width(220.0));
                } else {
                    let shown = if form.item.model.is_empty() { "O da conversa".to_owned() } else { crate::ecosystem::pretty(&form.item.model) };
                    egui::ComboBox::from_id_salt("automacao-modelo").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut form.item.model, String::new(), "O da conversa");
                        for id in &models {
                            ui.selectable_value(&mut form.item.model, id.clone(), crate::ecosystem::pretty(id));
                        }
                    });
                }
                ui.end_row();
                label(ui, "Quando");
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let shown = KINDS.iter().find(|(k, _)| *k == form.kind).map(|(_, l)| *l).unwrap_or("");
                        egui::ComboBox::from_id_salt("automacao-tipo").selected_text(shown).width(170.0).show_ui(ui, |ui| {
                            for (k, l) in KINDS {
                                if ui.selectable_value(&mut form.kind, k, l).clicked() && k == Kind::Intervalo && form.item.every_minutes == 0 {
                                    form.item.every_minutes = 60;
                                }
                            }
                        });
                        match form.kind {
                            Kind::Intervalo => {
                                ui.add(egui::DragValue::new(&mut form.item.every_minutes).range(5..=1440).suffix(" min"));
                            }
                            Kind::Data => {
                                ui.add(egui::TextEdit::singleline(&mut form.date).hint_text("25/12/2026").desired_width(90.0));
                                ui.label(RichText::new("às").size(12.5).color(c_muted()));
                                ui.add(egui::TextEdit::singleline(&mut form.time).desired_width(56.0));
                            }
                            Kind::Cron => {
                                ui.add(egui::TextEdit::singleline(&mut form.cron).hint_text("0 9 * * 1-5").desired_width(160.0));
                            }
                            _ => {
                                ui.label(RichText::new("às").size(12.5).color(c_muted()));
                                ui.add(egui::TextEdit::singleline(&mut form.time).desired_width(56.0));
                            }
                        }
                    });
                    if form.kind == Kind::Cron {
                        ui.label(RichText::new("minuto, hora, dia, mês e dia da semana. 0 = domingo. Ex.: 0 9 * * 1-5").size(12.0).color(c_muted()));
                    }
                    if form.kind == Kind::Semanal {
                        ui.horizontal(|ui| {
                            for d in 0..7u8 {
                                let mut on = form.item.weekdays.contains(&d);
                                if ui.toggle_value(&mut on, DIAS[d as usize]).on_hover_text(DIAS_NOME[d as usize]).changed() {
                                    if on {
                                        form.item.weekdays.push(d);
                                    } else {
                                        form.item.weekdays.retain(|x| *x != d);
                                    }
                                }
                            }
                        });
                    }
                });
                ui.end_row();
                label(ui, "Opções");
                ui.vertical(|ui| {
                    ui.checkbox(&mut form.item.catch_up, "Recuperar ao abrir: se o horário passou com o app fechado, roda uma vez (até 12 h)");
                    if form.kind != Kind::Data {
                        ui.checkbox(&mut form.item.closed_too, "Rodar também com o app fechado (o Agendador do Windows abre o Rizoma)");
                    }
                });
                ui.end_row();
            });
            ui.add_space(6.0);
            let built = form.build(now, offset);
            match &built {
                Ok(a) => {
                    let mut preview = a.clone();
                    preview.last_ms = now;
                    let next = preview.next_run(now, offset).map(|t| agenda::when_label(t, now, offset)).unwrap_or_else(|| "—".into());
                    ui.label(RichText::new(format!("{} · próxima execução: {next}", a.describe_at(offset))).size(12.5).color(c_ink()));
                }
                Err(error) if !form.item.prompt.trim().is_empty() => {
                    ui.label(RichText::new(error).size(12.5).color(crate::tema::c_del_fg()));
                }
                Err(_) => {}
            }
            if !form.error.is_empty() {
                ui.label(RichText::new(&form.error).size(12.5).color(crate::tema::c_del_fg()));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if mint_button(ui, Icon::Check, if form.editing { "Salvar" } else { "Criar automação" }).clicked() {
                    save = true;
                }
                if outline_button(ui, None, "Cancelar", false).clicked() {
                    close = true;
                }
            });
        });
        if save {
            match form.build(now, offset) {
                Err(error) => form.error = error,
                Ok(mut item) => {
                    if let Some(i) = self.thread_index(&item.thread) {
                        item.project = self.threads[i].project.clone();
                    }
                    let result = if form.editing {
                        let id = item.id.clone();
                        let mut saved = None;
                        let r = agenda::modify(path, &id, |a| {
                            let same = a.freq() == item.freq() && (a.hour, a.minute) == (item.hour, item.minute);
                            let (runs, last_ms) = (std::mem::take(&mut a.runs), a.last_ms);
                            *a = item.clone();
                            a.runs = runs;
                            // Agenda mudou: conta a partir de agora (não dispara o horário de hoje que já passou).
                            a.last_ms = if same { last_ms } else { last_ms.max(now) };
                            saved = Some(a.clone());
                        });
                        if let Some(a) = saved {
                            item = a;
                        }
                        r.map(|_| ())
                    } else {
                        item.id = format!("a{now}");
                        item.enabled = true;
                        item.runs.clear();
                        // Os horários de antes da criação não contam (nem como perdidos).
                        item.last_ms = now;
                        agenda::update(path, |list| list.push(item.clone()))
                    };
                    match result {
                        Ok(()) => {
                            self.sync_task(ctx, item, false);
                            self.notice(if form.editing { "Automação salva." } else { "Automação criada." }, false);
                            self.agenda.cache = None;
                            close = true;
                        }
                        Err(error) => form.error = format!("Não consegui gravar a agenda: {error}"),
                    }
                }
            }
        }
        if !close {
            self.agenda.form = Some(form);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    /// Defeito: o painel de pedidos agendados relia e reanalisava o arquivo a cada quadro.
    #[test]
    fn agenda_so_rele_o_arquivo_quando_ele_muda() {
        let dir = std::env::temp_dir().join(format!("rizoma-agenda-cache-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agenda.json");
        std::fs::write(&path, "[]").unwrap();
        let mut ui = AgendaUi::default();
        for _ in 0..20 {
            ui.list(&path);
        }
        assert_eq!(ui.loads, 1, "releu o arquivo a cada chamada");
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&path, "[ ]").unwrap();
        ui.list(&path);
        assert_eq!(ui.loads, 2, "não percebeu a mudança do arquivo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn horario_aceita_formatos_comuns_e_recusa_invalidos() {
        assert_eq!(parse_time("07:30"), Some((7, 30)));
        assert_eq!(parse_time("7h30"), Some((7, 30)));
        assert_eq!(parse_time("7h"), Some((7, 0)));
        assert_eq!(parse_time(" 19 "), Some((19, 0)));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("7:60"), None);
        assert_eq!(parse_time("amanhã"), None);
    }

    #[test]
    fn formulario_valida_e_monta_cada_tipo_de_agenda() {
        const BRT: i64 = -3 * 3600;
        const QUI_7H_BRT: i64 = 1_795_082_400_000;
        let mut form = Form::new("t1".into());
        assert!(form.build(QUI_7H_BRT, BRT).unwrap_err().contains("instrução"));
        form.item.prompt = "  rode os testes ".into();
        form.kind = Kind::Semanal;
        form.item.weekdays.clear();
        assert!(form.build(QUI_7H_BRT, BRT).unwrap_err().contains("dia"));
        form.item.weekdays = vec![5, 1];
        let a = form.build(QUI_7H_BRT, BRT).unwrap();
        assert_eq!((a.prompt.as_str(), a.freq()), ("rode os testes", Freq::Semanal(vec![1, 5])));
        form.kind = Kind::Diaria;
        form.time = "25:00".into();
        assert!(form.build(QUI_7H_BRT, BRT).is_err());
        form.time = "6h30".into();
        let a = form.build(QUI_7H_BRT, BRT).unwrap();
        assert_eq!((a.freq(), a.hour, a.minute), (Freq::Diaria, 6, 30));
        form.kind = Kind::Intervalo;
        form.item.every_minutes = 1;
        assert_eq!(form.build(QUI_7H_BRT, BRT).unwrap().freq(), Freq::Intervalo(5), "mínimo de 5 min");
        form.kind = Kind::Data;
        form.date = "19/11/2026".into();
        form.time = "06:00".into();
        assert!(form.build(QUI_7H_BRT, BRT).unwrap_err().contains("passaram"));
        form.date = "20/11/2026".into();
        form.item.closed_too = true;
        let a = form.build(QUI_7H_BRT, BRT).unwrap();
        assert_eq!(a.once_ms, QUI_7H_BRT + 23 * 3_600_000);
        assert!(!a.closed_too, "data única não vai ao Agendador do Windows");
        form.item.worktree = true;
        assert!(!form.build(QUI_7H_BRT, BRT).unwrap().worktree, "worktree só com conversa nova");
        form.item.thread.clear();
        assert!(form.build(QUI_7H_BRT, BRT).is_err());
    }

    fn conversa(id: &str, title: &str) -> Thread {
        serde_json::from_value(serde_json::json!({
            "id": id, "title": title, "project": "rizoma",
            "target": {"kind": "cli", "label": "CLI de teste inexistente"}, "cwd": "", "access": "read",
            "messages": [{"role": "user", "text": "pedido", "ok": true}, {"role": "agent", "text": "feito", "ok": true}],
        }))
        .unwrap()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rizoma-auto-ui-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn harness(dir: PathBuf, setup: impl FnOnce(&mut Desktop)) -> Harness<'static, Desktop> {
        let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app
        });
        {
            let app = h.state_mut();
            app.agenda.dir_override = Some(dir);
            app.page = Page::Auto;
            setup(app);
        }
        h.run_steps(6);
        h
    }

    #[test]
    fn aba_automacoes_vazia_oferece_modelos_e_cria_pelo_formulario() {
        let dir = temp_dir("criar");
        let mut h = harness(dir.clone(), |app| {
            app.threads.push(conversa("t1", "Conversa do site"));
            app.current = Some("t1".into());
        });
        h.get_by_label_contains("Nenhuma automação ainda");
        h.get_all_by_label("Usar").next().expect("modelos prontos").click();
        h.run_steps(4);
        assert!(h.state().agenda.form.is_some(), "o modelo abriu o formulário");
        assert_eq!(h.state().agenda.form.as_ref().unwrap().item.name, agenda::MODELOS[0].name);
        h.get_by_label("Criar automação").click();
        h.run_steps(4);
        assert!(h.state().agenda.form.is_none(), "salvou e fechou o formulário");
        let saved = agenda::load(&dir.join(agenda::FILE));
        assert_eq!(saved.len(), 1);
        assert_eq!((saved[0].thread.as_str(), saved[0].enabled, saved[0].new_thread), ("t1", true, true));
        assert!(saved[0].last_ms > 0, "horários de antes da criação não contam");
        h.run_steps(2);
        h.get_by_label_contains(agenda::MODELOS[0].name);
        h.get_by_label("nunca rodou");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn linha_mostra_ultima_execucao_e_pausar_duplicar_remover_gravam_no_disco() {
        let dir = temp_dir("linha");
        let mut a = Agendado { id: "a1".into(), name: "Testes da manhã".into(), thread: "t1".into(), prompt: "rode".into(), hour: 7, enabled: true, last_ms: now_ms(), ..Default::default() };
        a.push_run(Execucao { at_ms: now_ms() - 60_000, end_ms: now_ms(), status: Status::Falhou, output: "3 testes falharam".into(), thread: "t1".into(), ..Default::default() });
        agenda::save(&dir.join(agenda::FILE), &[a]).unwrap();
        let mut h = harness(dir.clone(), |app| app.threads.push(conversa("t1", "Conversa do site")));
        h.get_by_label_contains("Testes da manhã");
        h.get_by_label("falhou").click();
        h.run_steps(3);
        h.get_by_label_contains("3 testes falharam");
        h.get_by_label("Abrir a conversa");
        // Pausar pela caixa da linha.
        h.get_by_label("Pausar").click();
        h.run_steps(3);
        assert!(!agenda::load(&dir.join(agenda::FILE))[0].enabled);
        h.get_by_label("pausada");
        // Duplicar e remover pelo menu.
        h.get_by_label("Mais ações").click();
        h.run_steps(2);
        h.get_by_label("Duplicar").click();
        h.run_steps(3);
        let saved = agenda::load(&dir.join(agenda::FILE));
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[1].name, "Testes da manhã (cópia)");
        assert!(saved[1].runs.is_empty());
        h.get_all_by_label("Mais ações").nth(1).unwrap().click();
        h.run_steps(2);
        h.get_by_label("Remover").click();
        h.run_steps(3);
        assert_eq!(agenda::load(&dir.join(agenda::FILE)).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // v0.1.4: "Nova automação" fica no topo da aba, antes das rotinas dos bots, e abre o formulário direto.
    #[test]
    fn nova_automacao_no_topo_abre_o_formulario() {
        let dir = temp_dir("novo");
        let mut h = harness(dir.clone(), |app| app.threads.push(conversa("t1", "Conversa do site")));
        let novo = h.get_by_label("Nova automação").rect();
        let bots = h.get_by_label("Rotinas dos bots").rect();
        assert!(novo.top() < bots.top(), "criar vem antes da lista dos bots");
        h.get_by_label("Nova automação").click();
        h.run_steps(4);
        assert!(h.state().agenda.form.is_some(), "o botão abriu o formulário");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tabela_cabe_na_janela_minima() {
        let dir = temp_dir("estreita");
        let a = Agendado { id: "a1".into(), name: "Uma automação com um nome comprido o bastante para precisar ser cortado na linha".into(), thread: "t1".into(), prompt: "p".into(), hour: 7, enabled: true, last_ms: now_ms(), ..Default::default() };
        agenda::save(&dir.join(agenda::FILE), &[a]).unwrap();
        let mut h = Harness::builder().with_size(vec2(860.0, 620.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app
        });
        {
            let app = h.state_mut();
            app.agenda.dir_override = Some(dir.clone());
            app.page = Page::Auto;
            app.threads.push(conversa("t1", "Conversa"));
        }
        h.run_steps(6);
        for label in ["Executar agora", "Mais ações", "Nova automação"] {
            let r = h.get_by_label(label).rect();
            assert!(r.max.x <= 860.5, "{label} fora da janela: {r:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn executar_agora_com_conversa_ocupada_registra_pulada() {
        let dir = temp_dir("ocupada");
        let a = Agendado { id: "a1".into(), name: "Revisão".into(), thread: "t1".into(), prompt: "revise".into(), hour: 7, enabled: true, last_ms: now_ms(), ..Default::default() };
        agenda::save(&dir.join(agenda::FILE), &[a]).unwrap();
        let mut h = harness(dir.clone(), |app| {
            let mut t = conversa("t1", "Ocupada");
            t.messages.push(Message { role: Role::Agent, ok: None, ..Default::default() });
            app.threads.push(t);
        });
        h.get_by_label("Executar agora").click();
        h.run_steps(3);
        let saved = agenda::load(&dir.join(agenda::FILE));
        let run = saved[0].last_run().expect("a execução entrou no histórico");
        assert_eq!((run.status, run.trigger), (Status::Pulada, Gatilho::Manual));
        h.get_by_label("pulada");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn execucao_que_termina_fecha_o_historico_com_a_resposta() {
        let dir = temp_dir("fim");
        let mut a = Agendado { id: "a1".into(), thread: "t1".into(), prompt: "p".into(), enabled: true, last_ms: now_ms(), ..Default::default() };
        let at = now_ms() - 5_000;
        a.push_run(Execucao { at_ms: at, status: Status::Rodando, thread: "t1".into(), ..Default::default() });
        let mut b = a.clone();
        b.id = "b1".into();
        b.runs[0].thread = "sumiu".into();
        agenda::save(&dir.join(agenda::FILE), &[a, b]).unwrap();
        let mut h = harness(dir.clone(), |app| app.threads.push(conversa("t1", "Conversa")));
        h.run_steps(2);
        let saved = agenda::load(&dir.join(agenda::FILE));
        let run = saved[0].last_run().unwrap();
        assert_eq!((run.status, run.output.as_str()), (Status::Ok, "feito"), "a resposta do agente vira a saída");
        assert_eq!(saved[1].last_run().unwrap().status, Status::Interrompida, "sem a conversa, interrompida ao abrir");
        assert!(h.state().agenda.active.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn conversa_nova_com_outro_agente_troca_o_cli_e_limpa_o_modelo_da_base() {
        let dir = temp_dir("agente");
        let a = Agendado { id: "a1".into(), thread: "t1".into(), prompt: "resuma".into(), enabled: true, new_thread: true, cli: "Codex de teste".into(), last_ms: now_ms(), ..Default::default() };
        agenda::save(&dir.join(agenda::FILE), std::slice::from_ref(&a)).unwrap();
        let mut h = harness(dir.clone(), |app| {
            let mut base = conversa("t1", "Base");
            base.model = "claude-opus-5-5".into();
            app.threads.push(base);
        });
        let ctx = h.ctx.clone();
        h.state_mut().fire_automation(&ctx, Disparo { item: a, trigger: Gatilho::Manual });
        h.run_steps(2);
        let t = &h.state().threads[1];
        assert_eq!((t.target.label(), t.model.as_str()), ("Codex de teste", ""));
        assert_eq!(h.state().threads[0].target.label(), "CLI de teste inexistente", "a base continua com o agente dela");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn conversa_nova_a_cada_execucao_copia_a_base_sem_o_historico() {
        let dir = temp_dir("nova");
        let a = Agendado { id: "a1".into(), name: "Resumo".into(), thread: "t1".into(), prompt: "resuma".into(), enabled: true, new_thread: true, model: "claude-opus-5-5".into(), last_ms: now_ms(), ..Default::default() };
        agenda::save(&dir.join(agenda::FILE), std::slice::from_ref(&a)).unwrap();
        let mut h = harness(dir.clone(), |app| app.threads.push(conversa("t1", "Base")));
        let ctx = h.ctx.clone();
        h.state_mut().fire_automation(&ctx, Disparo { item: a, trigger: Gatilho::Agenda });
        h.run_steps(2);
        let app = h.state();
        assert_eq!(app.threads.len(), 2, "criou a conversa da execução");
        let t = &app.threads[1];
        assert!(t.title.starts_with("Resumo · "));
        assert_eq!(t.model, "claude-opus-5-5");
        assert!(t.messages.iter().all(|m| m.text != "feito"), "não leva o histórico da base");
        assert!(t.messages.iter().any(|m| m.role == Role::User && m.text.contains("resuma")));
        let saved = agenda::load(&dir.join(agenda::FILE));
        assert_eq!(saved[0].last_run().unwrap().thread, t.id);
        assert_eq!(app.threads[0].messages.len(), 2, "a base fica intacta");
        assert_eq!(t.target.label(), "CLI de teste inexistente");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
