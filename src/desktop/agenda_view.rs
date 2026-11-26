//! Tarefas agendadas do Rizoma (as automações do T3): a página "Tarefas agendadas" (Ajustes, aba "Bots e automações"
//! e janela Automações), o editor em janela e a seção Automações da conversa. O motor é `crate::rotinas`: ele
//! guarda, confere o que venceu e entrega os pedidos; a janela roda cada um pelo caminho normal (`dispatch_turn`).
//!
//! - `motor.rs`: a ligação com o motor, disparo, fila de uma ocorrência por vez, thread nova, desfecho do turno.
//! - `lista.rs`: a lista (linha, interruptor, menu, apagar com confirmação), histórico e modelos (extras do Rizoma).
//! - `editor.rs`: o editor (nome, destino, projeto, espaço de trabalho, branch base, prompt, modelo, agenda).
//! - `conversa.rs`: a seção Automações dos detalhes da conversa e a mensagem de automação dobrada.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/settings/ScheduledTasksSettings.tsx` e `scheduledTasksSettings.logic.ts`.

use super::agentico::outline_button;
use super::icones::Icon;
use super::*;
use crate::agenda::{self, Agendado, Disparo, Execucao, Freq, Gatilho, Status};
use crate::automacoes::rascunho;
use crate::threads::Role;

pub(super) enum Msg {
    Synced(std::result::Result<(), String>),
    /// As branches de uma pasta (ou o erro de quem não é repositório Git).
    Branches(String, std::result::Result<Vec<(String, bool)>, String>),
}

/// Tipo de agenda no formulário. "Num horário" do T3 é `Diaria` (todos os dias) ou `Semanal` (dias escolhidos).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Diaria,
    Semanal,
    Intervalo,
    Data,
    Cron,
    /// Gatilho que esta tela não edita (manual, ao abrir o Rizoma): salvar mantém o que está.
    Proprio,
}

impl Kind {
    /// O modo do seletor de agenda (`ScheduleMode`): num horário, uma vez, a cada intervalo; cron é extra do Rizoma.
    pub(super) fn modo(self) -> Kind {
        if self == Kind::Diaria { Kind::Semanal } else { self }
    }
}

/// O seletor de agenda do editor (`ToggleGroup` do T3), mais o cron do Rizoma.
pub(super) const MODOS_AGENDA: [(Kind, &str); 4] = [(Kind::Semanal, "Num horário"), (Kind::Data, "Uma vez"), (Kind::Intervalo, "A cada intervalo"), (Kind::Cron, "Cron")];

/// O formulário de criar ou editar uma tarefa (o `DraftState` do T3).
#[derive(Clone, Debug)]
pub(super) struct Form {
    pub item: Agendado,
    pub editing: bool,
    pub kind: Kind,
    pub time: String,
    pub date: String,
    pub cron: String,
    pub error: String,
    /// "Rodar a cada" em minutos, como digitado. Vazio = `item.every_minutes`.
    pub interval: String,
    /// A conversa com que o editor abriu (desligar ≠ nunca ter ligado).
    pub saved_thread: String,
    /// O instante salvo da data única, devolvido sem mudança quando o campo não foi editado.
    pub saved_once: Option<i64>,
    /// A tarefa como estava ao abrir, para manter a próxima execução quando a agenda não muda.
    pub original: Option<Agendado>,
}

impl Form {
    /// Um formulário ligado a uma conversa (modelos prontos e testes antigos).
    pub(super) fn new(thread: String) -> Self {
        let item = Agendado { thread, hour: 8, minute: 0, enabled: true, weekdays: vec![1, 2, 3, 4, 5], ..Default::default() };
        Self::from_item(item, false)
    }

    /// A tarefa nova do T3 (`EMPTY_DRAFT`): conversa nova a cada execução, numa worktree nova a partir do remoto,
    /// dias úteis às 09:00, ligada.
    pub(super) fn nova(projeto: String) -> Self {
        let item = Agendado {
            project: projeto,
            new_thread: true,
            worktree: true,
            from_origin: true,
            hour: 9,
            minute: 0,
            enabled: true,
            catch_up: false,
            weekdays: vec![1, 2, 3, 4, 5],
            ..Default::default()
        };
        let mut form = Self::from_item(item, false);
        form.interval = "15".into();
        form
    }

    pub(super) fn from_item(item: Agendado, editing: bool) -> Self {
        let kind = match item.freq() {
            Freq::Diaria => Kind::Diaria,
            Freq::Semanal(_) => Kind::Semanal,
            Freq::Intervalo(_) => Kind::Intervalo,
            Freq::Data(_) => Kind::Data,
            Freq::Cron(_) => Kind::Cron,
            Freq::Manual | Freq::AoAbrir => Kind::Proprio,
        };
        let (date, time) = if item.once_ms > 0 {
            rascunho::campos_da_data(item.once_ms, &crate::automacoes::fuso::offset_at)
        } else {
            // O campo de hora mostra a hora com dois dígitos (`timeOfDay.padStart(5, "0")`).
            (String::new(), format!("{:02}:{:02}", item.hour, item.minute))
        };
        let cron = item.cron.clone();
        let interval = if kind == Kind::Intervalo { rascunho::campo_do_intervalo(item.interval_ms()) } else { String::new() };
        let saved_thread = item.bound_thread().unwrap_or("").to_owned();
        let saved_once = (item.once_ms > 0).then_some(item.once_ms);
        let original = editing.then(|| item.clone());
        let mut item = item;
        if item.weekdays.is_empty() {
            item.weekdays = if kind == Kind::Diaria { (0..7).collect() } else { vec![1, 2, 3, 4, 5] };
        }
        Self { item, editing, kind, time, date, cron, error: String::new(), interval, saved_thread, saved_once, original }
    }

    /// Valida e monta a automação com um fuso fixo (`offset_secs`).
    pub(super) fn build(&self, now_ms: i64, offset_secs: i64) -> std::result::Result<Agendado, String> {
        self.build_no_fuso(now_ms, &|_| offset_secs)
    }

    /// Valida e monta a automação (`scheduleFromDraft` e as recusas do formulário). `regra`: o fuso de cada instante.
    pub(super) fn build_no_fuso(&self, now_ms: i64, regra: &dyn Fn(i64) -> i64) -> std::result::Result<Agendado, String> {
        let mut a = self.item.clone();
        a.prompt = a.prompt.trim().to_owned();
        a.name = a.name.trim().to_owned();
        a.model = a.model.trim().to_owned();
        if a.prompt.is_empty() {
            return Err("Escreva a instrução que vai rodar.".into());
        }
        if a.thread.is_empty() && a.project.is_empty() {
            return Err("Escolha o projeto ou a conversa.".into());
        }
        let (every_minutes, every_ms) = (a.every_minutes, a.every_ms);
        let (manual, on_open) = (std::mem::take(&mut a.manual), std::mem::take(&mut a.on_open));
        // Trocar de projeto leva a pasta de trabalho junto.
        if self.original.as_ref().is_some_and(|o| o.project != a.project) {
            a.folder.clear();
        }
        a.weekdays_only = false;
        a.every_minutes = 0;
        a.every_ms = 0;
        a.once_ms = 0;
        a.cron.clear();
        if matches!(self.kind, Kind::Diaria | Kind::Semanal) {
            let (h, m) = parse_time(&self.time).ok_or(rascunho::ERRO_HORARIO.1)?;
            (a.hour, a.minute) = (h, m);
        }
        match self.kind {
            Kind::Proprio => (a.manual, a.on_open) = (manual, on_open),
            Kind::Diaria => a.weekdays.clear(),
            Kind::Semanal => {
                a.weekdays.retain(|d| *d < 7);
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
                let ms = if self.interval.trim().is_empty() {
                    if every_ms > 0 { every_ms } else { every_minutes as i64 * 60_000 }
                } else {
                    rascunho::intervalo_do_campo(&self.interval).map_err(|e| e.1.to_owned())?
                };
                if ms < 60_000 {
                    return Err(rascunho::ERRO_INTERVALO.1.into());
                }
                a.set_interval_ms(ms);
            }
            Kind::Data => {
                a.weekdays.clear();
                a.closed_too = false;
                let at = rascunho::data_unica(&self.date, &self.time, self.saved_once, regra).map_err(|e| e.1.to_owned())?;
                // `requireFutureOnce` só quando a agenda ou o "ativada" mudou: editar o título não esbarra na data.
                let inalterada = self.original.as_ref().is_some_and(|o| o.once_ms == at && o.enabled == a.enabled);
                if a.enabled && at <= now_ms && !inalterada {
                    return Err("Essa data e hora já passaram. Escolha um horário no futuro.".into());
                }
                a.once_ms = at;
                if let Some((h, m)) = rascunho::hora_do_campo(&self.time) {
                    (a.hour, a.minute) = (h, m);
                }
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
        if a.bound_thread().is_some() {
            // A conversa ligada roda no espaço e com o agente dela.
            a.worktree = false;
            a.checkout.clear();
            a.cli.clear();
        }
        if a.new_thread {
            a.fresh_session = false;
        }
        Ok(a)
    }
}

pub(super) struct AgendaUi {
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    started: bool,
    /// Os testes sem pasta local ligam a conferência do motor aqui.
    pub conferir_sem_local: bool,
    pub form: Option<Form>,
    pub(in crate::desktop) note: String,
    /// A lista lida e a data do arquivo: o painel aberto não relê o arquivo a cada quadro.
    pub(in crate::desktop) cache: Option<(Option<std::time::SystemTime>, Vec<Agendado>)>,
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
    /// Branches por pasta (seletor de branch base) e as leituras em andamento.
    branches: HashMap<String, std::result::Result<Vec<(String, bool)>, String>>,
    branches_pending: std::collections::HashSet<String>,
    /// Última conferência do projeto das conversas ligadas.
    project_sync_ms: i64,
    /// A tarefa à espera da confirmação de apagar: (id, título).
    pub confirm_delete: Option<(String, String)>,
    /// A busca do seletor de conversa do destino.
    thread_query: String,
    /// A tarefa com uma ação em andamento no painel da conversa.
    busy: Option<String>,
    /// O arquivo existe e não se lê (`Could not load scheduled tasks`).
    erro_leitura: Option<String>,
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
        // Sem conseguir ler, fica a lista anterior e a data continua por ler: o próximo quadro tenta de novo.
        let Ok(list) = agenda::try_load(path) else { return self.cache.as_ref().map(|(_, l)| l.clone()).unwrap_or_default() };
        // O erro de leitura fica junto, para a lista e o painel avisarem sem reler o arquivo a cada quadro.
        self.erro_leitura = crate::rotinas::armazem::erro_de_leitura(path);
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
            conferir_sem_local: false,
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
            branches: HashMap::new(),
            branches_pending: Default::default(),
            project_sync_ms: 0,
            confirm_delete: None,
            thread_query: String::new(),
            busy: None,
            erro_leitura: None,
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

/// A célula "Próxima" do histórico antigo.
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
        Status::Rodando | Status::NaFila => crate::tema::c_link(),
        Status::Pulada | Status::Cancelada => c_muted(),
    }
}

pub(super) fn now_ms() -> i64 {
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

mod conversa;
pub(super) use conversa::rotulo_da_fila;
mod editor;
mod lista;
pub(in crate::desktop) use lista::Acao;
mod motor;
#[cfg(test)]
mod testes_motor;

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    use crate::threads::Message;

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
        // T3: o mínimo é 1 minuto (`MIN_SCHEDULED_TASK_INTERVAL_MS`); zero é recusado. A v0.1.8 subia para 5.
        assert_eq!(form.build(QUI_7H_BRT, BRT).unwrap().freq(), Freq::Intervalo(1), "mínimo de 1 min");
        form.item.every_minutes = 0;
        assert!(form.build(QUI_7H_BRT, BRT).unwrap_err().contains("pelo menos um minuto"));
        form.item.every_minutes = 1;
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
        // v0.2.1: a lista de tarefas agendadas (editor, ligar, apagar) mora em Configurações › Tarefas agendadas; a aba
        // Bots e automações virou lista + detalhe de rotinas (`rotinas_pagina.rs`). Estes testes seguem a lista até lá.
        let ctx = h.ctx.clone();
        h.state_mut().abrir_tarefas_agendadas(&ctx, None);
        h.run_steps(6);
        h
    }

    // v0.1.9: no T3 a tarefa de conversa nova não tem conversa ligada; o projeto ocupa o lugar da conversa base.
    #[test]
    fn aba_automacoes_vazia_oferece_modelos_e_cria_pelo_formulario() {
        let dir = temp_dir("criar");
        let mut h = harness(dir.clone(), |app| {
            app.threads.push(conversa("t1", "Conversa do site"));
            app.current = Some("t1".into());
        });
        h.get_by_label_contains("Nenhuma tarefa agendada");
        h.get_all_by_label("Usar").next().expect("modelos prontos").click();
        h.run_steps(4);
        assert!(h.state().agenda.form.is_some(), "o modelo abriu o formulário");
        assert_eq!(h.state().agenda.form.as_ref().unwrap().item.name, agenda::MODELOS[0].name);
        h.run_steps(8); // a janela do editor acha a altura nos primeiros quadros
        h.get_by_label("Criar tarefa").click();
        h.run_steps(4);
        assert!(h.state().agenda.form.is_none(), "salvou e fechou o formulário: {:?}", h.state().agenda.form.as_ref().map(|f| f.error.clone()));
        let saved = agenda::load(&dir.join(agenda::FILE));
        assert_eq!(saved.len(), 1);
        assert_eq!((saved[0].thread.as_str(), saved[0].project.as_str(), saved[0].enabled, saved[0].new_thread), ("", "rizoma", true, true));
        assert!(saved[0].last_ms > 0, "horários de antes da criação não contam");
        assert_eq!(saved[0].last_status, agenda::Estado::Never);
        h.run_steps(2);
        h.get_by_label(agenda::MODELOS[0].name);
        h.get_by_label_contains("Próxima execução em");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // v0.1.9: o interruptor, o menu "Ações de …" e o selo do T3; apagar pede confirmação.
    #[test]
    fn linha_mostra_ultima_execucao_e_pausar_duplicar_remover_gravam_no_disco() {
        let dir = temp_dir("linha");
        let mut a = Agendado { id: "a1".into(), name: "Testes da manhã".into(), thread: "t1".into(), prompt: "rode".into(), hour: 7, enabled: true, last_ms: now_ms(), ..Default::default() };
        a.push_run(Execucao { at_ms: now_ms() - 60_000, end_ms: now_ms(), status: Status::Falhou, output: "3 testes falharam".into(), thread: "t1".into(), ..Default::default() });
        agenda::save(&dir.join(agenda::FILE), &[a]).unwrap();
        let mut h = harness(dir.clone(), |app| app.threads.push(conversa("t1", "Conversa do site")));
        h.get_by_label("Testes da manhã");
        // O erro da última execução aparece na linha; o selo abre o histórico com a saída.
        h.get_by_label("3 testes falharam");
        h.get_by_label("Falhou").click();
        h.run_steps(3);
        assert_eq!(h.get_all_by_label_contains("3 testes falharam").count(), 2, "o erro na linha e a saída no histórico");
        h.get_by_label("Abrir a conversa");
        // Pausar pelo interruptor da linha.
        h.get_by_label("Ativar Testes da manhã").click();
        h.run_steps(3);
        assert!(!agenda::load(&dir.join(agenda::FILE))[0].enabled);
        h.get_by_label_contains("Pausada");
        // Duplicar e apagar pelo menu.
        h.get_by_label("Ações de Testes da manhã").click();
        h.run_steps(2);
        h.get_by_label("Duplicar").click();
        h.run_steps(3);
        let saved = agenda::load(&dir.join(agenda::FILE));
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[1].name, "Testes da manhã (cópia)");
        assert!(saved[1].runs.is_empty());
        h.get_by_label("Ações de Testes da manhã (cópia)").click();
        h.run_steps(2);
        h.get_by_label("Apagar").click();
        h.run_steps(3);
        assert_eq!(agenda::load(&dir.join(agenda::FILE)).len(), 2, "só apaga depois de confirmar");
        h.get_by_label("Confirmar").click();
        h.run_steps(3);
        let saved = agenda::load(&dir.join(agenda::FILE));
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "Testes da manhã");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // v0.1.4: criar fica no topo da aba, antes do resto, e abre o formulário direto ("Nova tarefa" no T3).
    // v0.2.1: na aba Bots e automações refeita, "Nova rotina" fica na barra presa no alto da página.
    #[test]
    fn nova_automacao_no_topo_abre_o_formulario() {
        let dir = temp_dir("novo");
        let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app
        });
        {
            let app = h.state_mut();
            app.agenda.dir_override = Some(dir.clone());
            app.page = Page::Auto;
            app.threads.push(conversa("t1", "Conversa do site"));
        }
        h.run_steps(6);
        let novo = h.get_all_by_label("Nova rotina").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("Nova rotina").rect();
        assert!(novo.top() < 110.0, "criar fica na barra do alto da aba: {novo:?}");
        h.get_all_by_label("Nova rotina").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
        h.run_steps(4);
        assert!(h.state().agenda.form.is_some(), "o botão abriu o formulário");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tabela_cabe_na_janela_minima() {
        let dir = temp_dir("estreita");
        let nome = "Uma automação com um nome comprido o bastante para precisar ser cortado na linha";
        let a = Agendado { id: "a1".into(), name: nome.into(), thread: "t1".into(), prompt: "p".into(), hour: 7, enabled: true, last_ms: now_ms(), ..Default::default() };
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
        let ctx = h.ctx.clone();
        h.state_mut().abrir_tarefas_agendadas(&ctx, None); // v0.2.1: a lista mora em Configurações.
        h.run_steps(6);
        for label in [format!("Ativar {nome}"), format!("Ações de {nome}"), "Nova tarefa".to_owned()] {
            let r = h.get_by_label(&label).rect();
            assert!(r.max.x <= 860.5, "{label} fora da janela: {r:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // v0.1.9: como no T3, executar agora numa conversa ocupada põe o pedido na fila dela; a ocorrência agendada
    // seguinte, com a anterior ainda na fila, é pulada (sem acumular cópias).
    #[test]
    fn executar_agora_com_conversa_ocupada_registra_pulada() {
        let dir = temp_dir("ocupada");
        let a = Agendado { id: "a1".into(), name: "Revisão".into(), thread: "t1".into(), prompt: "revise".into(), hour: 7, enabled: true, last_ms: now_ms(), ..Default::default() };
        agenda::save(&dir.join(agenda::FILE), std::slice::from_ref(&a)).unwrap();
        let mut h = harness(dir.clone(), |app| {
            let mut t = conversa("t1", "Ocupada");
            t.messages.push(Message { role: Role::Agent, ok: None, ..Default::default() });
            app.threads.push(t);
        });
        h.get_by_label("Ações de Revisão").click();
        h.run_steps(2);
        h.get_by_label("Executar agora").click();
        h.run_steps(3);
        let saved = agenda::load(&dir.join(agenda::FILE));
        let run = saved[0].last_run().expect("a execução entrou no histórico");
        assert_eq!((run.status, run.trigger), (Status::NaFila, Gatilho::Manual));
        assert_eq!(saved[0].last_status, agenda::Estado::Succeeded, "o envio para a fila foi aceito");
        let fila: Vec<String> = h.state().threads[0].queue.iter().map(|q| q.scheduled_task.clone()).collect();
        assert_eq!(fila, ["a1"]);
        let ctx = h.ctx.clone();
        h.state_mut().fire_automation(&ctx, Disparo { item: saved[0].clone(), trigger: Gatilho::Agenda });
        h.run_steps(2);
        let saved = agenda::load(&dir.join(agenda::FILE));
        assert_eq!(saved[0].last_run().unwrap().status, Status::Pulada);
        assert_eq!(h.state().threads[0].queue.len(), 1, "sem segunda cópia na fila");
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

#[cfg(test)]
#[path = "../../tests/regression/automacoes_tela_e_conversa.rs"]
mod automacoes_tela_e_conversa;

/// O estado vazio da lista ("No scheduled tasks"), com a gravura da mão (a placa da automação).
pub(super) fn vazio_da_agenda(ui: &mut Ui) {
    gravuras::vazio(ui, gravuras::Placa::Mao, RichText::new("Nenhuma tarefa agendada").size(13.0).color(c_ink()));
}

#[cfg(test)]
#[path = "../../tests/regression/leitura_com_erro_nao_esvazia_a_lista_da_tela.rs"]
mod leitura_com_erro_nao_esvazia_a_lista_da_tela;

#[cfg(test)]
#[path = "../../tests/regression/segunda_janela_adota_execucoes_da_primeira.rs"]
mod segunda_janela_adota_execucoes_da_primeira;
