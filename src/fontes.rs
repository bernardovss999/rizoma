//! Dados vivos do ecossistema: bots, rotinas, esteiras, uso e assinaturas.
//!
//! Tudo é lido na hora e em modo somente leitura:
//! - `openbot.db` (bots, rotinas, execuções, workflows, mensagens entre bots, uso por bot);
//! - `~/.claude.json` (plano e uso semanal que o próprio Claude Code guarda em cache);
//! - o rollout mais recente do Codex em `~/.codex/sessions` (plano e limites de 5 h e da semana);
//! - `opencode.db` e o `state.db` do Hermes (tokens e custo por sessão).
//!
//! Nada aqui lê arquivos de credenciais (`.credentials.json`, `auth.json`, `.env`). E-mails saem mascarados.
//! O [`Watch`] confere a data de modificação dos arquivos de configuração e dos bancos para o app
//! atualizar as telas assim que algo muda.

use serde::Deserialize;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Fontes {
    #[serde(default)]
    pub bots: Vec<BotInfo>,
    #[serde(default)]
    pub routines: Vec<Routine>,
    #[serde(default)]
    pub channel_routines: Vec<ChannelRoutine>,
    #[serde(default)]
    pub workflows: Vec<Workflow>,
    #[serde(default)]
    pub chains: Vec<Chain>,
    #[serde(default)]
    pub webhooks: u32,
    /// Cadeias configuradas numa rotina: quando ela roda, um bot passa o resultado para outro.
    #[serde(default)]
    pub flow_links: Vec<FlowLink>,
    /// Destinos externos do resultado de rotinas (Slack, Discord…).
    #[serde(default)]
    pub destinations: u32,
    #[serde(default)]
    pub usage: Vec<Usage>,
    #[serde(default)]
    pub subs: Subs,
    #[serde(default)]
    pub cwds: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
    #[serde(default)]
    pub read_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct BotInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
    #[serde(default)]
    pub access: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Routine {
    pub id: String,
    pub agent_id: String,
    pub name: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub schedule: Value,
    #[serde(default)]
    pub next_run: String,
    #[serde(default)]
    pub last_status: String,
    #[serde(default)]
    pub last_at: String,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub last_output: String,
    #[serde(default)]
    pub ok7: u32,
    #[serde(default)]
    pub failed7: u32,
    #[serde(default)]
    pub instruction: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct ChannelRoutine {
    pub channel: String,
    #[serde(default)]
    pub archived: bool,
    pub name: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub schedule: Value,
    #[serde(default)]
    pub next_run: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Workflow {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub schedule: Value,
    #[serde(default)]
    pub next_run: String,
    #[serde(default)]
    pub runs: u32,
    #[serde(default)]
    pub nodes: u32,
    #[serde(default)]
    pub last_status: String,
    #[serde(default)]
    pub last_at: String,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub agents: Vec<String>,
}

/// Mensagens de um bot para outro nos últimos 30 dias: uma esteira bot→bot.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Chain {
    pub from: String,
    pub to: String,
    pub count: u32,
    #[serde(default)]
    pub last_at: String,
    #[serde(default)]
    pub sample: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct FlowLink {
    #[serde(default)]
    pub link_id: String,
    pub routine_id: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub instruction: String,
}

/// Uso de um bot com um modelo nos últimos 30 dias, como o OpenBot registra.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Usage {
    pub agent_id: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub turns: u64,
    #[serde(default)]
    pub input: u64,
    #[serde(default)]
    pub cached: u64,
    #[serde(default)]
    pub output: u64,
    #[serde(default)]
    pub cost: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Subs {
    #[serde(default)]
    pub claude: Option<Claude>,
    /// Conta do aplicativo Claude Desktop (`plan-usage-history.json`). Sem nome de plano e sem preço.
    #[serde(default)]
    pub desktop: Option<Claude>,
    #[serde(default)]
    pub codex: Option<Codex>,
    #[serde(default)]
    pub opencode: Option<Totals>,
    #[serde(default)]
    pub hermes: Option<Totals>,
    #[serde(default)]
    pub grok: Option<Grok>,
}

/// A conta do Grok normal: plano do cache de configurações e sessões locais dos últimos 30 dias.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Grok {
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub fetched_at: String,
    #[serde(default)]
    pub sessions: u64,
    #[serde(default)]
    pub messages: u64,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub last_at: String,
    #[serde(default)]
    pub version: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Window {
    pub pct: f64,
    #[serde(default)]
    pub resets: String,
    #[serde(default)]
    pub minutes: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Claude {
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub org_type: String,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub billing: String,
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub week: Option<Window>,
    #[serde(default)]
    pub five: Option<Window>,
    #[serde(default)]
    pub fetched_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Codex {
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub primary: Option<Window>,
    #[serde(default)]
    pub secondary: Option<Window>,
    #[serde(default)]
    pub credits: String,
    #[serde(default)]
    pub at: String,
    /// `true`: lido agora da conta pelo `codex app-server`; `false`: do último turno gravado em disco.
    #[serde(default)]
    pub live: bool,
}

/// Soma de 30 dias de um harness que guarda tokens e custo por sessão.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Totals {
    #[serde(default)]
    pub sessions: u64,
    #[serde(default)]
    pub input: u64,
    #[serde(default)]
    pub output: u64,
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub providers: Vec<String>,
    #[serde(default)]
    pub last_at: String,
}

impl Fontes {
    pub fn bot_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.bots
            .iter()
            .find(|bot| bot.id == id)
            .map(|bot| bot.name.as_str())
            .unwrap_or(id)
    }

    /// O nome do bot, ou “bot removido” para um id que não existe mais.
    pub fn bot_label(&self, id: &str) -> String {
        self.bots
            .iter()
            .find(|bot| bot.id == id)
            .map(|bot| bot.name.clone())
            .unwrap_or_else(|| "bot removido".into())
    }

    pub fn routines_of(&self, agent_id: &str) -> Vec<&Routine> {
        self.routines.iter().filter(|r| r.agent_id == agent_id).collect()
    }

    /// Uso de 30 dias somado por bot, do maior custo para o menor.
    pub fn usage_by_bot(&self) -> Vec<(String, UsageSum)> {
        group(&self.usage, |u| u.agent_id.clone())
    }

    /// Uso de 30 dias somado por modelo.
    pub fn usage_by_model(&self) -> Vec<(String, UsageSum)> {
        group(&self.usage, |u| u.model.clone())
    }

    /// Uso de 30 dias somado por runtime (claude, codex, grok…).
    pub fn usage_by_provider(&self) -> Vec<(String, UsageSum)> {
        group(&self.usage, |u| u.provider.clone())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UsageSum {
    pub turns: u64,
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    pub cost: f64,
}

fn group(usage: &[Usage], key: impl Fn(&Usage) -> String) -> Vec<(String, UsageSum)> {
    let mut out: Vec<(String, UsageSum)> = Vec::new();
    for item in usage {
        let name = key(item);
        let slot = match out.iter().position(|(k, _)| *k == name) {
            Some(index) => &mut out[index].1,
            None => {
                out.push((name, UsageSum::default()));
                &mut out.last_mut().expect("acabou de entrar").1
            }
        };
        slot.turns += item.turns;
        slot.input += item.input;
        slot.cached += item.cached;
        slot.output += item.output;
        slot.cost += item.cost;
    }
    out.sort_by(|a, b| b.1.cost.total_cmp(&a.1.cost).then_with(|| a.0.cmp(&b.0)));
    out
}

const WEEKDAYS: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
const SHORT_DAYS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
const MONTHS: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];

/// `a, b e c`.
fn join_pt(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} e {last}", rest.join(", ")),
    }
}

fn br_date(date: &str) -> String {
    let parts: Vec<&str> = date.split('-').collect();
    match parts.as_slice() {
        [y, m, d] => format!("{d}/{m}/{y}"),
        _ => date.to_owned(),
    }
}

/// A agenda de uma rotina do OpenBot em português, como aparece no próprio app.
pub fn describe_schedule(schedule: &Value) -> String {
    let at = |value: &Value| value.as_str().map(|t| format!(" às {t}")).unwrap_or_default();
    match schedule["kind"].as_str() {
        Some("daily") => format!("Todo dia{}", at(&schedule["time"])),
        Some("weekdays") => format!("Dias úteis{}", at(&schedule["time"])),
        Some("weekly") => {
            let day = schedule["weekday"].as_u64().and_then(|d| WEEKDAYS.get(d as usize));
            let every = match day {
                Some(day) if day.ends_with('o') => format!("Todo {day}"),
                Some(day) => format!("Toda {day}"),
                None => "Toda semana".into(),
            };
            format!("{every}{}", at(&schedule["time"]))
        }
        Some("once") => format!(
            "Uma vez, em {}{}",
            br_date(schedule["date"].as_str().unwrap_or("?")),
            at(&schedule["time"])
        ),
        Some("interval") => {
            let amount = schedule["amount"].as_u64().unwrap_or(1);
            let unit = match (schedule["unit"].as_str(), amount == 1) {
                (Some("minutes"), true) => "minuto",
                (Some("minutes"), false) => "minutos",
                (Some("hours"), true) => "hora",
                (Some("hours"), false) => "horas",
                (Some("days"), true) => "dia",
                (Some("days"), false) => "dias",
                (Some("weeks"), true) => "semana",
                (Some("weeks"), false) => "semanas",
                _ => "períodos",
            };
            if amount == 1 {
                format!("A cada {unit}")
            } else {
                format!("A cada {amount} {unit}")
            }
        }
        Some("advanced") => {
            let numbers = |value: &Value| -> Vec<u64> {
                value.as_array().map(|list| list.iter().filter_map(Value::as_u64).collect()).unwrap_or_default()
            };
            let days = &schedule["days"];
            let list = numbers(&days["days"]);
            let when = match days["kind"].as_str() {
                Some("days-of-week") => {
                    let names: Vec<String> = list
                        .iter()
                        .filter_map(|d| SHORT_DAYS.get(*d as usize))
                        .map(|d| d.to_string())
                        .collect();
                    let text = join_pt(&names);
                    let mut chars = text.chars();
                    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
                }
                Some("days-of-month") => {
                    let names: Vec<String> = list.iter().map(u64::to_string).collect();
                    if names.len() == 1 {
                        format!("Dia {} do mês", names[0])
                    } else {
                        format!("Dias {} do mês", join_pt(&names))
                    }
                }
                _ => "Agenda personalizada".into(),
            };
            let months = numbers(&schedule["months"]);
            let months = if months.is_empty() || months.len() == 12 {
                String::new()
            } else {
                let names: Vec<String> = months
                    .iter()
                    .filter_map(|m| MONTHS.get((*m as usize).wrapping_sub(1)))
                    .map(|m| m.to_string())
                    .collect();
                format!(", em {}", join_pt(&names))
            };
            let time = match schedule["time"]["kind"].as_str() {
                Some("at-time") => at(&schedule["time"]["time"]),
                _ => at(&schedule["time"]),
            };
            format!("{when}{months}{time}")
        }
        Some(_) => "Agenda personalizada".into(),
        None => "Sem agenda".into(),
    }
}

/// Tokens em português: `950`, `12,4 mil`, `3,8 mi`, `1,2 bi`.
pub fn human_tokens(value: u64) -> String {
    let v = value as f64;
    let (scaled, unit) = match value {
        0..=999 => return value.to_string(),
        1_000..=999_999 => (v / 1e3, "mil"),
        1_000_000..=999_999_999 => (v / 1e6, "mi"),
        _ => (v / 1e9, "bi"),
    };
    let text = if scaled >= 100.0 {
        format!("{scaled:.0}")
    } else {
        format!("{scaled:.1}").replace('.', ",")
    };
    format!("{} {unit}", text.trim_end_matches(",0"))
}

pub fn money(value: f64) -> String {
    let cents = (value * 100.0).round() as i64;
    let (int, frac) = (cents / 100, (cents % 100).abs());
    let mut digits = int.abs().to_string();
    let mut grouped = String::new();
    while digits.len() > 3 {
        let tail = digits.split_off(digits.len() - 3);
        grouped = format!(".{tail}{grouped}");
    }
    format!("US$ {}{digits}{grouped},{frac:02}", if cents < 0 { "-" } else { "" })
}

/// O plano do Claude como a conta descreve: `Ultra · Max 20x`.
pub fn claude_plan(claude: &Claude) -> String {
    let tier = claude
        .tier
        .rsplit('_')
        .next()
        .filter(|t| t.ends_with('x') && t[..t.len() - 1].chars().all(|c| c.is_ascii_digit()))
        .map(|multiple| format!("Max {multiple}"));
    let kind = match claude.org_type.as_str() {
        "claude_max" => Some("Max".to_owned()),
        "claude_pro" => Some("Pro".to_owned()),
        "claude_team" => Some("Team".to_owned()),
        "claude_enterprise" => Some("Enterprise".to_owned()),
        "" => None,
        other => Some(other.replace('_', " ")),
    };
    let detail = tier.or(kind);
    match (claude.plan.trim(), detail) {
        ("", Some(detail)) => detail,
        ("", None) => "sem dado".into(),
        (plan, Some(detail)) if !plan.eq_ignore_ascii_case(&detail) => format!("{plan} · {detail}"),
        (plan, _) => plan.to_owned(),
    }
}

/// O último ponto de `plan-usage-history.json` do Claude Desktop. `fh` é a janela de 5 h; `sd`, a semana.
/// Não lê token, e-mail nem preço: esse arquivo só tem percentuais.
#[allow(dead_code)] // o app lê pelo script; este leitor é o contrato testado do JSON
pub fn claude_desktop_from_history(raw: &str) -> Option<Claude> {
    let value: serde_json::Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    let last = value.get("samples")?.as_array()?.last()?;
    let usage = last.get("u")?;
    let fh = usage.get("fh").and_then(serde_json::Value::as_f64)?;
    let sd = usage.get("sd").and_then(serde_json::Value::as_f64)?;
    Some(Claude {
        plan: "Claude Desktop".into(),
        five: Some(Window { pct: fh, resets: String::new(), minutes: Some(300) }),
        week: Some(Window { pct: sd, resets: String::new(), minutes: Some(10_080) }),
        fetched_at: last.get("t").and_then(serde_json::Value::as_f64).map(|ms| ms.to_string()).unwrap_or_default(),
        ..Default::default()
    })
}

/// Janela de limite em palavras: `5 h`, `semana`.
pub fn window_name(window: &Window, fallback: &str) -> String {
    match window.minutes {
        Some(300) => "5 h".into(),
        Some(10_080) => "semana".into(),
        Some(minutes) if minutes % 1440 == 0 => format!("{} dias", minutes / 1440),
        Some(minutes) if minutes % 60 == 0 => format!("{} h", minutes / 60),
        Some(minutes) => format!("{minutes} min"),
        None => fallback.into(),
    }
}

/// `dd/mm/aaaa hh:mm` vira `aaaa-mm-dd hh:mm`, para ordenar por tempo.
pub fn stamp_key(local: &str) -> String {
    let (date, time) = local.split_once(' ').unwrap_or((local, ""));
    match date.split('/').collect::<Vec<_>>().as_slice() {
        [d, m, y] => format!("{y}-{m}-{d} {time}"),
        _ => local.to_owned(),
    }
}

/// Situação da última execução em português.
pub fn status_pt(status: &str) -> &'static str {
    match status {
        "succeeded" | "completed" | "done" => "concluída",
        "failed" => "falhou",
        "cancelled" => "cancelada",
        "interrupted" => "interrompida",
        "running" => "rodando",
        "queued" | "pending" => "na fila",
        "" => "ainda não rodou",
        _ => "outro estado",
    }
}

pub fn status_ok(status: &str) -> Option<bool> {
    match status {
        "succeeded" | "completed" | "done" => Some(true),
        "failed" | "cancelled" | "interrupted" => Some(false),
        _ => None,
    }
}

/// O script que lê todas as fontes. Cada seção falha sozinha, sem derrubar as outras.
pub const PROBE_PY: &str = r#"
import json, os, sqlite3, glob
from pathlib import Path
from datetime import datetime, timezone, timedelta
H = Path(os.environ.get("RIZOMA_HOME") or os.environ["USERPROFILE"])
L = Path(os.environ.get("RIZOMA_LOCALAPPDATA") or os.environ["LOCALAPPDATA"])
R = Path(os.environ.get("RIZOMA_APPDATA") or os.environ["APPDATA"])
out = {"bots": [], "routines": [], "channel_routines": [], "workflows": [], "chains": [], "webhooks": 0, "flow_links": [], "destinations": 0,
       "usage": [], "subs": {}, "cwds": [], "errors": []}
now = datetime.now(timezone.utc)
cut30 = (now - timedelta(days=30)).strftime("%Y-%m-%dT%H:%M:%S")
cut7 = (now - timedelta(days=7)).strftime("%Y-%m-%dT%H:%M:%S")
out["read_at"] = datetime.now().strftime("%d/%m %H:%M:%S")
def loc(value):
    if value in (None, ""): return ""
    try:
        if isinstance(value, (int, float)):
            v = float(value)
            if v > 1e12: v = v / 1000
            d = datetime.fromtimestamp(v, timezone.utc)
        else:
            d = datetime.fromisoformat(str(value).replace("Z", "+00:00"))
            if d.tzinfo is None: d = d.replace(tzinfo=timezone.utc)
        return d.astimezone().strftime("%d/%m/%Y %H:%M")
    except Exception:
        try:
            # Frações de segundo com mais de 6 casas (Grok): só o começo, em UTC.
            return datetime.fromisoformat(str(value)[:19]).replace(tzinfo=timezone.utc).astimezone().strftime("%d/%m/%Y %H:%M")
        except Exception:
            return str(value)
def ro(path):
    return sqlite3.connect(Path(path).as_uri() + "?mode=ro", uri=True, timeout=5)
def short(text, n):
    text = " ".join(str(text or "").split())
    return text if len(text) <= n else text[: n - 1] + "…"
def mask(email):
    if not email or "@" not in email: return ""
    user, host = email.split("@", 1)
    return user[:1] + "***@" + host
def section(name, work):
    try: work()
    except Exception as error: out["errors"].append(f"{name}: {type(error).__name__}: {error}"[:300])

def openbot():
    db = ro(R / "OpenBot" / "openbot.db")
    for model, raw in db.execute("SELECT model, agent_json FROM projection_agents ORDER BY sort_order, agent_id"):
        a = json.loads(raw)
        if not isinstance(a.get("name"), str): continue
        out["bots"].append({"id": a.get("id") or "", "name": a["name"], "title": a.get("title") or "",
            "provider": a.get("provider") or "", "model": model or a.get("model") or "",
            "effort": a.get("reasoningEffort") or "", "access": a.get("access") or ""})
    triggers = {}
    for rid, sched, nxt in db.execute("SELECT routine_id, schedule_json, next_run_at FROM projection_routine_triggers"):
        triggers[rid] = (json.loads(sched or "null"), nxt)
    for rid, aid, name, active, instr in db.execute("SELECT routine_id, agent_id, name, active, instruction FROM projection_agent_routines ORDER BY agent_id, name"):
        sched, nxt = triggers.get(rid, (None, None))
        last = db.execute("SELECT status, updated_at, error, run_id FROM projection_routine_runs WHERE routine_id=? ORDER BY created_at DESC LIMIT 1", (rid,)).fetchone()
        output = ""
        if last:
            row = db.execute("SELECT output FROM routine_flow_steps WHERE run_id=? ORDER BY updated_at DESC LIMIT 1", (last[3],)).fetchone()
            output = short(row[0] if row else "", 280)
        ok7 = db.execute("SELECT count(*) FROM projection_routine_runs WHERE routine_id=? AND created_at>=? AND status='succeeded'", (rid, cut7)).fetchone()[0]
        bad7 = db.execute("SELECT count(*) FROM projection_routine_runs WHERE routine_id=? AND created_at>=? AND status IN ('failed','cancelled','interrupted')", (rid, cut7)).fetchone()[0]
        out["routines"].append({"id": rid, "agent_id": aid, "name": name, "active": bool(active), "schedule": sched,
            "next_run": loc(nxt) if active else "", "last_status": last[0] if last else "", "last_at": loc(last[1]) if last else "",
            "last_error": short(last[2], 200) if last and last[2] else "", "last_output": output,
            "ok7": ok7, "failed7": bad7, "instruction": (instr or "").strip()})
    channels = {}
    for cid, raw in db.execute("SELECT channel_id, channel_json FROM projection_channels"):
        c = json.loads(raw); channels[cid] = (c.get("name") or cid, bool(c.get("archived")))
    ctrig = {}
    for rid, sched, nxt in db.execute("SELECT routine_id, schedule_json, next_run_at FROM projection_channel_routine_triggers"):
        ctrig[rid] = (json.loads(sched or "null"), nxt)
    for rid, cid, name, active in db.execute("SELECT routine_id, channel_id, name, active FROM projection_channel_routines ORDER BY name"):
        cname, archived = channels.get(cid, (cid, False))
        sched, nxt = ctrig.get(rid, (None, None))
        out["channel_routines"].append({"channel": cname, "archived": archived, "name": name, "active": bool(active),
            "schedule": sched, "next_run": loc(nxt) if active and not archived else ""})
    for wid, title in db.execute("SELECT workflow_id, title FROM workflows ORDER BY updated_at DESC"):
        trig = db.execute("SELECT schedule_json, next_due_at FROM workflow_triggers WHERE workflow_id=? LIMIT 1", (wid,)).fetchone()
        last = db.execute("SELECT status, coalesce(ended_at, started_at), error FROM workflow_runs WHERE workflow_id=? ORDER BY started_at DESC LIMIT 1", (wid,)).fetchone()
        runs = db.execute("SELECT count(*) FROM workflow_runs WHERE workflow_id=?", (wid,)).fetchone()[0]
        nodes = db.execute("SELECT count(*) FROM workflow_nodes WHERE workflow_id=?", (wid,)).fetchone()[0]
        agents = [r[0] for r in db.execute("SELECT DISTINCT agent_id FROM workflow_nodes WHERE workflow_id=? AND agent_id IS NOT NULL", (wid,))]
        out["workflows"].append({"id": wid, "title": title or "Fluxo sem título", "schedule": json.loads(trig[0]) if trig and trig[0] else None,
            "next_run": loc(trig[1]) if trig else "", "runs": runs, "nodes": nodes,
            "last_status": last[0] if last else "", "last_at": loc(last[1]) if last else "",
            "last_error": short(last[2], 200) if last and last[2] else "", "agents": agents})
    for sender, recipient, count, last in db.execute("""
        SELECT m.sender_agent_id, d.recipient_agent_id, count(*), max(m.created_at)
        FROM projection_mailbox_messages m JOIN projection_deliveries d ON d.message_id = m.message_id
        WHERE m.sender_kind = 'agent' AND m.sender_agent_id IS NOT NULL AND d.recipient_agent_id != m.sender_agent_id
          AND m.created_at >= ? GROUP BY 1, 2 ORDER BY 3 DESC""", (cut30,)):
        sample = db.execute("""SELECT m.text FROM projection_mailbox_messages m JOIN projection_deliveries d ON d.message_id = m.message_id
            WHERE m.sender_agent_id=? AND d.recipient_agent_id=? ORDER BY m.created_at DESC LIMIT 1""", (sender, recipient)).fetchone()
        out["chains"].append({"from": sender, "to": recipient, "count": count, "last_at": loc(last), "sample": short(sample[0] if sample else "", 160)})
    hooks = 0
    for table in ("projection_routine_webhooks", "projection_channel_routine_webhooks", "workflow_trigger_webhooks"):
        try: hooks += db.execute(f"SELECT count(*) FROM {table}").fetchone()[0]
        except sqlite3.Error: pass
    out["webhooks"] = hooks
    try:
        for lid, rid, a, b, instr in db.execute("SELECT link_id, routine_id, from_agent_id, to_agent_id, instruction FROM routine_flow_links ORDER BY created_at"):
            out["flow_links"].append({"link_id": lid, "routine_id": rid, "from": a, "to": b, "instruction": short(instr, 200)})
        out["destinations"] = db.execute("SELECT count(*) FROM routine_result_destinations").fetchone()[0]
    except sqlite3.Error:
        pass
    for aid, prov, model, turns, raw_list, cost in db.execute("""
        SELECT agent_id, provider, model, count(*), json_group_array(tokens_json), sum(coalesce(estimated_cost_usd, 0))
        FROM agent_usage_records WHERE occurred_at >= ? GROUP BY 1, 2, 3""", (cut30,)):
        inp = cached = outp = 0
        for raw in json.loads(raw_list):
            t = json.loads(raw) if isinstance(raw, str) else (raw or {})
            inp += int(t.get("uncachedInput") or 0) + int(t.get("cacheCreation") or 0)
            cached += int(t.get("cachedInput") or 0)
            outp += int(t.get("output") or 0)
        out["usage"].append({"agent_id": aid, "provider": prov or "", "model": model or "", "turns": turns,
            "input": inp, "cached": cached, "output": outp, "cost": round(cost or 0, 4)})
    db.close()

def claude():
    d = json.loads((H / ".claude.json").read_text(encoding="utf-8"))
    oa = d.get("oauthAccount") or {}
    util = (d.get("cachedUsageUtilization") or {}).get("utilization") or {}
    def win(key, minutes):
        w = util.get(key)
        if not isinstance(w, dict) or w.get("utilization") is None: return None
        return {"pct": float(w["utilization"]), "resets": loc(w.get("resets_at")), "minutes": minutes}
    fetched = (d.get("cachedUsageUtilization") or {}).get("fetchedAtMs")
    out["subs"]["claude"] = {"plan": oa.get("planDisplayName") or "", "org_type": oa.get("organizationType") or "",
        "tier": oa.get("organizationRateLimitTier") or oa.get("userRateLimitTier") or "",
        "billing": oa.get("billingType") or "", "account": mask(oa.get("emailAddress")),
        "week": win("seven_day", 10080), "five": win("five_hour", 300), "fetched_at": loc(fetched) if fetched else ""}

def desktop():
    files = glob.glob(str(L / "Claude-Data" / "*" / "plan-usage-history.json"))
    if not files:
        return
    data = json.loads(Path(max(files, key=os.path.getmtime)).read_text(encoding="utf-8"))
    samples = data.get("samples") or []
    if not samples:
        return
    last = samples[-1]
    u = last.get("u") or {}
    if u.get("fh") is None or u.get("sd") is None:
        return
    def win(key, minutes):
        return {"pct": float(u[key]), "resets": "", "minutes": minutes}
    out["subs"]["desktop"] = {"plan": "Claude Desktop", "org_type": "", "tier": "", "billing": "", "account": "",
        "five": win("fh", 300), "week": win("sd", 10080), "fetched_at": loc(last.get("t"))}

def codex():
    files = sorted(glob.glob(str(H / ".codex" / "sessions" / "**" / "*.jsonl"), recursive=True), key=os.path.getmtime, reverse=True)
    for f in files[:12]:
        found = None
        with open(f, encoding="utf-8", errors="replace") as handle:
            for line in handle:
                if '"rate_limits"' in line: found = line
        if not found: continue
        o = json.loads(found)
        p = o.get("payload") or {}
        rl = p.get("rate_limits") or (p.get("info") or {}).get("rate_limits") or {}
        def win(w):
            if not isinstance(w, dict) or w.get("used_percent") is None: return None
            return {"pct": float(w["used_percent"]), "resets": loc(w.get("resets_at")), "minutes": w.get("window_minutes")}
        credits = rl.get("credits") or {}
        out["subs"]["codex"] = {"plan": rl.get("plan_type") or "", "primary": win(rl.get("primary")), "secondary": win(rl.get("secondary")),
            "credits": "ilimitado" if credits.get("unlimited") else (str(credits.get("balance")) if credits.get("has_credits") else ""),
            "at": loc(o.get("timestamp") or os.path.getmtime(f))}
        return

def opencode():
    db = ro(H / ".local" / "share" / "opencode" / "opencode.db")
    since = (now - timedelta(days=30)).timestamp() * 1000
    row = db.execute("""SELECT count(*), sum(coalesce(tokens_input,0)+coalesce(tokens_cache_write,0)), sum(coalesce(tokens_output,0)),
        sum(coalesce(cost,0)), max(time_created) FROM session_v2 WHERE time_created >= ?""", (since,)).fetchone()
    models = [r[0] for r in db.execute("SELECT model FROM session_v2 WHERE time_created >= ? AND model IS NOT NULL GROUP BY model ORDER BY count(*) DESC LIMIT 5", (since,))]
    out["subs"]["opencode"] = {"sessions": row[0] or 0, "input": int(row[1] or 0), "output": int(row[2] or 0), "cost": round(row[3] or 0, 4),
        "models": [m if isinstance(m, str) else json.dumps(m) for m in models], "providers": [], "last_at": loc(row[4]) if row[4] else ""}
    for (d,) in db.execute("SELECT directory FROM session_v2 WHERE directory IS NOT NULL ORDER BY time_created DESC LIMIT 30"):
        if d and d not in out["cwds"] and os.path.isdir(d): out["cwds"].append(d)
    db.close()

def hermes():
    db = ro(L / "hermes" / "state.db")
    rows = db.execute("SELECT started_at, input_tokens, output_tokens, cache_write_tokens, estimated_cost_usd, actual_cost_usd, model, billing_provider, cwd FROM sessions").fetchall()
    def ts(v):
        try:
            v = float(v); return v / 1000 if v > 1e12 else v
        except (TypeError, ValueError):
            try: return datetime.fromisoformat(str(v).replace("Z", "+00:00")).timestamp()
            except Exception: return 0
    since = (now - timedelta(days=30)).timestamp()
    recent = [r for r in rows if ts(r[0]) >= since]
    def top(index):
        counts = {}
        for r in recent:
            if r[index]: counts[r[index]] = counts.get(r[index], 0) + 1
        return [k for k, _ in sorted(counts.items(), key=lambda kv: -kv[1])][:5]
    last = max((ts(r[0]) for r in rows), default=0)
    out["subs"]["hermes"] = {"sessions": len(recent), "input": sum(int(r[1] or 0) + int(r[3] or 0) for r in recent),
        "output": sum(int(r[2] or 0) for r in recent), "cost": round(sum(float(r[5] if r[5] is not None else (r[4] or 0)) for r in recent), 4),
        "models": top(6), "providers": top(7), "last_at": loc(last) if last else ""}
    for r in sorted(rows, key=lambda r: -ts(r[0]))[:60]:
        d = r[8]
        if d and d not in out["cwds"] and os.path.isdir(d): out["cwds"].append(d)
    db.close()

def grok():
    g = H / ".grok"
    payload = json.loads(json.loads((g / "settings_cache.json").read_text(encoding="utf-8"))["payload"])
    settings = payload.get("settings") or {}
    since = now - timedelta(days=30)
    sessions = messages = 0
    models = {}
    last = None
    for f in glob.glob(str(g / "sessions" / "*" / "*" / "summary.json")):
        try: s = json.loads(open(f, encoding="utf-8").read())
        except Exception: continue
        active = s.get("last_active_at") or s.get("updated_at") or s.get("created_at")
        try: when = datetime.fromisoformat(str(active)[:19]).replace(tzinfo=timezone.utc)
        except Exception: continue
        if last is None or when > last: last = when
        if when < since: continue
        sessions += 1
        messages += int(s.get("num_chat_messages") or 0)
        m = s.get("current_model_id")
        if m: models[m] = models.get(m, 0) + 1
    out["subs"]["grok"] = {"plan": settings.get("subscription_tier_display") or "", "fetched_at": loc(payload.get("fetched_at")),
        "sessions": sessions, "messages": messages, "models": [k for k, _ in sorted(models.items(), key=lambda kv: -kv[1])][:4],
        "last_at": loc(last.isoformat()) if last else "", "version": payload.get("grok_version") or ""}

section("OpenBot", openbot)
section("Claude Code", claude)
section("Claude Desktop", desktop)
section("Codex", codex)
section("OpenCode", opencode)
section("Hermes", hermes)
section("Grok", grok)
out["cwds"] = out["cwds"][:10]
print(json.dumps(out, ensure_ascii=False))
"#;

/// Uma marca de modificação: data e tamanho. Um arquivo que some também conta como mudança.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Confere arquivos de configuração e bancos e diz quais mudaram desde a última conferência.
pub struct Watch {
    entries: Vec<(PathBuf, Stamp)>,
}

impl Watch {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        Self {
            entries: paths.into_iter().map(|path| {
                let now = stamp(&path);
                (path, now)
            }).collect(),
        }
    }

    pub fn changed(&mut self) -> Vec<PathBuf> {
        let mut changed = Vec::new();
        for (path, last) in &mut self.entries {
            let now = stamp(path);
            if now != *last {
                *last = now;
                changed.push(path.clone());
            }
        }
        changed
    }
}

/// O que muda quando um harness é configurado, instalado ou usado.
pub fn watched_paths(home: &Path, local: &Path, roaming: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".codex/config.toml"),
        home.join(".claude/settings.json"),
        home.join(".claude.json"),
        local.join("Claude-Data"),
        home.join(".config/opencode/opencode.json"),
        local.join("hermes/config.yaml"),
        home.join(".hermes/config.yaml"),
        roaming.join("OpenBot/openbot.db"),
        roaming.join("OpenBot/openbot.db-wal"),
        home.join(".local/share/opencode/opencode.db-wal"),
        local.join("hermes/state.db-wal"),
        home.join(".codex/sessions"),
        local.join("OpenAI/Codex/bin"),
        local.join("Programs"),
        local.join("hermes/bin"),
        roaming.join("npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_desktop_le_o_ultimo_ponto() {
        let raw = r#"{"version":2,"samples":[{"t":1,"u":{"fh":1,"sd":1}},{"t":1794617937500,"u":{"fh":28,"sd":6}}]}"#;
        let claude = claude_desktop_from_history(raw).unwrap();
        assert_eq!(claude.plan, "Claude Desktop");
        assert!(claude.account.is_empty());
        assert!(!claude.plan.contains('$'));
        let five = claude.five.unwrap();
        let week = claude.week.unwrap();
        assert_eq!((five.pct, five.minutes), (28.0, Some(300)));
        assert_eq!((week.pct, week.minutes), (6.0, Some(10_080)));
        assert!(claude_desktop_from_history("{}").is_none());
        assert!(claude_desktop_from_history(r#"{"samples":[]}"#).is_none());
    }

    #[test]
    fn agenda_das_rotinas_em_portugues() {
        assert_eq!(describe_schedule(&json!({"kind":"weekdays","time":"09:00"})), "Dias úteis às 09:00");
        assert_eq!(describe_schedule(&json!({"kind":"daily","time":"10:00"})), "Todo dia às 10:00");
        assert_eq!(describe_schedule(&json!({"kind":"weekly","weekday":1,"time":"09:30"})), "Toda segunda às 09:30");
        assert_eq!(describe_schedule(&json!({"kind":"weekly","weekday":0,"time":"08:00"})), "Todo domingo às 08:00");
        assert_eq!(describe_schedule(&json!({"kind":"weekly","weekday":6,"time":"08:00"})), "Todo sábado às 08:00");
        assert_eq!(
            describe_schedule(&json!({"kind":"once","date":"2026-11-05","time":"17:00"})),
            "Uma vez, em 05/11/2026 às 17:00"
        );
        assert_eq!(
            describe_schedule(&json!({"kind":"interval","amount":4,"unit":"hours","anchorAt":"x"})),
            "A cada 4 horas"
        );
        assert_eq!(describe_schedule(&json!({"kind":"interval","amount":1,"unit":"days"})), "A cada dia");
        assert_eq!(
            describe_schedule(&json!({"kind":"advanced","months":[1,2,3,4,5,6,7,8,9,10,11,12],
                "days":{"kind":"days-of-week","days":[1,3,5]},"time":{"kind":"at-time","time":"17:00"}})),
            "Seg, qua e sex às 17:00"
        );
        assert_eq!(
            describe_schedule(&json!({"kind":"advanced","months":[1,2,3,4,5,6,7,8,9,10,11,12],
                "days":{"kind":"days-of-month","days":[27,28,29,30,31]},"time":{"kind":"at-time","time":"16:00"}})),
            "Dias 27, 28, 29, 30 e 31 do mês às 16:00"
        );
        assert_eq!(
            describe_schedule(&json!({"kind":"advanced","months":[11,12],
                "days":{"kind":"days-of-month","days":[1]},"time":{"kind":"at-time","time":"14:00"}})),
            "Dia 1 do mês, em nov e dez às 14:00"
        );
        assert_eq!(describe_schedule(&Value::Null), "Sem agenda");
        assert_eq!(describe_schedule(&json!({"kind":"lunar"})), "Agenda personalizada");
    }

    #[test]
    fn tokens_e_dinheiro_em_portugues() {
        assert_eq!(human_tokens(950), "950");
        assert_eq!(human_tokens(12_400), "12,4 mil");
        assert_eq!(human_tokens(3_828_855), "3,8 mi");
        assert_eq!(human_tokens(2_000_000), "2 mi");
        assert_eq!(human_tokens(250_000_000), "250 mi");
        assert_eq!(human_tokens(1_200_000_000), "1,2 bi");
        assert_eq!(money(0.6104), "US$ 0,61");
        assert_eq!(money(1234.5), "US$ 1.234,50");
        assert_eq!(money(0.0), "US$ 0,00");
    }

    #[test]
    fn plano_do_claude_pela_conta() {
        let mut claude = Claude {
            plan: "Ultra".into(),
            org_type: "claude_max".into(),
            tier: "default_claude_max_20x".into(),
            ..Default::default()
        };
        assert_eq!(claude_plan(&claude), "Ultra · Max 20x");
        claude.plan.clear();
        assert_eq!(claude_plan(&claude), "Max 20x");
        claude.tier.clear();
        assert_eq!(claude_plan(&claude), "Max");
        assert_eq!(claude_plan(&Claude::default()), "sem dado");
        assert_eq!(window_name(&Window { pct: 1.0, resets: String::new(), minutes: Some(300) }, "x"), "5 h");
        assert_eq!(window_name(&Window { pct: 1.0, resets: String::new(), minutes: Some(10_080) }, "x"), "semana");
        assert_eq!(window_name(&Window { pct: 1.0, resets: String::new(), minutes: None }, "janela"), "janela");
    }

    #[test]
    fn uso_somado_por_bot_modelo_e_runtime() {
        let item = |agent: &str, provider: &str, model: &str, cost: f64| Usage {
            agent_id: agent.into(),
            provider: provider.into(),
            model: model.into(),
            turns: 2,
            input: 10,
            cached: 100,
            output: 5,
            cost,
        };
        let fontes = Fontes {
            usage: vec![
                item("a", "claude", "claude-opus-5-5", 1.0),
                item("a", "codex", "gpt-6-luna", 0.5),
                item("b", "claude", "claude-opus-5-5", 3.0),
            ],
            bots: vec![BotInfo { id: "b".into(), name: "Sett Leads".into(), ..Default::default() }],
            ..Default::default()
        };
        let bots = fontes.usage_by_bot();
        assert_eq!(bots[0].0, "b", "o maior custo vem primeiro");
        assert_eq!(bots[1].1, UsageSum { turns: 4, input: 20, cached: 200, output: 10, cost: 1.5 });
        let models = fontes.usage_by_model();
        assert_eq!(models[0], ("claude-opus-5-5".into(), UsageSum { turns: 4, input: 20, cached: 200, output: 10, cost: 4.0 }));
        assert_eq!(fontes.usage_by_provider().len(), 2);
        assert_eq!(fontes.bot_name("b"), "Sett Leads");
        assert_eq!(fontes.bot_name("zzz"), "zzz", "id desconhecido aparece como está");
        // Bug visto no mapa de esteiras: um bot apagado aparecia como o id inteiro.
        assert_eq!(fontes.bot_label("agent-7bc5206f-802c"), "bot removido");
        assert_eq!(fontes.bot_label("b"), "Sett Leads");
    }

    #[test]
    fn horario_local_ordena_por_tempo() {
        assert_eq!(stamp_key("18/11/2026 09:00"), "2026-11-18 09:00");
        assert!(stamp_key("01/12/2026 08:00") > stamp_key("30/11/2026 23:00"));
    }

    #[test]
    fn situacao_das_execucoes() {
        assert_eq!(status_pt("succeeded"), "concluída");
        assert_eq!(status_pt(""), "ainda não rodou");
        assert_eq!(status_ok("failed"), Some(false));
        assert_eq!(status_ok("running"), None);
    }

    #[test]
    fn le_o_json_completo_das_fontes() {
        let raw = r#"{"bots":[{"id":"agent-1","name":"Sett","provider":"claude","model":"claude-opus-5-5","effort":"high"}],
            "routines":[{"id":"r1","agent_id":"agent-1","name":"Lote","active":true,"schedule":{"kind":"weekdays","time":"09:00"},
              "next_run":"18/11/2026 09:00","last_status":"succeeded","ok7":3,"failed7":1}],
            "chains":[{"from":"agent-1","to":"agent-2","count":4}],
            "subs":{"claude":{"plan":"Ultra","week":{"pct":5.0,"resets":"24/11/2026 03:00","minutes":10080}},
                    "codex":{"plan":"plus","primary":{"pct":91.0,"resets":"x","minutes":300}}},
            "errors":["Hermes: OperationalError"],"read_at":"17/11 23:59:00"}"#;
        let fontes: Fontes = serde_json::from_str(raw).unwrap();
        assert_eq!(fontes.routines_of("agent-1").len(), 1);
        assert_eq!(fontes.routines[0].ok7, 3);
        assert_eq!(fontes.subs.claude.as_ref().unwrap().week.as_ref().unwrap().pct, 5.0);
        assert_eq!(fontes.subs.codex.as_ref().unwrap().plan, "plus");
        assert!(fontes.subs.opencode.is_none());
        assert_eq!(fontes.errors.len(), 1);
    }

    /// Cria bancos falsos com o mesmo esquema e roda o script de verdade, sem tocar nos bancos reais.
    #[test]
    fn script_le_bancos_falsos_em_modo_somente_leitura() {
        let Some(python) = crate::local::Local::load().ok().map(|l| l.python().to_path_buf()) else {
            eprintln!("Rizoma sem configuração local: teste do script pulado.");
            return;
        };
        let root = std::env::temp_dir().join(format!("rizoma-fontes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["home/.codex/sessions/2026/11/17", "home/.local/share/opencode", "local/hermes", "roaming/OpenBot"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let setup = r#"
import sqlite3, sys, json
from pathlib import Path
root = Path(sys.argv[1])
db = sqlite3.connect(root / "roaming/OpenBot/openbot.db")
db.executescript('''
CREATE TABLE projection_agents(agent_id, thread_id, model, updated_at, sort_order, agent_json, last_event_sequence);
CREATE TABLE projection_routine_triggers(trigger_id, routine_id, schedule_json, next_run_at);
CREATE TABLE projection_agent_routines(routine_id, agent_id, name, instruction, active);
CREATE TABLE projection_routine_runs(run_id, routine_id, status, error, created_at, updated_at);
CREATE TABLE routine_flow_steps(run_id, output, updated_at);
CREATE TABLE projection_channels(channel_id, channel_json);
CREATE TABLE projection_channel_routine_triggers(routine_id, schedule_json, next_run_at);
CREATE TABLE projection_channel_routines(routine_id, channel_id, name, active);
CREATE TABLE workflows(workflow_id, title, updated_at);
CREATE TABLE workflow_triggers(workflow_id, schedule_json, next_due_at);
CREATE TABLE workflow_runs(workflow_id, status, started_at, ended_at, error);
CREATE TABLE workflow_nodes(workflow_id, agent_id);
CREATE TABLE projection_mailbox_messages(message_id, sender_kind, sender_agent_id, text, created_at);
CREATE TABLE projection_deliveries(delivery_id, message_id, recipient_agent_id);
CREATE TABLE agent_usage_records(agent_id, provider, model, occurred_at, tokens_json, estimated_cost_usd);
''')
db.execute("INSERT INTO projection_agents VALUES('agent-1','t','claude-opus-5-5','',0,?,0)", (json.dumps({"id":"agent-1","name":"Sett","provider":"claude"}),))
db.execute("INSERT INTO projection_agents VALUES('agent-2','t','gpt-6-luna','',1,?,0)", (json.dumps({"id":"agent-2","name":"Sett Leads","provider":"codex"}),))
db.execute("INSERT INTO projection_agent_routines VALUES('r1','agent-2','Lote','instr',1)")
db.execute("INSERT INTO projection_routine_triggers VALUES('t1','r1','{\"kind\":\"weekdays\",\"time\":\"09:00\"}','2099-01-01T12:00:00.000Z')")
db.execute("INSERT INTO projection_routine_runs VALUES('run1','r1','succeeded',NULL,'2099-01-01T00:00:00Z','2099-01-01T00:01:00Z')")
db.execute("INSERT INTO routine_flow_steps VALUES('run1','Lote pronto',  '2099-01-01T00:01:00Z')")
db.execute("INSERT INTO projection_mailbox_messages VALUES('m1','agent','agent-1','Faça o lote','2099-01-01T00:00:00Z')")
db.execute("INSERT INTO projection_deliveries VALUES('d1','m1','agent-2')")
db.execute("INSERT INTO agent_usage_records VALUES('agent-1','claude','claude-opus-5-5','2099-01-01T00:00:00Z','{\"uncachedInput\":10,\"cachedInput\":100,\"cacheCreation\":5,\"output\":7}',0.5)")
db.commit(); db.close()
(root / "home/.claude.json").write_text(json.dumps({"oauthAccount":{"planDisplayName":"Ultra","organizationType":"claude_max","emailAddress":"pessoa@exemplo.com"},
  "cachedUsageUtilization":{"utilization":{"seven_day":{"utilization":5,"resets_at":"2099-01-01T00:00:00+00:00"}}}}), encoding="utf-8")
(root / "home/.codex/sessions/2026/11/17/rollout-x.jsonl").write_text(json.dumps({"timestamp":"2099-01-01T00:00:00Z","type":"event_msg",
  "payload":{"type":"token_count","rate_limits":{"plan_type":"plus","primary":{"used_percent":91.0,"window_minutes":300,"resets_at":4070908800}}}}) + "\n", encoding="utf-8")
grok = root / "home/.grok"; (grok / "sessions/C%3A/s1").mkdir(parents=True)
(grok / "settings_cache.json").write_text(json.dumps({"payload": json.dumps({"fetched_at": "2099-01-01T09:06:02.171947800Z", "grok_version": "1.0.88",
  "settings": {"subscription_tier_display": "SuperGrok Plus"}}), "signature": "x"}), encoding="utf-8")
(grok / "sessions/C%3A/s1/summary.json").write_text(json.dumps({"current_model_id": "grok-4.7", "num_chat_messages": 6,
  "last_active_at": "2099-01-01T09:06:03.204342100Z"}), encoding="utf-8")
"#;
        let status = std::process::Command::new(&python)
            .args(["-I", "-X", "utf8", "-c", setup])
            .arg(&root)
            .status()
            .unwrap();
        assert!(status.success());
        let output = std::process::Command::new(&python)
            .args(["-I", "-X", "utf8", "-c", PROBE_PY])
            .env("RIZOMA_HOME", root.join("home"))
            .env("RIZOMA_LOCALAPPDATA", root.join("local"))
            .env("RIZOMA_APPDATA", root.join("roaming"))
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let fontes: Fontes = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(fontes.bots.len(), 2);
        let routine = &fontes.routines[0];
        assert_eq!((routine.name.as_str(), routine.active, routine.last_status.as_str()), ("Lote", true, "succeeded"));
        assert_eq!(routine.last_output, "Lote pronto");
        assert_eq!(describe_schedule(&routine.schedule), "Dias úteis às 09:00");
        assert_eq!(fontes.chains, vec![Chain {
            from: "agent-1".into(),
            to: "agent-2".into(),
            count: 1,
            last_at: fontes.chains[0].last_at.clone(),
            sample: "Faça o lote".into(),
        }]);
        assert_eq!((fontes.usage[0].input, fontes.usage[0].cached, fontes.usage[0].output), (15, 100, 7));
        let claude = fontes.subs.claude.unwrap();
        assert_eq!(claude.account, "p***@exemplo.com", "o e-mail sai mascarado");
        assert_eq!(claude.week.unwrap().pct, 5.0);
        let grok = fontes.subs.grok.clone().expect("conta do Grok normal");
        assert_eq!((grok.plan.as_str(), grok.sessions, grok.messages), ("SuperGrok Plus", 1, 6));
        assert_eq!(grok.models, ["grok-4.7"]);
        assert!(grok.fetched_at.contains("2099"), "data com 9 casas de fração lida: {}", grok.fetched_at);
        let codex = fontes.subs.codex.unwrap();
        assert_eq!((codex.plan.as_str(), codex.primary.unwrap().minutes), ("plus", Some(300)));
        assert!(fontes.errors.iter().any(|e| e.starts_with("OpenCode")), "banco ausente vira aviso, não falha");
        assert!(fontes.errors.iter().all(|e| !e.starts_with("OpenBot")), "{:?}", fontes.errors);
    }

    #[test]
    fn vigia_percebe_arquivo_alterado_criado_e_apagado() {
        let root = std::env::temp_dir().join(format!("rizoma-vigia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("config.toml");
        let missing = root.join("novo.json");
        std::fs::write(&file, "model = \"a\"").unwrap();
        let mut watch = Watch::new(vec![file.clone(), missing.clone()]);
        assert!(watch.changed().is_empty(), "nada mudou ainda");
        std::fs::write(&file, "model = \"gpt-6.2-sol\"").unwrap();
        assert_eq!(watch.changed(), vec![file.clone()], "o tamanho mudou");
        std::fs::write(&missing, "{}").unwrap();
        assert_eq!(watch.changed(), vec![missing.clone()], "arquivo criado");
        std::fs::remove_file(&missing).unwrap();
        assert_eq!(watch.changed(), vec![missing], "arquivo apagado");
        let _ = std::fs::remove_dir_all(&root);
    }
}
