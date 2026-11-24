//! Automações locais do Rizoma (as tarefas agendadas do t3code): "toda manhã às 7h, rode isto aqui".
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/contracts/src/scheduledTask.ts`
//! e `apps/server/src/scheduledTasks/Schedule.ts` (tipos de agenda, próxima execução, execução perdida).
//!
//! - Com o app aberto, uma thread própria confere a cada 20 s o que venceu e manda para a janela, que dispara o turno
//!   pelo caminho normal (mesma conta, projeto, instruções e verificação da conversa), na conversa escolhida ou numa
//!   conversa nova copiada dela (opcionalmente numa worktree nova). Sem servidor, sem porta, sem IA fora do turno.
//! - Agenda: todo dia, dias da semana escolhidos, a cada N minutos ou numa data única.
//! - Execução perdida (app fechado): com "recuperar ao abrir", roda uma vez se o horário tiver até 12 h; mais velha que
//!   isso (ou sem a opção, depois de 10 min, a margem do T3) fica registrada como "perdida" no histórico.
//! - Com "rodar também com o app fechado", o Rizoma registra uma tarefa no Agendador do Windows
//!   (`schtasks`, pasta `Rizoma\`) que chama `Rizoma.exe --agendado <id>`. Esse comando marca o pedido como pendente e,
//!   se o app não estiver aberto, abre o Rizoma minimizado; o app dispara o pendente ao abrir.
//! - Nada roda sem a pessoa ter criado a automação; remover apaga também a tarefa do Windows.
//! - Toda gravação do `agenda.json` é leitura-alteração-gravação sob trava ([`update`]): a thread de conferência e a
//!   janela nunca apagam o que a outra acabou de gravar.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "agenda.json";
pub const PENDING: &str = "agenda-pendentes.txt";
pub const APP_ALIVE: &str = "app-vivo";
const DAY_MS: i64 = 86_400_000;
const MIN_MS: i64 = 60_000;
/// Um horário perdido (app fechado sem a tarefa do Windows) ainda roda se o app abrir em até 12 h.
const LATE_LIMIT_MS: i64 = 12 * 3_600_000;
/// Sem "recuperar ao abrir": a margem do T3 (`MISSED_FIXED_TIME_GRACE_MS`) antes de contar como perdida.
const GRACE_MS: i64 = 10 * MIN_MS;
/// Execuções guardadas por automação.
pub const HISTORY: usize = 25;
/// Trecho da resposta guardado no histórico.
pub const OUTPUT_CHARS: usize = 1200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Rodando,
    Ok,
    Falhou,
    /// Uma ocorrência anterior desta tarefa ainda está na fila da conversa (o T3 pula para não acumular cópias).
    Pulada,
    /// O horário passou com o app fechado e não foi recuperado.
    Perdida,
    /// O app fechou no meio do turno.
    Interrompida,
    /// A conversa estava ocupada: o pedido entrou na fila dela e sai quando o turno atual terminar (o `queue` do T3).
    #[serde(rename = "na_fila")]
    NaFila,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Rodando => "rodando",
            Status::Ok => "concluída",
            Status::Falhou => "falhou",
            Status::Pulada => "pulada",
            Status::Perdida => "perdida",
            Status::Interrompida => "interrompida",
            Status::NaFila => "na fila",
        }
    }
}

/// O estado da última execução no T3 (`ScheduledTaskRunStatus`): nunca, rodando, concluída ou falhou. "Concluída"
/// vale do envio aceito em diante; se o turno depois falhar, vira "falhou" com o motivo (o `recordRunOutcome`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Estado {
    #[default]
    Never,
    Running,
    Succeeded,
    Failed,
}

impl Estado {
    pub fn is_never(&self) -> bool {
        *self == Estado::Never
    }

    /// Os rótulos do selo (`RUN_STATUS_LABELS`).
    pub fn label(self) -> &'static str {
        match self {
            Estado::Never => "Nunca executada",
            Estado::Running => "Em execução",
            Estado::Succeeded => "Concluída",
            Estado::Failed => "Falhou",
        }
    }
}

/// Onde as execuções vão (`ScheduledTaskThreadMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoConversa {
    /// Uma conversa nova a cada execução.
    NovaConversa,
    /// Uma conversa só, continuando a conversa.
    Continuar,
    /// Uma conversa só, cada execução numa sessão nova do agente.
    SessaoNova,
}

impl ModoConversa {
    pub const TODOS: [ModoConversa; 3] = [ModoConversa::NovaConversa, ModoConversa::Continuar, ModoConversa::SessaoNova];

    /// `THREAD_MODE_LABELS`.
    pub fn label(self) -> &'static str {
        match self {
            ModoConversa::NovaConversa => "Conversa nova a cada execução",
            ModoConversa::Continuar => "Uma conversa, continuando a conversa",
            ModoConversa::SessaoNova => "Uma conversa, sessão nova a cada execução",
        }
    }
}

/// Onde uma conversa nova da tarefa trabalha (`OrchestrationV2ThreadLaunchWorkspaceStrategy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Espaco {
    /// O checkout do projeto.
    Raiz,
    /// Uma worktree nova a cada conversa nova.
    Worktree,
    /// Um checkout específico (caminho).
    Checkout,
}

impl Espaco {
    pub const TODOS: [Espaco; 3] = [Espaco::Worktree, Espaco::Raiz, Espaco::Checkout];

    /// `WORKSPACE_MODE_LABELS`.
    pub fn label(self) -> &'static str {
        match self {
            Espaco::Worktree => "Criar uma worktree nova",
            Espaco::Raiz => "Usar o checkout do projeto",
            Espaco::Checkout => "Usar um checkout específico",
        }
    }
}

/// O erro gravado quando um horário fixo passou com o app fechado (no T3, com o servidor desligado).
pub const MISSED_ERROR: &str = "Execução perdida porque o Rizoma não estava aberto nesse horário.";
/// O erro de uma execução presa em "rodando" quando o app fechou (`Run was interrupted by a server restart.`).
pub const INTERRUPTED_ERROR: &str = "A execução foi interrompida porque o Rizoma fechou.";
/// Uma ocorrência anterior está retida na fila pausada da conversa (`HELD_OCCURRENCE_ERROR`).
pub const HELD_ERROR: &str = "Uma ocorrência anterior está retida na fila da conversa. Retome ou remova para rodar esta tarefa de novo.";
/// `requireFutureOnce`.
pub const PAST_ONCE_ERROR: &str = "O horário já passou. Escolha um horário no futuro.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gatilho {
    #[default]
    Agenda,
    /// "Executar agora".
    Manual,
    /// Horário perdido recuperado ao abrir o app.
    Recuperada,
    /// Pendente deixado pelo Agendador do Windows.
    Windows,
}

impl Gatilho {
    pub fn label(self) -> &'static str {
        match self {
            Gatilho::Agenda => "no horário",
            Gatilho::Manual => "executada agora",
            Gatilho::Recuperada => "recuperada ao abrir",
            Gatilho::Windows => "pelo Agendador do Windows",
        }
    }
}

/// Uma execução no histórico da automação.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Execucao {
    pub at_ms: i64,
    #[serde(default)]
    pub end_ms: i64,
    #[serde(default)]
    pub status: Status,
    #[serde(default)]
    pub trigger: Gatilho,
    /// A conversa onde o turno rodou.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thread: String,
    /// Trecho da resposta do agente (ou o motivo de não ter rodado).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agendado {
    pub id: String,
    /// A conversa onde roda (modo continuar) ou de onde a conversa nova copia agente, pasta e acesso.
    pub thread: String,
    pub prompt: String,
    pub hour: u8,
    pub minute: u8,
    /// 0 = no horário; N = a cada N minutos.
    #[serde(default)]
    pub every_minutes: u32,
    /// Legado da v0.1.0 (= segunda a sexta). Os novos usam `weekdays`.
    #[serde(default)]
    pub weekdays_only: bool,
    #[serde(default)]
    pub closed_too: bool,
    /// O último horário já tratado (rodado, pulado ou perdido). Não é a "última execução": essa vem de `runs`.
    #[serde(default)]
    pub last_ms: i64,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Dias da semana (0 = domingo). Vazio = todos.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weekdays: Vec<u8>,
    /// Data única (ms UTC). 0 = repete.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub once_ms: i64,
    /// Uma conversa nova a cada execução (o `new_thread` do T3), copiada da conversa base.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_thread: bool,
    /// Com conversa nova: numa worktree nova da pasta.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worktree: bool,
    /// Modelo da execução (vazio = o da conversa).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// Com conversa nova: outro agente (rótulo do CLI, ex.: "Codex"). Vazio = o da conversa base.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cli: String,
    /// Projeto da conversa base. A lista filtra por ele; vazio = sem projeto.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project: String,
    /// Cron de 5 campos (minuto hora dia mês dia-da-semana). Vazio = os campos de horário.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cron: String,
    /// Na própria conversa, mas numa sessão nova do agente (o `fresh_session` do T3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh_session: bool,
    #[serde(default = "yes")]
    pub catch_up: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Execucao>,
    /// Estado da última execução (`lastRunStatus`), o erro dela (`lastRunError`) e quantas já rodaram (`runCount`).
    #[serde(default, skip_serializing_if = "Estado::is_never")]
    pub last_status: Estado,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_error: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub run_count: u32,
    /// Início da última execução (`lastRunAt`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub last_run_ms: i64,
    /// Criação (`createdAt`): a lista fica na ordem de criação, da mais nova para a mais velha.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub created_ms: i64,
    /// Intervalo exato em ms quando não é um número inteiro de minutos. 0 = `every_minutes`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub every_ms: i64,
    /// Worktree nova: branch base (vazio = automática) e se começa do remoto.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base_ref: String,
    #[serde(default = "yes")]
    pub from_origin: bool,
    /// Checkout específico (o `existing_worktree` do T3). Preenchido = esse espaço de trabalho.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub checkout: String,
}

impl Default for Agendado {
    fn default() -> Self {
        Self {
            id: String::new(),
            thread: String::new(),
            prompt: String::new(),
            hour: 0,
            minute: 0,
            every_minutes: 0,
            weekdays_only: false,
            closed_too: false,
            last_ms: 0,
            enabled: false,
            name: String::new(),
            weekdays: Vec::new(),
            once_ms: 0,
            new_thread: false,
            worktree: false,
            model: String::new(),
            cli: String::new(),
            project: String::new(),
            cron: String::new(),
            fresh_session: false,
            catch_up: true,
            runs: Vec::new(),
            last_status: Estado::Never,
            last_error: String::new(),
            run_count: 0,
            last_run_ms: 0,
            created_ms: 0,
            every_ms: 0,
            base_ref: String::new(),
            from_origin: true,
            checkout: String::new(),
        }
    }
}

fn yes() -> bool {
    true
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

/// A agenda de uma automação, derivada dos campos (compatível com o arquivo da v0.1.0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Freq {
    Diaria,
    Semanal(Vec<u8>),
    Intervalo(u32),
    Data(i64),
    /// Expressão cron já gravada (pode estar inválida; a conferência não dispara nesse caso).
    Cron(String),
}

const DIAS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];

/// O que fazer com a automação agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vencimento {
    Nada,
    Rodar { recuperada: bool },
    /// O horário (ms) passou e não será recuperado.
    Perdida(i64),
}

impl Agendado {
    /// O intervalo em ms (o `everyMs` do T3), nunca abaixo de 1 minuto.
    pub fn interval_ms(&self) -> i64 {
        let ms = if self.every_ms > 0 { self.every_ms } else { self.every_minutes as i64 * MIN_MS };
        ms.max(MIN_MS)
    }

    /// Grava o intervalo: minutos inteiros em `every_minutes`; o resto também em `every_ms`.
    pub fn set_interval_ms(&mut self, ms: i64) {
        let ms = ms.max(MIN_MS);
        self.every_minutes = ((ms + MIN_MS / 2) / MIN_MS).max(1) as u32;
        self.every_ms = if ms % MIN_MS == 0 { 0 } else { ms };
    }

    /// O modo da conversa (`scheduledTaskThreadMode`).
    pub fn modo(&self) -> ModoConversa {
        if self.new_thread {
            ModoConversa::NovaConversa
        } else if self.fresh_session {
            ModoConversa::SessaoNova
        } else {
            ModoConversa::Continuar
        }
    }

    pub fn set_modo(&mut self, modo: ModoConversa) {
        self.new_thread = modo == ModoConversa::NovaConversa;
        self.fresh_session = modo == ModoConversa::SessaoNova;
    }

    /// A conversa ligada (o `threadId` do T3): vazia no modo conversa nova. Nas tarefas antigas de conversa nova,
    /// `thread` guarda a conversa base de onde a conversa nova copia agente e pasta; ela não é a conversa da tarefa.
    pub fn bound_thread(&self) -> Option<&str> {
        (!self.new_thread && !self.thread.is_empty()).then_some(self.thread.as_str())
    }

    /// O espaço de trabalho de uma conversa nova da tarefa.
    pub fn espaco(&self) -> Espaco {
        // Um espaço só marca a escolha enquanto o caminho não foi digitado (a validação do envio recusa vazio).
        if !self.checkout.is_empty() {
            Espaco::Checkout
        } else if self.worktree {
            Espaco::Worktree
        } else {
            Espaco::Raiz
        }
    }

    pub fn set_espaco(&mut self, espaco: Espaco, checkout: &str) {
        self.worktree = espaco == Espaco::Worktree;
        self.checkout = match (espaco, checkout.trim()) {
            (Espaco::Checkout, "") => " ".into(),
            (Espaco::Checkout, caminho) => caminho.to_owned(),
            _ => String::new(),
        };
    }

    /// `isSameSchedule`: mesma agenda (horário comparado como número, dias como conjunto, datas pelo instante).
    pub fn same_schedule(&self, other: &Agendado) -> bool {
        match (self.freq(), other.freq()) {
            (Freq::Intervalo(_), Freq::Intervalo(_)) => self.interval_ms() == other.interval_ms(),
            (Freq::Data(a), Freq::Data(b)) => a == b,
            (Freq::Cron(a), Freq::Cron(b)) => Cron::parse(&a).ok().map(|c| c.canonical()) == Cron::parse(&b).ok().map(|c| c.canonical()),
            (a @ (Freq::Diaria | Freq::Semanal(_)), b) => a == b && (self.hour, self.minute) == (other.hour, other.minute),
            _ => false,
        }
    }

    /// `requireFutureOnce`: uma data única ligada e já passada nunca rodaria, então salvar é um erro.
    pub fn require_future_once(&self, now_ms: i64) -> Result<(), &'static str> {
        match self.freq() {
            Freq::Data(t) if self.enabled && t <= now_ms => Err(PAST_ONCE_ERROR),
            _ => Ok(()),
        }
    }

    /// `markRunning`: começou a execução (antes do envio).
    pub fn mark_running(&mut self, now_ms: i64) {
        self.last_status = Estado::Running;
        self.last_run_ms = now_ms;
        self.last_error.clear();
    }

    /// `markCompleted`: o envio foi aceito (concluída) ou recusado (falhou com o motivo). Conta mais uma execução.
    pub fn mark_completed(&mut self, ok: bool, error: &str) {
        self.last_status = if ok { Estado::Succeeded } else { Estado::Failed };
        self.last_error = if ok { String::new() } else { error.to_owned() };
        self.run_count = self.run_count.saturating_add(1);
    }

    /// `recordRunOutcome`: o turno aceito terminou sem sucesso. Só vale para a execução começada em `started_ms`.
    pub fn record_outcome_failure(&mut self, started_ms: i64, error: &str) -> bool {
        if self.last_run_ms != started_ms || !(self.last_status == Estado::Succeeded || (self.last_status == Estado::Failed && self.last_error == HELD_ERROR)) {
            return false;
        }
        self.last_status = Estado::Failed;
        self.last_error = error.to_owned();
        true
    }

    /// Uma data única cujo turno concluiu a partir do horário dela foi gasta e some (a conversa fica).
    pub fn spent_by(&self, started_ms: i64) -> bool {
        matches!(self.freq(), Freq::Data(t) if started_ms >= t && self.last_run_ms == started_ms)
    }

    pub fn freq(&self) -> Freq {
        if self.once_ms > 0 {
            Freq::Data(self.once_ms)
        } else if self.every_minutes > 0 {
            Freq::Intervalo(self.every_minutes)
        } else if !self.cron.trim().is_empty() {
            Freq::Cron(self.cron.trim().to_owned())
        } else if !self.weekdays.is_empty() && self.weekdays.len() < 7 {
            let mut days: Vec<u8> = self.weekdays.iter().copied().filter(|d| *d < 7).collect();
            days.sort_unstable();
            days.dedup();
            Freq::Semanal(days)
        } else if self.weekdays_only {
            Freq::Semanal(vec![1, 2, 3, 4, 5])
        } else {
            Freq::Diaria
        }
    }

    pub fn title(&self) -> String {
        if !self.name.trim().is_empty() {
            return self.name.trim().to_owned();
        }
        let first = self.prompt.lines().next().unwrap_or("").trim();
        let short: String = first.chars().take(60).collect();
        if short.is_empty() { "Automação sem nome".into() } else { short }
    }

    pub fn describe(&self) -> String {
        self.describe_at(crate::ledger::local_offset_secs())
    }

    pub fn describe_at(&self, offset_secs: i64) -> String {
        let at = format!("{:02}:{:02}", self.hour, self.minute);
        let when = match self.freq() {
            Freq::Intervalo(n) if n % 60 == 0 && n >= 120 => format!("a cada {} h", n / 60),
            Freq::Intervalo(n) => format!("a cada {n} min"),
            Freq::Diaria => format!("todo dia às {at}"),
            Freq::Semanal(days) if days == [1, 2, 3, 4, 5] => format!("dias úteis às {at}"),
            Freq::Semanal(days) => format!("{} às {at}", days.iter().map(|d| DIAS[*d as usize]).collect::<Vec<_>>().join(", ")),
            Freq::Data(t) => {
                let (y, m, d, h, min) = civil(t + offset_secs * 1000);
                format!("uma vez, {d:02}/{m:02}/{y} às {h:02}:{min:02}")
            }
            Freq::Cron(expr) => match Cron::parse(&expr) {
                Ok(cron) => format!("cron {}", cron.canonical()),
                Err(_) => format!("cron inválido: {expr}"),
            },
        };
        if self.closed_too && !matches!(self.freq(), Freq::Data(_)) { format!("{when} · também com o app fechado") } else { when }
    }

    fn allowed(&self, weekday: i64) -> bool {
        match self.freq() {
            Freq::Semanal(days) => days.contains(&(weekday as u8)),
            _ => true,
        }
    }

    /// O horário mais recente (ms UTC) que já passou, para agendas de horário fixo e data única.
    pub fn last_slot(&self, now_ms: i64, offset_secs: i64) -> Option<i64> {
        match self.freq() {
            Freq::Intervalo(_) => None,
            Freq::Data(t) => (t <= now_ms).then_some(t),
            Freq::Cron(expr) => Cron::parse(&expr).ok().and_then(|cron| cron.last_at(now_ms, offset_secs)),
            _ => (0..=7).map(|d| today_slot(self, now_ms - d * DAY_MS, offset_secs)).find(|slot| *slot <= now_ms && self.allowed(weekday(slot + offset_secs * 1000))),
        }
    }

    /// A próxima execução no fuso de cada instante (horário de verão incluído). Os horários fixos usam o calendário
    /// local (`servico::agenda::proxima_no_fuso`); o resto, o fuso de agora.
    pub fn next_run_no_fuso(&self, now_ms: i64, regra: &dyn Fn(i64) -> i64) -> Option<i64> {
        let offset = regra(now_ms);
        match self.freq() {
            Freq::Diaria | Freq::Semanal(_) if self.enabled && !matches!(self.check(now_ms, offset), Vencimento::Rodar { .. }) => {
                let dias = match self.freq() {
                    Freq::Semanal(d) => d,
                    _ => Vec::new(),
                };
                crate::servico::agenda::proxima_no_fuso(&crate::servico::agenda::Agenda::HoraFixa { hora: self.hour, minuto: self.minute, dias }, now_ms, regra)
            }
            _ => self.next_run(now_ms, offset),
        }
    }

    /// A próxima execução prevista (ms UTC). `None` pausada ou com a data única já tratada.
    pub fn next_run(&self, now_ms: i64, offset_secs: i64) -> Option<i64> {
        if !self.enabled {
            return None;
        }
        match self.freq() {
            Freq::Data(t) => (t > self.last_ms).then_some(t),
            // Atrasada (app fechado): fica no passado e a tela mostra "agora".
            Freq::Intervalo(_) => Some(self.last_ms + self.interval_ms()),
            Freq::Cron(expr) => Cron::parse(&expr).ok().and_then(|cron| cron.next_after(now_ms, offset_secs)),
            _ => {
                if let Vencimento::Rodar { .. } = self.check(now_ms, offset_secs) {
                    return self.last_slot(now_ms, offset_secs);
                }
                (0..=8).map(|d| today_slot(self, now_ms + d * DAY_MS, offset_secs)).find(|slot| *slot > now_ms && self.allowed(weekday(slot + offset_secs * 1000)))
            }
        }
    }

    /// Venceu agora? Rodar (no horário ou recuperada), perdida ou nada.
    pub fn check(&self, now_ms: i64, offset_secs: i64) -> Vencimento {
        if !self.enabled || self.prompt.trim().is_empty() {
            return Vencimento::Nada;
        }
        if let Freq::Intervalo(_) = self.freq() {
            let every = self.interval_ms();
            let late = now_ms - self.last_ms;
            return if late >= every { Vencimento::Rodar { recuperada: self.last_ms > 0 && late >= 2 * every } } else { Vencimento::Nada };
        }
        let Some(slot) = self.last_slot(now_ms, offset_secs) else { return Vencimento::Nada };
        if slot <= self.last_ms {
            return Vencimento::Nada;
        }
        let late = now_ms - slot;
        // Como no T3 (`isMissedFixedTimeRun` só vale para horário fixo): a data única roda mesmo atrasada.
        if let Freq::Data(_) = self.freq() {
            return Vencimento::Rodar { recuperada: late > GRACE_MS };
        }
        let limit = if self.catch_up { LATE_LIMIT_MS } else { GRACE_MS };
        if late < limit { Vencimento::Rodar { recuperada: late > GRACE_MS } } else { Vencimento::Perdida(slot) }
    }

    /// Dias do Agendador do Windows quando o cron é um horário fixo (`M H * * dias`).
    pub fn cron_windows_days(&self) -> Option<Vec<u8>> {
        Cron::parse(self.cron.trim()).ok().and_then(|cron| cron.windows_days())
    }

    /// O horário atual já foi tratado (rodado, pulado ou perdido)?
    pub fn handled(&self, now_ms: i64, offset_secs: i64) -> bool {
        match self.freq() {
            Freq::Intervalo(_) => now_ms - self.last_ms < self.interval_ms() / 2,
            Freq::Data(t) => self.last_ms >= t,
            Freq::Cron(_) => self.last_slot(now_ms, offset_secs).is_none_or(|slot| slot <= self.last_ms),
            _ => self.last_slot(now_ms, offset_secs).is_some_and(|slot| slot <= self.last_ms),
        }
    }

    pub fn last_run(&self) -> Option<&Execucao> {
        self.runs.last()
    }

    pub fn push_run(&mut self, run: Execucao) {
        self.runs.push(run);
        if self.runs.len() > HISTORY {
            let extra = self.runs.len() - HISTORY;
            self.runs.drain(..extra);
        }
    }

    /// Fecha a execução começada em `at_ms` (se ainda estiver rodando).
    pub fn finish_run(&mut self, at_ms: i64, end_ms: i64, status: Status, output: &str) -> bool {
        match self.runs.iter_mut().rev().find(|r| r.at_ms == at_ms && r.status == Status::Rodando) {
            Some(run) => {
                run.status = status;
                run.end_ms = end_ms;
                run.output = clip(output);
                true
            }
            None => false,
        }
    }

    /// Uma cópia pausada, com outro id, sem histórico. Começa a contar da hora da cópia.
    pub fn duplicate(&self, id: String, now_ms: i64) -> Agendado {
        Agendado { id, name: format!("{} (cópia)", self.title()), enabled: false, runs: Vec::new(), last_ms: now_ms, closed_too: false, last_status: Estado::Never, last_error: String::new(), run_count: 0, last_run_ms: 0, created_ms: now_ms, ..self.clone() }
    }
}

/// Recorta a saída guardada no histórico.
pub fn clip(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= OUTPUT_CHARS {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(OUTPUT_CHARS).collect();
    out.push('…');
    out
}

pub fn load(path: &Path) -> Vec<Agendado> {
    load_com_corrompidas(path).0
}

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// O arquivo da agenda como lista de JSON. BOM (Notepad, PowerShell) não conta, e um arquivo bom com BOM é regravado
/// sem ele. Um arquivo que não se lê como lista fica onde está (a tela avisa) e só sai do lugar antes de alguém
/// gravar por cima (`preservar_se_ilegivel`).
fn ler_linhas(path: &Path) -> Vec<serde_json::Value> {
    let Ok(raw) = std::fs::read(path) else { return Vec::new() };
    let util = raw.strip_prefix(BOM).unwrap_or(&raw);
    let Ok(linhas) = serde_json::from_slice::<Vec<serde_json::Value>>(util) else { return Vec::new() };
    if util.len() != raw.len() {
        let _ = crate::contratos::escrita_atomica::escrever_atomico(path, util);
    }
    linhas
}

/// Antes de gravar: se o que está no disco não se lê como lista, vira `.corrompido` em vez de ser apagado.
fn preservar_se_ilegivel(path: &Path) -> std::io::Result<()> {
    let Ok(raw) = std::fs::read(path) else { return Ok(()) };
    let util = raw.strip_prefix(BOM).unwrap_or(&raw);
    if util.iter().all(u8::is_ascii_whitespace) || serde_json::from_slice::<Vec<serde_json::Value>>(util).is_ok() {
        return Ok(());
    }
    let nome = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "agenda".into());
    let mut destino = path.with_file_name(format!("{nome}.corrompido"));
    let mut n = 1;
    while destino.exists() {
        n += 1;
        destino = path.with_file_name(format!("{nome}.corrompido-{n}"));
    }
    // Sem conseguir guardar a cópia, a gravação não acontece: melhor o erro que a perda.
    std::fs::rename(path, &destino).or_else(|_| std::fs::copy(path, &destino).map(|_| ()))
}

/// As tarefas que se leem e as linhas que não (guardadas como estão). Como o T3 (`listDueTasks`), uma linha ruim não
/// derruba a lista nem some do arquivo.
fn load_com_corrompidas(path: &Path) -> (Vec<Agendado>, Vec<serde_json::Value>) {
    let linhas = ler_linhas(path);
    let mut list = Vec::new();
    let mut ruins = Vec::new();
    for linha in linhas {
        match serde_json::from_value::<Agendado>(linha.clone()) {
            Ok(mut a) => {
                normalize(&mut a);
                list.push(a);
            }
            Err(_) => ruins.push(linha),
        }
    }
    (list, ruins)
}

/// Tarefas gravadas antes dos campos do T3: estado, erro, contagem e início vêm do histórico; a criação, do id
/// (`a<ms>`). Idempotente: uma tarefa já normalizada não muda.
pub fn normalize(a: &mut Agendado) {
    if a.created_ms == 0 {
        a.created_ms = a.id.strip_prefix('a').and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
    }
    if a.last_status != Estado::Never || a.run_count > 0 {
        return;
    }
    let real: Vec<&Execucao> = a.runs.iter().filter(|r| !matches!(r.status, Status::Pulada | Status::Perdida)).collect();
    let Some(last) = real.last() else { return };
    a.run_count = real.len() as u32;
    a.last_run_ms = last.at_ms;
    (a.last_status, a.last_error) = match last.status {
        Status::Ok | Status::Rodando | Status::NaFila => (Estado::Succeeded, String::new()),
        Status::Interrompida => (Estado::Failed, INTERRUPTED_ERROR.to_owned()),
        _ => (Estado::Failed, failure_message(&last.output)),
    };
}

/// O motivo curto de uma execução que falhou: a primeira linha da resposta, ou o texto genérico do T3.
pub fn failure_message(output: &str) -> String {
    let first = output.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if first.is_empty() {
        return "A execução falhou.".into();
    }
    let short: String = first.chars().take(200).collect();
    if first.chars().count() > 200 { format!("{short}…") } else { short }
}

/// A ordem da lista do T3: criação mais nova primeiro, depois o id (não muda com ligar, rodar ou editar).
pub fn sort_for_list(list: &mut [Agendado]) {
    list.sort_by(|a, b| b.created_ms.cmp(&a.created_ms).then_with(|| a.id.cmp(&b.id)));
}

pub fn save(path: &Path, list: &[Agendado]) -> std::io::Result<()> {
    preservar_se_ilegivel(path)?;
    crate::contratos::escrita_atomica::escrever_atomico(path, &serde_json::to_vec_pretty(list).unwrap_or_default())
}

static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Lê, altera e grava o arquivo sob trava: quem grava parte sempre do que está no disco.
pub fn update<R>(path: &Path, change: impl FnOnce(&mut Vec<Agendado>) -> R) -> std::io::Result<R> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (mut list, ruins) = load_com_corrompidas(path);
    let before = list.clone();
    let out = change(&mut list);
    // A conferência roda a cada 20 s: sem mudança, o arquivo não é regravado.
    if list != before || !path.exists() {
        if ruins.is_empty() {
            save(path, &list)?;
        } else {
            // As linhas que não se leem voltam ao arquivo como estavam.
            let mut tudo: Vec<serde_json::Value> = list.iter().filter_map(|a| serde_json::to_value(a).ok()).collect();
            tudo.extend(ruins);
            crate::contratos::escrita_atomica::escrever_atomico(path, &serde_json::to_vec_pretty(&tudo).unwrap_or_default())?;
        }
    }
    Ok(out)
}

/// Altera só a automação `id`, partindo do disco. Falso se ela não existe mais.
pub fn modify(path: &Path, id: &str, change: impl FnOnce(&mut Agendado)) -> std::io::Result<bool> {
    update(path, |list| match list.iter_mut().find(|a| a.id == id) {
        Some(a) => {
            change(a);
            true
        }
        None => false,
    })
}

/// Dia da semana (0 = domingo) de um instante local em ms desde a época.
fn weekday(local_ms: i64) -> i64 {
    (local_ms.div_euclid(DAY_MS) + 4).rem_euclid(7)
}

/// Cron simples de 5 campos: `minuto hora dia mês dia-da-semana`.
/// Aceita `*`, listas, faixas, passos (`*/15`, `1-5`) e nomes de dia (`mon`).
/// Dia da semana 7 é domingo. Se dia do mês e dia da semana estão os dois restritos, vale um ou o outro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cron {
    minute: [bool; 60],
    hour: [bool; 24],
    dom: [bool; 32],
    month: [bool; 13],
    dow: [bool; 7],
    dom_any: bool,
    dow_any: bool,
}

impl Cron {
    pub fn parse(text: &str) -> Result<Self, String> {
        let fields: Vec<&str> = text.split_whitespace().collect();
        if fields.len() != 5 {
            return Err("O cron tem 5 campos: minuto hora dia mês dia-da-semana. Ex.: 0 9 * * 1-5.".into());
        }
        let mut cron = Self {
            minute: [false; 60],
            hour: [false; 24],
            dom: [false; 32],
            month: [false; 13],
            dow: [false; 7],
            dom_any: false,
            dow_any: false,
        };
        fill_field(fields[0], 0, 59, &mut cron.minute, false).map_err(|e| format!("Minuto: {e}"))?;
        fill_field(fields[1], 0, 23, &mut cron.hour, false).map_err(|e| format!("Hora: {e}"))?;
        cron.dom_any = fields[2] == "*";
        fill_field(fields[2], 1, 31, &mut cron.dom[1..], false).map_err(|e| format!("Dia do mês: {e}"))?;
        fill_field(fields[3], 1, 12, &mut cron.month[1..], false).map_err(|e| format!("Mês: {e}"))?;
        cron.dow_any = fields[4] == "*";
        fill_dow(fields[4], &mut cron.dow)?;
        Ok(cron)
    }

    pub fn canonical(&self) -> String {
        format!(
            "{} {} {} {} {}",
            canon_field(&self.minute, 0, 59),
            canon_field(&self.hour, 0, 23),
            if self.dom_any { "*".into() } else { canon_field(&self.dom[1..], 1, 31) },
            canon_field(&self.month[1..], 1, 12),
            if self.dow_any { "*".into() } else { canon_field(&self.dow, 0, 6) },
        )
    }

    pub fn single_minute(&self) -> Option<u8> {
        let values: Vec<u8> = (0..60).filter(|&i| self.minute[i]).map(|i| i as u8).collect();
        (values.len() == 1).then_some(values[0])
    }

    pub fn single_hour(&self) -> Option<u8> {
        let values: Vec<u8> = (0..24).filter(|&i| self.hour[i]).map(|i| i as u8).collect();
        (values.len() == 1).then_some(values[0])
    }

    /// Um só minuto, uma só hora, todo dia do mês e todo mês. `Some` com os dias (0 = domingo).
    pub fn windows_days(&self) -> Option<Vec<u8>> {
        let minutes: Vec<u8> = (0..60).filter(|&i| self.minute[i]).map(|i| i as u8).collect();
        let hours: Vec<u8> = (0..24).filter(|&i| self.hour[i]).map(|i| i as u8).collect();
        if minutes.len() != 1 || hours.len() != 1 || !self.dom_any || !self.month.iter().skip(1).all(|on| *on) {
            return None;
        }
        let mut days: Vec<u8> = (0..7).filter(|&d| self.dow[d]).map(|d| d as u8).collect();
        if days.is_empty() {
            return None;
        }
        if self.dow_any {
            days = (0..7).collect();
        }
        Some(days)
    }

    /// Próximo minuto estritamente depois de `now_ms`.
    pub fn next_after(&self, now_ms: i64, offset_secs: i64) -> Option<i64> {
        self.scan(now_ms, offset_secs, true)
    }

    /// Último minuto já começado, até 400 dias atrás.
    pub fn last_at(&self, now_ms: i64, offset_secs: i64) -> Option<i64> {
        self.scan(now_ms, offset_secs, false)
    }

    fn scan(&self, now_ms: i64, offset_secs: i64, forward: bool) -> Option<i64> {
        let local_now = now_ms + offset_secs * 1000;
        let today = local_now.div_euclid(DAY_MS);
        for step in 0..400 {
            let day = if forward { today + step } else { today - step };
            let (y, month, d, ..) = civil(day * DAY_MS);
            if month == 0 || month > 12 || !self.month[month as usize] {
                continue;
            }
            let wd = weekday(day * DAY_MS) as usize;
            let dom_ok = self.dom.get(d as usize).copied().unwrap_or(false);
            let day_ok = match (self.dom_any, self.dow_any) {
                (true, true) => true,
                (true, false) => self.dow[wd],
                (false, true) => dom_ok,
                (false, false) => dom_ok || self.dow[wd],
            };
            if !day_ok {
                continue;
            }
            let hours: Box<dyn Iterator<Item = u32>> = if forward { Box::new(0..24) } else { Box::new((0..24).rev()) };
            for hour in hours {
                if !self.hour[hour as usize] {
                    continue;
                }
                let minutes: Box<dyn Iterator<Item = u32>> = if forward { Box::new(0..60) } else { Box::new((0..60).rev()) };
                for minute in minutes {
                    if !self.minute[minute as usize] {
                        continue;
                    }
                    let local = day * DAY_MS + (hour as i64 * 60 + minute as i64) * MIN_MS;
                    let utc = local - offset_secs * 1000;
                    if forward && utc > now_ms {
                        return Some(utc);
                    }
                    if !forward && utc <= now_ms {
                        return Some(utc);
                    }
                }
            }
            let _ = y;
        }
        None
    }
}

fn fill_field(spec: &str, min: u32, max: u32, out: &mut [bool], names: bool) -> Result<(), String> {
    if out.len() < (max - min + 1) as usize {
        return Err("faixa interna curta".into());
    }
    if spec == "*" {
        for item in out.iter_mut().take((max - min + 1) as usize) {
            *item = true;
        }
        return Ok(());
    }
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err("campo vazio".into());
        }
        let (range, step) = part.split_once('/').unwrap_or((part, "1"));
        let step: u32 = step.parse().map_err(|_| format!("passo inválido em {part}"))?;
        if step == 0 {
            return Err("o passo não pode ser 0".into());
        }
        let (start, end) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            (parse_cron_num(a, min, max, names)?, parse_cron_num(b, min, max, names)?)
        } else {
            let n = parse_cron_num(range, min, max, names)?;
            (n, n)
        };
        if start > end || start < min || end > max {
            return Err(format!("{part} está fora de {min}–{max}"));
        }
        let mut n = start;
        while n <= end {
            out[(n - min) as usize] = true;
            n = n.saturating_add(step);
            if step == 0 {
                break;
            }
        }
    }
    if !out.iter().take((max - min + 1) as usize).any(|on| *on) {
        return Err("nenhum valor".into());
    }
    Ok(())
}

fn fill_dow(spec: &str, out: &mut [bool; 7]) -> Result<(), String> {
    if spec == "*" {
        out.fill(true);
        return Ok(());
    }
    // 7 é domingo. Nomes também. O domínio visível é 0–7 para a validação da faixa.
    let mut wide = [false; 8];
    fill_field(spec, 0, 7, &mut wide, true)?;
    for (i, on) in wide.iter().enumerate() {
        if *on {
            out[i % 7] = true;
        }
    }
    if !out.iter().any(|on| *on) {
        return Err("Dia da semana: nenhum valor".into());
    }
    Ok(())
}

fn parse_cron_num(raw: &str, min: u32, max: u32, names: bool) -> Result<u32, String> {
    let raw = raw.trim();
    if names {
        let name = raw.to_ascii_lowercase();
        let named = match name.as_str() {
            "sun" | "dom" => Some(0),
            "mon" | "seg" => Some(1),
            "tue" | "ter" => Some(2),
            "wed" | "qua" => Some(3),
            "thu" | "qui" => Some(4),
            "fri" | "sex" => Some(5),
            "sat" | "sab" | "sáb" => Some(6),
            _ => None,
        };
        if let Some(n) = named {
            return Ok(n);
        }
    }
    let n: u32 = raw.parse().map_err(|_| format!("«{raw}» não é um número"))?;
    if n < min || n > max {
        return Err(format!("{n} está fora de {min}–{max}"));
    }
    Ok(n)
}

fn canon_field(flags: &[bool], min: u32, max: u32) -> String {
    let values: Vec<u32> = (min..=max).filter(|&n| flags.get((n - min) as usize).copied().unwrap_or(false)).collect();
    if values.is_empty() {
        return "-".into();
    }
    if values.len() as u32 == max - min + 1 {
        return "*".into();
    }
    if let Some(step) = values.windows(2).all(|w| w[1] == w[0] + (values[1] - values[0])).then_some(values.get(1).copied().unwrap_or(0).saturating_sub(values[0]))
        && step > 1
        && values.first() == Some(&min)
        && values.last().is_some_and(|last| last + step > max)
    {
        return format!("*/{step}");
    }
    let mut parts = Vec::new();
    let mut i = 0;
    while i < values.len() {
        let start = values[i];
        let mut end = start;
        while i + 1 < values.len() && values[i + 1] == end + 1 {
            i += 1;
            end = values[i];
        }
        if end > start + 1 {
            parts.push(format!("{start}-{end}"));
        } else if end == start + 1 {
            parts.push(start.to_string());
            parts.push(end.to_string());
        } else {
            parts.push(start.to_string());
        }
        i += 1;
    }
    parts.join(",")
}

/// Automações de um projeto. Projeto vazio devolve a lista inteira.
pub fn of_project<'a>(list: &'a [Agendado], project: &str) -> Vec<&'a Agendado> {
    if project.is_empty() {
        return list.iter().collect();
    }
    list.iter().filter(|a| a.project == project).collect()
}

/// Automações ligadas a uma conversa.
pub fn of_thread<'a>(list: &'a [Agendado], thread: &str) -> Vec<&'a Agendado> {
    list.iter().filter(|a| a.thread == thread).collect()
}

/// O horário do dia de `now_ms` (em ms UTC) para quem está em `offset_secs`.
fn today_slot(a: &Agendado, now_ms: i64, offset_secs: i64) -> i64 {
    let local = now_ms + offset_secs * 1000;
    let day_start = local - local.rem_euclid(DAY_MS);
    day_start + (a.hour as i64 * 60 + a.minute as i64) * 60_000 - offset_secs * 1000
}

/// Venceu agora? (`offset_secs`: fuso local, ex.: -10800 em Brasília.)
pub fn due(a: &Agendado, now_ms: i64, offset_secs: i64) -> bool {
    matches!(a.check(now_ms, offset_secs), Vencimento::Rodar { .. })
}

/// (ano, mês, dia, hora, minuto) de um instante local em ms.
pub fn civil(local_ms: i64) -> (i64, u32, u32, u32, u32) {
    let days = local_ms.div_euclid(DAY_MS);
    let rest = local_ms.rem_euclid(DAY_MS) / MIN_MS;
    // Algoritmo de Howard Hinnant (days_from_civil invertido).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (rest / 60) as u32, (rest % 60) as u32)
}

pub(crate) fn days_for_tests(y: i64, m: u32, d: u32) -> i64 {
    days_from_civil(y, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "20/11" ou "20/11/2026" + hora e minuto → ms UTC. Sem ano: o próximo 20/11 a partir de hoje.
pub fn parse_date(text: &str, hour: u8, minute: u8, now_ms: i64, offset_secs: i64) -> Option<i64> {
    let parts: Vec<&str> = text.trim().split(['/', '-', '.']).map(str::trim).collect();
    let (d, m): (u32, u32) = (parts.first()?.parse().ok()?, parts.get(1)?.parse().ok()?);
    let (today_y, ..) = civil(now_ms + offset_secs * 1000);
    let y: i64 = match parts.get(2) {
        Some(y) if y.len() == 2 => 2000 + y.parse::<i64>().ok()?,
        Some(y) => y.parse().ok()?,
        None => today_y,
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let max = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].get(m.checked_sub(1)? as usize).copied()?;
    if d == 0 || d > max || hour > 23 || minute > 59 {
        return None;
    }
    let at = |y: i64| days_from_civil(y, m, d) * DAY_MS + (hour as i64 * 60 + minute as i64) * MIN_MS - offset_secs * 1000;
    let t = at(y);
    if parts.get(2).is_none() && t <= now_ms { Some(at(y + 1)) } else { Some(t) }
}

/// "hoje 07:00", "amanhã 07:00", "ontem 18:20", "sex 21/11 07:00" ou "21/11/2027 07:00".
pub fn when_label(ms: i64, now_ms: i64, offset_secs: i64) -> String {
    let local = ms + offset_secs * 1000;
    let (y, m, d, h, min) = civil(local);
    let day = local.div_euclid(DAY_MS) - (now_ms + offset_secs * 1000).div_euclid(DAY_MS);
    let (ny, ..) = civil(now_ms + offset_secs * 1000);
    match day {
        0 => format!("hoje {h:02}:{min:02}"),
        1 => format!("amanhã {h:02}:{min:02}"),
        -1 => format!("ontem {h:02}:{min:02}"),
        _ if y == ny => format!("{} {d:02}/{m:02} {h:02}:{min:02}", DIAS[weekday(local) as usize]),
        _ => format!("{d:02}/{m:02}/{y} {h:02}:{min:02}"),
    }
}

/// Duração curta: "40 s", "3 min", "1 h 05".
pub fn duration_label(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else {
        format!("{} h {:02}", s / 3600, s / 60 % 60)
    }
}

pub fn task_name(id: &str) -> String {
    format!("Rizoma\\{id}")
}

/// Argumentos do `schtasks /Create` para o agendamento (sem executar nada). `None` para data única, que não vai
/// ao Agendador do Windows (o formato de data do `schtasks` depende do idioma do sistema).
pub fn schtasks_create(a: &Agendado, exe: &Path) -> Vec<String> {
    const WIN: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    let mut args: Vec<String> = vec!["/Create".into(), "/F".into(), "/TN".into(), task_name(&a.id), "/TR".into(), format!("\"{}\" --agendado {}", exe.display(), a.id)];
    match a.freq() {
        Freq::Intervalo(n) => args.extend(["/SC".into(), "MINUTE".into(), "/MO".into(), n.min(1439).to_string()]),
        Freq::Semanal(days) => args.extend(["/SC".into(), "WEEKLY".into(), "/D".into(), days.iter().map(|d| WIN[*d as usize]).collect::<Vec<_>>().join(",")]),
        Freq::Diaria | Freq::Data(_) => args.extend(["/SC".into(), "DAILY".into()]),
        Freq::Cron(_) => {
            let days = a.cron_windows_days().unwrap_or_else(|| (0..7).collect());
            if days.len() >= 7 {
                args.extend(["/SC".into(), "DAILY".into()]);
            } else {
                args.extend(["/SC".into(), "WEEKLY".into(), "/D".into(), days.iter().map(|d| WIN[*d as usize]).collect::<Vec<_>>().join(",")]);
            }
        }
    }
    args.extend(["/ST".into(), format!("{:02}:{:02}", a.hour, a.minute)]);
    args
}

pub fn schtasks_delete(id: &str) -> Vec<String> {
    vec!["/Delete".into(), "/F".into(), "/TN".into(), task_name(id)]
}

fn schtasks(args: &[String]) -> Result<(), String> {
    let mut cmd = std::process::Command::new("schtasks");
    cmd.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let out = crate::local::hidden(&mut cmd).output().map_err(|e| format!("Agendador do Windows indisponível: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Registra (ou apaga) a tarefa do Windows conforme `closed_too`. Rodar fora da thread da janela.
pub fn sync_windows_task(a: &Agendado, exe: &Path) -> Result<(), String> {
    if a.closed_too && a.enabled && !matches!(a.freq(), Freq::Data(_)) {
        if matches!(a.freq(), Freq::Cron(_)) && a.cron_windows_days().is_none() {
            let _ = schtasks(&schtasks_delete(&a.id));
            return Err("Essa expressão cron não cabe no Agendador do Windows. Ela roda com o app aberto.".into());
        }
        schtasks(&schtasks_create(a, exe))
    } else {
        let _ = schtasks(&schtasks_delete(&a.id));
        Ok(())
    }
}

pub fn remove_windows_task(id: &str) {
    let _ = schtasks(&schtasks_delete(id));
}

pub fn mark_pending(dir: &Path, id: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(PENDING))?;
    writeln!(f, "{id}")
}

/// Lê e esvazia a lista de pendentes (ids únicos, na ordem). O arquivo é renomeado para `.lendo` antes de ser lido:
/// um disparo que o `--agendado` acrescenta durante a leitura cai num arquivo novo, nunca no que vai ser apagado. Um
/// `.lendo` que sobrou de uma leitura interrompida é lido junto.
pub fn take_pending(dir: &Path) -> Vec<String> {
    let path = dir.join(PENDING);
    let lendo = dir.join(format!("{PENDING}.lendo"));
    let mut raw = std::fs::read_to_string(&lendo).unwrap_or_default();
    if std::fs::rename(&path, &lendo).is_ok() {
        raw.push('\n');
        raw.push_str(&std::fs::read_to_string(&lendo).unwrap_or_default());
    }
    let _ = std::fs::remove_file(&lendo);
    let mut out: Vec<String> = Vec::new();
    for id in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !out.iter().any(|o| o == id) {
            out.push(id.to_owned());
        }
    }
    out
}

/// O app está aberto (carimbo de vida com menos de 10 s).
pub fn app_alive(dir: &Path) -> bool {
    std::fs::metadata(dir.join(APP_ALIVE))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age.as_secs() < 10)
}

/// Na janela: o carimbo de vida do app, a cada 3 s, numa thread própria.
pub fn start_heartbeat(dir: PathBuf) {
    let _ = std::thread::Builder::new().name("agenda-vivo".into()).spawn(move || {
        loop {
            let _ = std::fs::write(dir.join(APP_ALIVE), crate::threads::now_ms().to_string());
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
    });
}

/// Um disparo: a automação (cópia do momento) e o que o disparou.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disparo {
    pub item: Agendado,
    pub trigger: Gatilho,
}

/// Uma conferência: o que venceu (marcando o horário como tratado) mais os pendentes do Agendador do Windows.
/// Horários perdidos entram no histórico como "perdida" e não disparam.
pub fn collect_runs(dir: &Path, now_ms: i64, offset_secs: i64) -> Vec<Disparo> {
    let path = dir.join(FILE);
    let pending = take_pending(dir);
    if !path.exists() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let _ = update(&path, |list| {
        for a in list.iter_mut() {
            // `listDueTasks`: uma tarefa ainda começando (rodando) não dispara de novo; o horário espera por ela.
            if a.last_status == Estado::Running {
                continue;
            }
            let check = a.check(now_ms, offset_secs);
            // O pendente do Windows só vale para um horário que o app ainda não tratou (com o app aberto, o app já
            // disparou no horário e o pendente chega depois).
            let windows = a.enabled && pending.contains(&a.id) && !a.handled(now_ms, offset_secs);
            match check {
                Vencimento::Rodar { recuperada } => {
                    a.last_ms = now_ms;
                    out.push(Disparo { item: a.clone(), trigger: if recuperada { Gatilho::Recuperada } else { Gatilho::Agenda } });
                }
                _ if windows => {
                    a.last_ms = now_ms;
                    out.push(Disparo { item: a.clone(), trigger: Gatilho::Windows });
                }
                Vencimento::Perdida(slot) => {
                    a.last_ms = now_ms;
                    a.push_run(Execucao { at_ms: slot, end_ms: slot, status: Status::Perdida, output: "O app estava fechado no horário.".into(), ..Default::default() });
                    // `rescheduleMissedRun`: a próxima é recalculada e a tarefa mostra o motivo.
                    a.last_status = Estado::Failed;
                    a.last_error = MISSED_ERROR.to_owned();
                }
                _ => {}
            }
        }
    });
    out
}

/// Compatível com a v0.1.0: `(conversa, pedido, id)`.
pub fn collect(dir: &Path, now_ms: i64, offset_secs: i64) -> Vec<(String, String, String)> {
    collect_runs(dir, now_ms, offset_secs).into_iter().map(|d| (d.item.thread, d.item.prompt, d.item.id)).collect()
}

/// Ao abrir: o que estava "rodando" quando o app fechou vira "interrompida". Devolve quantas mudaram.
pub fn mark_interrupted(list: &mut [Agendado], now_ms: i64) -> usize {
    let mut n = 0;
    for run in list.iter_mut().flat_map(|a| a.runs.iter_mut()).filter(|r| r.status == Status::Rodando) {
        run.status = Status::Interrompida;
        run.end_ms = now_ms;
        run.output = "O Rizoma fechou antes do fim do turno.".into();
        n += 1;
    }
    n
}

/// Um modelo pronto: só preenche o formulário.
pub struct Modelo {
    pub name: &'static str,
    pub prompt: &'static str,
    pub hour: u8,
    pub minute: u8,
    pub weekdays: &'static [u8],
    pub every_minutes: u32,
    pub new_thread: bool,
}

pub const MODELOS: &[Modelo] = &[
    Modelo {
        name: "Revisão diária do repositório",
        prompt: "Revise as mudanças do último dia neste projeto (git log e diff). Aponte bugs prováveis, testes faltando e riscos, em tópicos curtos. Não altere arquivos.",
        hour: 8,
        minute: 0,
        weekdays: &[1, 2, 3, 4, 5],
        every_minutes: 0,
        new_thread: true,
    },
    Modelo {
        name: "Rodar os testes",
        prompt: "Rode a suíte de testes do projeto. Se algo falhar, explique a causa provável e proponha a correção, sem aplicar.",
        hour: 0,
        minute: 0,
        weekdays: &[],
        every_minutes: 120,
        new_thread: false,
    },
    Modelo {
        name: "Resumo semanal dos commits",
        prompt: "Resuma os commits da última semana deste projeto em português: o que mudou, o que ficou pendente e o que merece atenção.",
        hour: 17,
        minute: 0,
        weekdays: &[5],
        every_minutes: 0,
        new_thread: true,
    },
    Modelo {
        name: "Dependências desatualizadas",
        prompt: "Liste as dependências desatualizadas ou com aviso de segurança deste projeto e diga quais atualizar primeiro. Não altere arquivos.",
        hour: 9,
        minute: 0,
        weekdays: &[1],
        every_minutes: 0,
        new_thread: true,
    },
    Modelo {
        name: "Rascunho das notas de versão",
        prompt: "Escreva um rascunho das notas de versão com o que entrou desde a última tag, agrupado por novidades, correções e mudanças internas.",
        hour: 16,
        minute: 0,
        weekdays: &[5],
        every_minutes: 0,
        new_thread: true,
    },
];

impl Modelo {
    pub fn apply(&self, a: &mut Agendado) {
        a.name = self.name.into();
        a.prompt = self.prompt.into();
        a.hour = self.hour;
        a.minute = self.minute;
        a.weekdays = self.weekdays.to_vec();
        a.weekdays_only = false;
        a.every_minutes = self.every_minutes;
        a.once_ms = 0;
        a.cron.clear();
        a.new_thread = self.new_thread;
        a.fresh_session = false;
    }
}

#[cfg(test)]
#[path = "../tests/regression/agenda_apagada_por_bom_ou_json_corrompido.rs"]
mod agenda_apagada_por_bom_ou_json_corrompido;

#[cfg(test)]
mod tests {
    use super::*;

    const BRT: i64 = -3 * 3600;
    /// 2026-11-19 (quinta) 10:00 UTC = 07:00 em Brasília.
    const QUI_7H_BRT: i64 = 1_795_082_400_000;

    fn diario(h: u8, m: u8) -> Agendado {
        Agendado { id: "a1".into(), thread: "t1".into(), prompt: "rode os testes".into(), hour: h, minute: m, enabled: true, ..Default::default() }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rizoma-agenda-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn diario_vence_no_horario_local_uma_vez_por_dia() {
        let mut a = diario(7, 0);
        assert!(!due(&a, QUI_7H_BRT - 60_000, BRT), "06:59 ainda não");
        assert!(due(&a, QUI_7H_BRT, BRT), "07:00 vence");
        a.last_ms = QUI_7H_BRT;
        assert!(!due(&a, QUI_7H_BRT + 3_600_000, BRT), "já rodou hoje");
        assert!(due(&a, QUI_7H_BRT + DAY_MS, BRT), "amanhã vence de novo");
    }

    #[test]
    fn horario_perdido_roda_ate_12h_depois_e_nao_depois_disso() {
        let a = diario(7, 0);
        assert!(due(&a, QUI_7H_BRT + 5 * 3_600_000, BRT));
        assert!(!due(&a, QUI_7H_BRT + 13 * 3_600_000, BRT));
    }

    #[test]
    fn dias_uteis_pula_sabado_e_domingo() {
        let mut a = diario(7, 0);
        a.weekdays_only = true;
        assert!(due(&a, QUI_7H_BRT, BRT), "quinta");
        assert!(!due(&a, QUI_7H_BRT + 2 * DAY_MS, BRT), "sábado");
        assert!(!due(&a, QUI_7H_BRT + 3 * DAY_MS, BRT), "domingo");
        assert!(due(&a, QUI_7H_BRT + 4 * DAY_MS, BRT), "segunda");
    }

    #[test]
    fn a_cada_n_minutos_e_desligado_e_pedido_vazio() {
        let mut a = diario(0, 0);
        a.every_minutes = 30;
        a.last_ms = QUI_7H_BRT;
        assert!(!due(&a, QUI_7H_BRT + 29 * 60_000, BRT));
        assert!(due(&a, QUI_7H_BRT + 30 * 60_000, BRT));
        a.enabled = false;
        assert!(!due(&a, QUI_7H_BRT + 60 * 60_000, BRT));
        let mut b = diario(7, 0);
        b.prompt = "  ".into();
        assert!(!due(&b, QUI_7H_BRT, BRT));
    }

    #[test]
    fn argumentos_do_agendador_do_windows() {
        let mut a = diario(7, 5);
        let exe = Path::new(r"C:\Users\x\AppData\Local\Rizoma\desktop\Rizoma.exe");
        assert_eq!(
            schtasks_create(&a, exe),
            ["/Create", "/F", "/TN", r"Rizoma\a1", "/TR", r#""C:\Users\x\AppData\Local\Rizoma\desktop\Rizoma.exe" --agendado a1"#, "/SC", "DAILY", "/ST", "07:05"]
        );
        a.weekdays_only = true;
        assert!(schtasks_create(&a, exe).windows(4).any(|w| w == ["/SC", "WEEKLY", "/D", "MON,TUE,WED,THU,FRI"]));
        a.every_minutes = 90;
        assert!(schtasks_create(&a, exe).windows(4).any(|w| w == ["/SC", "MINUTE", "/MO", "90"]));
        assert_eq!(schtasks_delete("a1"), ["/Delete", "/F", "/TN", r"Rizoma\a1"]);
        assert_eq!(a.describe(), "a cada 90 min");
        let mut b = diario(9, 0);
        b.weekdays = vec![5, 1, 3];
        assert!(schtasks_create(&b, exe).windows(4).any(|w| w == ["/SC", "WEEKLY", "/D", "MON,WED,FRI"]));
    }

    #[test]
    fn pendentes_do_windows_disparam_uma_vez_e_a_lista_e_gravada() {
        let dir = temp_dir("pend");
        let mut a = diario(23, 59);
        a.closed_too = true;
        save(&dir.join(FILE), &[a]).unwrap();
        mark_pending(&dir, "a1").unwrap();
        mark_pending(&dir, "a1").unwrap();
        mark_pending(&dir, "sumiu").unwrap();
        let fired = collect(&dir, QUI_7H_BRT, BRT);
        assert_eq!(fired, [("t1".to_owned(), "rode os testes".to_owned(), "a1".to_owned())]);
        assert!(collect(&dir, QUI_7H_BRT + 1000, BRT).is_empty(), "pendente já consumido");
        assert_eq!(load(&dir.join(FILE))[0].last_ms, QUI_7H_BRT);
        assert!(!app_alive(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dias_da_semana_escolhidos_e_proxima_execucao() {
        let mut a = diario(9, 0);
        a.weekdays = vec![1, 3, 5];
        a.last_ms = QUI_7H_BRT;
        assert_eq!(a.describe_at(BRT), "seg, qua, sex às 09:00");
        // Quinta 07:00 → próxima é sexta 09:00.
        assert_eq!(a.next_run(QUI_7H_BRT, BRT), Some(QUI_7H_BRT + DAY_MS + 2 * 3_600_000));
        assert!(!due(&a, QUI_7H_BRT + 2 * 3_600_000, BRT), "quinta não está na lista");
        assert!(due(&a, QUI_7H_BRT + DAY_MS + 2 * 3_600_000, BRT), "sexta 09:00");
        // Sexta depois das 9 já tratada → segunda 09:00.
        a.last_ms = QUI_7H_BRT + DAY_MS + 2 * 3_600_000;
        assert_eq!(a.next_run(QUI_7H_BRT + DAY_MS + 3 * 3_600_000, BRT), Some(QUI_7H_BRT + 4 * DAY_MS + 2 * 3_600_000));
        a.enabled = false;
        assert_eq!(a.next_run(QUI_7H_BRT, BRT), None, "pausada não tem próxima");
    }

    #[test]
    fn intervalo_proxima_e_data_unica_roda_uma_vez() {
        let mut a = diario(0, 0);
        a.every_minutes = 120;
        a.last_ms = QUI_7H_BRT;
        assert_eq!(a.next_run(QUI_7H_BRT + 60_000, BRT), Some(QUI_7H_BRT + 2 * 3_600_000));
        assert_eq!(a.describe_at(BRT), "a cada 2 h");
        let mut b = diario(0, 0);
        b.once_ms = QUI_7H_BRT + 3_600_000;
        b.last_ms = QUI_7H_BRT - 1000;
        assert_eq!(b.describe_at(BRT), "uma vez, 19/11/2026 às 08:00");
        assert!(!due(&b, QUI_7H_BRT, BRT));
        assert_eq!(b.next_run(QUI_7H_BRT, BRT), Some(QUI_7H_BRT + 3_600_000));
        assert!(due(&b, QUI_7H_BRT + 3_600_000, BRT));
        b.last_ms = QUI_7H_BRT + 3_600_000;
        assert!(!due(&b, QUI_7H_BRT + 2 * 3_600_000, BRT), "não repete");
        assert_eq!(b.next_run(QUI_7H_BRT + 2 * 3_600_000, BRT), None);
    }

    #[test]
    fn perdida_sem_recuperar_passa_da_margem_de_10_min_e_vai_para_o_historico() {
        let dir = temp_dir("perdida");
        let mut a = diario(7, 0);
        a.catch_up = false;
        a.last_ms = QUI_7H_BRT - DAY_MS;
        assert_eq!(a.check(QUI_7H_BRT + 5 * 60_000, BRT), Vencimento::Rodar { recuperada: false }, "dentro da margem do T3");
        assert_eq!(a.check(QUI_7H_BRT + 3_600_000, BRT), Vencimento::Perdida(QUI_7H_BRT));
        a.catch_up = true;
        assert_eq!(a.check(QUI_7H_BRT + 3_600_000, BRT), Vencimento::Rodar { recuperada: true });
        a.catch_up = false;
        save(&dir.join(FILE), &[a]).unwrap();
        assert!(collect_runs(&dir, QUI_7H_BRT + 3_600_000, BRT).is_empty());
        let saved = load(&dir.join(FILE));
        assert_eq!(saved[0].runs.len(), 1);
        assert_eq!(saved[0].runs[0].status, Status::Perdida);
        assert_eq!(saved[0].runs[0].at_ms, QUI_7H_BRT);
        assert!(collect_runs(&dir, QUI_7H_BRT + 3_700_000, BRT).is_empty());
        assert_eq!(load(&dir.join(FILE))[0].runs.len(), 1, "a perdida é registrada uma vez só");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recuperada_ao_abrir_dispara_uma_vez_com_o_gatilho_certo() {
        let dir = temp_dir("recup");
        let mut a = diario(7, 0);
        a.last_ms = QUI_7H_BRT - DAY_MS;
        save(&dir.join(FILE), &[a]).unwrap();
        let fired = collect_runs(&dir, QUI_7H_BRT + 4 * 3_600_000, BRT);
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].trigger, Gatilho::Recuperada);
        assert!(collect_runs(&dir, QUI_7H_BRT + 4 * 3_600_000 + 20_000, BRT).is_empty(), "não repete");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Defeito: a janela gravava a lista em cache por cima do arquivo; pausar uma automação logo depois de a conferência
    /// gravar o disparo de outra apagava a hora do disparo, e o pedido rodava de novo na conferência seguinte.
    #[test]
    fn pausar_na_janela_nao_apaga_o_disparo_gravado_pela_conferencia() {
        let dir = temp_dir("corrida");
        let path = dir.join(FILE);
        let mut b = diario(7, 0);
        b.id = "b".into();
        save(&path, &[diario(7, 0), b]).unwrap();
        let mut stale = load(&path); // a janela leu antes do disparo
        assert_eq!(collect_runs(&dir, QUI_7H_BRT, BRT).len(), 2);
        let fired = std::fs::read(&path).unwrap();
        // O caminho antigo (gravar a lista do cache) reproduz o defeito: a1 roda de novo.
        stale[1].enabled = false;
        save(&path, &stale).unwrap();
        assert_eq!(collect_runs(&dir, QUI_7H_BRT + 20_000, BRT).len(), 1, "o caminho antigo deveria reproduzir o disparo duplo");
        // O caminho da tela agora: altera só "b", partindo do disco.
        std::fs::write(&path, fired).unwrap();
        assert!(modify(&path, "b", |a| a.enabled = false).unwrap());
        assert!(collect_runs(&dir, QUI_7H_BRT + 20_000, BRT).is_empty(), "o disparo de a1 foi apagado e ele rodou de novo");
        assert!(!modify(&path, "sumiu", |a| a.enabled = false).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Defeito: com "rodar também com o app fechado" e o app aberto, o app disparava no horário e, 20 s depois, o
    /// pendente deixado pelo Agendador do Windows disparava o mesmo pedido de novo.
    #[test]
    fn pendente_do_windows_nao_repete_o_que_o_app_ja_rodou() {
        let dir = temp_dir("dupla");
        let mut a = diario(7, 0);
        a.closed_too = true;
        a.last_ms = QUI_7H_BRT - DAY_MS;
        let mut b = diario(0, 0);
        b.id = "b".into();
        b.closed_too = true;
        b.every_minutes = 60;
        b.last_ms = QUI_7H_BRT - 3_600_000;
        save(&dir.join(FILE), &[a, b]).unwrap();
        assert_eq!(collect_runs(&dir, QUI_7H_BRT + 5_000, BRT).len(), 2, "o app dispara os dois no horário");
        mark_pending(&dir, "a1").unwrap();
        mark_pending(&dir, "b").unwrap();
        assert!(collect_runs(&dir, QUI_7H_BRT + 25_000, BRT).is_empty(), "o pendente do Windows repetiu o disparo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A conferência a cada 20 s não pode regravar o arquivo quando nada venceu (a tela relê quando ele muda).
    #[test]
    fn conferencia_sem_mudanca_nao_regrava_o_arquivo() {
        let dir = temp_dir("quieto");
        let mut a = diario(7, 0);
        a.last_ms = QUI_7H_BRT;
        save(&dir.join(FILE), &[a]).unwrap();
        let before = std::fs::read_to_string(dir.join(FILE)).unwrap();
        std::fs::write(dir.join(FILE), format!("{before}\n")).unwrap();
        assert!(collect_runs(&dir, QUI_7H_BRT + 60_000, BRT).is_empty());
        assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().ends_with("]\n"), "regravou o arquivo sem mudança");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn historico_guarda_as_ultimas_e_fecha_a_execucao_certa() {
        let mut a = diario(7, 0);
        for i in 0..30 {
            a.push_run(Execucao { at_ms: i, status: Status::Ok, ..Default::default() });
        }
        assert_eq!(a.runs.len(), HISTORY);
        assert_eq!(a.runs[0].at_ms, 5);
        a.push_run(Execucao { at_ms: 100, ..Default::default() });
        assert!(a.finish_run(100, 160, Status::Ok, &"x".repeat(5000)));
        assert!(!a.finish_run(100, 170, Status::Falhou, "de novo"), "já fechada");
        let last = a.last_run().unwrap();
        assert_eq!((last.status, last.end_ms), (Status::Ok, 160));
        assert_eq!(last.output.chars().count(), OUTPUT_CHARS + 1);
        let mut list = vec![a.clone()];
        list[0].push_run(Execucao { at_ms: 200, ..Default::default() });
        assert_eq!(mark_interrupted(&mut list, 300), 1);
        assert_eq!(list[0].last_run().unwrap().status, Status::Interrompida);
    }

    #[test]
    fn duplicar_cria_copia_pausada_sem_historico() {
        let mut a = diario(7, 0);
        a.name = "Revisão".into();
        a.closed_too = true;
        a.push_run(Execucao { at_ms: 1, status: Status::Ok, ..Default::default() });
        let b = a.duplicate("a2".into(), QUI_7H_BRT);
        assert_eq!((b.id.as_str(), b.name.as_str(), b.enabled, b.runs.len(), b.closed_too), ("a2", "Revisão (cópia)", false, 0, false));
        assert_eq!((b.prompt, b.hour, b.thread), (a.prompt, a.hour, a.thread));
    }

    #[test]
    fn datas_rotulos_e_arquivo_antigo() {
        assert_eq!(civil(QUI_7H_BRT + BRT * 1000), (2026, 11, 19, 7, 0));
        assert_eq!(parse_date("20/11/2026", 9, 30, QUI_7H_BRT, BRT), Some(QUI_7H_BRT + DAY_MS + 150 * 60_000));
        assert_eq!(parse_date("19/11", 6, 0, QUI_7H_BRT, BRT), Some(QUI_7H_BRT - 3_600_000 + 365 * DAY_MS), "sem ano e já passou: ano que vem");
        assert_eq!(parse_date("31/02/2027", 9, 0, QUI_7H_BRT, BRT), None);
        assert_eq!(parse_date("amanhã", 9, 0, QUI_7H_BRT, BRT), None);
        assert_eq!(when_label(QUI_7H_BRT, QUI_7H_BRT, BRT), "hoje 07:00");
        assert_eq!(when_label(QUI_7H_BRT + DAY_MS, QUI_7H_BRT, BRT), "amanhã 07:00");
        assert_eq!(when_label(QUI_7H_BRT - DAY_MS, QUI_7H_BRT, BRT), "ontem 07:00");
        assert_eq!(when_label(QUI_7H_BRT + 4 * DAY_MS, QUI_7H_BRT, BRT), "seg 23/11 07:00");
        assert_eq!(duration_label(3_900_000), "1 h 05");
        // O arquivo da v0.1.0 continua legível e ganha os padrões novos.
        let old: Vec<Agendado> = serde_json::from_str(r#"[{"id":"a1","thread":"t1","prompt":"p","hour":7,"minute":0,"weekdays_only":true}]"#).unwrap();
        assert!(old[0].enabled && old[0].catch_up && !old[0].new_thread);
        assert_eq!(old[0].freq(), Freq::Semanal(vec![1, 2, 3, 4, 5]));
        assert_eq!(old[0].title(), "p");
    }

    #[test]
    fn modelos_prontos_preenchem_o_formulario() {
        assert!(MODELOS.len() >= 4);
        let mut a = Agendado::default();
        MODELOS[0].apply(&mut a);
        assert_eq!(a.title(), "Revisão diária do repositório");
        assert_eq!(a.freq(), Freq::Semanal(vec![1, 2, 3, 4, 5]));
        assert!(a.new_thread);
        MODELOS[1].apply(&mut a);
        assert_eq!(a.freq(), Freq::Intervalo(120));
    }
}
