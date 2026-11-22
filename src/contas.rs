//! Contas do Claude: qual assinatura cada thread usa.
//!
//! O Claude Code guarda o login, o cache da conta e as sessões na pasta de configuração (`~/.claude` por padrão).
//! A variável `CLAUDE_CONFIG_DIR` aponta para outra pasta, e cada pasta é uma conta independente. O t3code faz o
//! mesmo com as "instâncias" de provedor (uma pasta de configuração por instância). Aqui:
//! - a conta **Padrão** é a do `~/.claude`, sem variável;
//! - cada conta extra tem uma pasta em `%LOCALAPPDATA%\Rizoma\desktop\claude-contas\<id>` (ou uma pasta escolhida);
//! - **Entrar** abre um console visível com `claude auth login` naquela pasta (assinatura ou Console/API);
//! - o estado vem de `claude auth status --json` (logado, método, tipo de assinatura) e o uso de `claude -p "/usage"`,
//!   que o próprio CLI responde sem chamar o modelo (custo zero, sem tokens).
//!
//! O Rizoma não lê arquivos de credencial: só a saída desses dois comandos e o `.claude.json` da pasta.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::local::hidden;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// `padrao` para a conta do `~/.claude`.
    pub id: String,
    pub name: String,
    /// Pasta de configuração. Vazia na conta Padrão.
    #[serde(default)]
    pub dir: String,
}

impl Account {
    pub fn default_account() -> Self {
        Self { id: "padrao".into(), name: "Padrão".into(), dir: String::new() }
    }

    pub fn is_default(&self) -> bool {
        self.dir.trim().is_empty()
    }

    /// O par de ambiente que escolhe esta conta no CLI (nenhum na Padrão).
    pub fn env(&self) -> Option<(String, String)> {
        (!self.is_default()).then(|| ("CLAUDE_CONFIG_DIR".to_string(), self.dir.clone()))
    }
}

/// A lista salva, sempre com a Padrão primeiro e sem ids repetidos.
pub fn normalize(mut list: Vec<Account>) -> Vec<Account> {
    list.retain(|a| !a.id.trim().is_empty() && a.id != "padrao" && !a.is_default());
    let mut seen = std::collections::HashSet::new();
    list.retain(|a| seen.insert(a.id.clone()));
    let mut out = vec![Account::default_account()];
    out.extend(list);
    out
}

pub fn load(path: &Path) -> Vec<Account> {
    let list = std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    normalize(list)
}

pub fn save(path: &Path, list: &[Account]) -> crate::local::Result<()> {
    let extras: Vec<&Account> = list.iter().filter(|a| !a.is_default()).collect();
    let staging = path.with_extension("tmp");
    std::fs::write(&staging, serde_json::to_string_pretty(&extras)?)?;
    std::fs::rename(&staging, path)?;
    Ok(())
}

/// Tira uma conta da lista. A Padrão (`~/.claude`) nunca sai. Devolve se tirou.
pub fn remove(list: &mut Vec<Account>, id: &str) -> bool {
    let before = list.len();
    list.retain(|a| a.is_default() || a.id != id);
    list.len() != before
}

/// O nome que a pessoa vê: a Padrão é a "Principal" (nunca `~/.claude` nem "Padrão"); as outras, o nome dado.
pub fn display_name(account: &Account) -> String {
    if account.is_default() { "Principal".into() } else { account.name.clone() }
}

/// Um id curto a partir do nome (`Conta da Sett` vira `conta-da-sett`), sem colidir com os existentes.
pub fn new_id(name: &str, taken: &[Account]) -> String {
    let base = crate::local::slugify(name);
    let base = if base.is_empty() { "conta".to_string() } else { base };
    let mut id = base.clone();
    let mut n = 2;
    while id == "padrao" || taken.iter().any(|a| a.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

// ---------------------------------------------------------------------------------------------------------------------
// Estado da conta (`claude auth status --json`)
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub logged_in: bool,
    /// `claude.ai` (assinatura), `console` (API) ou outro.
    pub method: String,
    /// `max`, `pro`, `team`…
    pub subscription: String,
    /// E-mail mascarado (`b•••@gmail.com`).
    pub email: String,
    pub error: String,
}

/// `fulano@gmail.com` vira `f•••@gmail.com`.
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((user, domain)) if !user.is_empty() => {
            let first: String = user.chars().take(1).collect();
            format!("{first}•••@{domain}")
        }
        _ => String::new(),
    }
}

pub fn parse_status(raw: &str) -> Status {
    let Ok(v) = serde_json::from_str::<Value>(raw.trim()) else {
        return Status { error: "O Claude Code não respondeu o estado da conta.".into(), ..Default::default() };
    };
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    Status {
        logged_in: v.get("loggedIn").and_then(Value::as_bool).unwrap_or(false),
        method: s("authMethod"),
        subscription: s("subscriptionType"),
        email: mask_email(&s("email")),
        error: String::new(),
    }
}

/// Nome da assinatura como a Anthropic mostra.
pub fn plan_label(status: &Status) -> String {
    if !status.logged_in {
        return "Sem login".into();
    }
    match (status.method.as_str(), status.subscription.as_str()) {
        ("console", _) => "Console (API)".into(),
        (_, "max") => "Max".into(),
        (_, "pro") => "Pro".into(),
        (_, "team") => "Team".into(),
        (_, "enterprise") => "Enterprise".into(),
        (_, "") => "Assinatura".into(),
        (_, other) => {
            let mut c = other.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

fn command(exe: &Path, account: &Account) -> Command {
    let mut command = Command::new(exe);
    command.env("NO_COLOR", "1");
    if let Some((key, value)) = account.env() {
        command.env(key, value);
    }
    command
}

pub fn read_status(exe: &Path, account: &Account) -> Status {
    let mut cmd = command(exe, account);
    cmd.args(["auth", "status", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let status = match hidden(&mut cmd).output() {
        // `auth status` sai com código 1 quando não há login, mas o JSON vem do mesmo jeito.
        Ok(out) => parse_status(&String::from_utf8_lossy(&out.stdout)),
        Err(e) => Status { error: format!("Não rodei o Claude Code: {e}"), ..Default::default() },
    };
    let saved = std::fs::read_to_string(credentials_path(account)).ok().and_then(|raw| plan_from_credentials(&raw));
    with_saved_plan(status, saved)
}

/// O arquivo de login do Claude Code da conta (na Padrão, `~/.claude/.credentials.json`).
pub fn credentials_path(account: &Account) -> PathBuf {
    let dir = if account.is_default() {
        std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default().join(".claude")
    } else {
        PathBuf::from(&account.dir)
    };
    dir.join(".credentials.json")
}

/// O plano que o login gravou (`max`, `pro`…). Lê só `claudeAiOauth.subscriptionType`, nunca o token.
pub fn plan_from_credentials(raw: &str) -> Option<String> {
    let v: Value = serde_json::from_str(raw.trim()).ok()?;
    let plan = v.get("claudeAiOauth")?.get("subscriptionType")?.as_str()?.trim().to_lowercase();
    (!plan.is_empty()).then_some(plan)
}

/// Completa o estado com o plano gravado no login quando o `auth status` não disse (ou não rodou).
pub fn with_saved_plan(mut status: Status, saved: Option<String>) -> Status {
    let Some(plan) = saved else { return status };
    if status.subscription.is_empty() && status.method != "console" {
        status.subscription = plan;
        if !status.error.is_empty() && !status.logged_in {
            status.logged_in = true;
            status.method = "claude.ai".into();
            status.error.clear();
        }
    }
    status
}

/// O nome da conta no seletor, como a Anthropic chama: "Claude Max" na Padrão, "Sett · Claude Max" nas outras.
/// Sem estado lido ainda, só "Claude" (nunca o nome interno "Padrão").
pub fn account_title(account: &Account, status: Option<&Status>) -> String {
    let plan = match status {
        Some(s) if !s.logged_in && s.error.is_empty() => "sem login".to_string(),
        Some(s) if s.logged_in => match plan_label(s).as_str() {
            "Console (API)" => "Claude · Console (API)".to_string(),
            "Assinatura" => "Claude".to_string(),
            plan => format!("Claude {plan}"),
        },
        _ => String::new(),
    };
    match (account.is_default(), plan.as_str()) {
        (true, "") => "Claude".into(),
        (true, "sem login") => "Claude · sem login".into(),
        (true, _) => plan,
        (false, "") => account.name.clone(),
        (false, _) => format!("{} · {plan}", account.name),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Uso (`claude -p "/usage"`)
// ---------------------------------------------------------------------------------------------------------------------

/// Uma janela de limite da assinatura.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limit {
    /// `session` (janela de 5 h) ou `week`.
    pub window: String,
    /// Vazio para todos os modelos; senão o modelo (`Fable`, `Opus`…).
    pub model: String,
    pub pct: f64,
    /// Quando renova, já em português (`24 nov, 3h`).
    pub resets: String,
    /// A renovação em partes, no horário local: (mês, dia) quando vem a data, e (hora, minuto).
    pub month_day: Option<(u32, u32)>,
    pub hour_min: Option<(u32, u32)>,
}

impl Limit {
    pub fn title(&self) -> String {
        let window = if self.window == "session" { "5 horas" } else { "Semana" };
        if self.model.is_empty() { window.to_string() } else { format!("{window} · {}", self.model) }
    }
}

const MESES: [(&str, &str); 12] = [
    ("Jan", "jan"),
    ("Feb", "fev"),
    ("Mar", "mar"),
    ("Apr", "abr"),
    ("May", "mai"),
    ("Jun", "jun"),
    ("Jul", "jul"),
    ("Aug", "ago"),
    ("Sep", "set"),
    ("Oct", "out"),
    ("Nov", "nov"),
    ("Dec", "dez"),
];

/// A renovação em partes: `Nov 24, 3am` vira `(Some((11, 24)), Some((3, 0)))`.
pub fn reset_parts(raw: &str) -> (Option<(u32, u32)>, Option<(u32, u32)>) {
    let text = raw.split(" (").next().unwrap_or(raw).trim();
    let (date, time) = match text.split_once(", ") {
        Some((d, t)) => (Some(d.trim()), t.trim()),
        None => (None, text),
    };
    let t = time.to_ascii_lowercase();
    let (num, suffix) = if let Some(n) = t.strip_suffix("pm") {
        (n, Some(true))
    } else if let Some(n) = t.strip_suffix("am") {
        (n, Some(false))
    } else {
        (t.as_str(), None)
    };
    let (h, m) = num.split_once(':').unwrap_or((num, "0"));
    let hour_min = match (h.trim().parse::<u32>(), m.trim().parse::<u32>()) {
        (Ok(mut h), Ok(m)) if h <= 23 && m <= 59 => {
            match suffix {
                Some(true) if h < 12 => h += 12,
                Some(false) if h == 12 => h = 0,
                _ => {}
            }
            Some((h, m))
        }
        _ => None,
    };
    let month_day = date.and_then(|d| d.split_once(' ')).and_then(|(month, day)| {
        let mi = MESES.iter().position(|(en, _)| *en == month)? as u32 + 1;
        Some((mi, day.trim().parse().ok()?))
    });
    (month_day, hour_min)
}

/// O carimbo local (`aaaa-mm-dd hh:mm:00`) da renovação, a partir do carimbo de agora. Sem data, é hoje ou amanhã;
/// com data antes de hoje, é no ano seguinte.
pub fn reset_stamp(limit: &Limit, now_stamp: &str) -> Option<String> {
    let (h, mi) = limit.hour_min?;
    let year: u32 = now_stamp.get(0..4)?.parse().ok()?;
    let today = (now_stamp.get(5..7)?.parse::<u32>().ok()?, now_stamp.get(8..10)?.parse::<u32>().ok()?);
    let clock = now_stamp.get(11..16).unwrap_or("00:00").to_string();
    let (month, day, year) = match limit.month_day {
        Some(md) => (md.0, md.1, if md < today { year + 1 } else { year }),
        None => {
            let later = format!("{h:02}:{mi:02}") > clock;
            if later {
                (today.0, today.1, year)
            } else {
                let (y, m, d) = next_day(year, today.0, today.1);
                (m, d, y)
            }
        }
    };
    Some(format!("{year:04}-{month:02}-{day:02} {h:02}:{mi:02}:00"))
}

fn next_day(y: u32, m: u32, d: u32) -> (u32, u32, u32) {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    match (d >= days, m >= 12) {
        (false, _) => (y, m, d + 1),
        (true, false) => (y, m + 1, 1),
        (true, true) => (y + 1, 1, 1),
    }
}

/// `Nov 24, 3am (America/Sao_Paulo)` vira `24 nov, 3h`; `5:30pm` vira `17h30`; sem data, só a hora.
pub fn resets_pt(raw: &str) -> String {
    let text = raw.split(" (").next().unwrap_or(raw).trim();
    let (date, time) = match text.split_once(", ") {
        Some((d, t)) => (Some(d.trim()), t.trim()),
        None => (None, text),
    };
    let hour = {
        let t = time.to_ascii_lowercase();
        let (num, pm) = if let Some(n) = t.strip_suffix("pm") {
            (n, true)
        } else if let Some(n) = t.strip_suffix("am") {
            (n, false)
        } else {
            (t.as_str(), false)
        };
        let (h, m) = num.split_once(':').unwrap_or((num, ""));
        match h.trim().parse::<u32>() {
            Ok(mut h) => {
                if pm && h < 12 {
                    h += 12;
                }
                if !pm && h == 12 && t.ends_with("am") {
                    h = 0;
                }
                if m.is_empty() || m == "00" { format!("{h}h") } else { format!("{h}h{m}") }
            }
            Err(_) => time.to_string(),
        }
    };
    match date.and_then(|d| d.split_once(' ')) {
        Some((month, day)) => {
            let month = MESES.iter().find(|(en, _)| *en == month).map(|(_, pt)| *pt).unwrap_or(month);
            format!("{day} {month}, {hour}")
        }
        None => hour,
    }
}

/// As linhas `Current week (all models): 11% used · resets Nov 24, 3am (…)` da resposta do `/usage`.
pub fn parse_usage(text: &str) -> Vec<Limit> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("Current ") else { continue };
        let Some((head, tail)) = rest.split_once(':') else { continue };
        let (period, model) = match head.split_once(" (") {
            Some((p, m)) => (p.trim(), m.trim_end_matches(')').trim()),
            None => (head.trim(), ""),
        };
        let window = match period {
            "session" => "session",
            "week" => "week",
            _ => continue,
        };
        let model = if model.eq_ignore_ascii_case("all models") { "" } else { model };
        let tail = tail.trim();
        let Some(pct) = tail.split('%').next().and_then(|n| n.trim().parse::<f64>().ok()) else { continue };
        let raw = tail.split_once("resets").map(|(_, r)| r.trim()).unwrap_or("");
        let (month_day, hour_min) = reset_parts(raw);
        let resets = if raw.is_empty() { String::new() } else { resets_pt(raw) };
        out.push(Limit { window: window.into(), model: model.into(), pct, resets, month_day, hour_min });
    }
    out
}

/// Roda `/usage` no CLI daquela conta. Não chama o modelo nem gasta cota.
pub fn read_usage(exe: &Path, account: &Account, cwd: &Path) -> Result<(Vec<Limit>, String), String> {
    let mut cmd = command(exe, account);
    cmd.args(["-p", "--output-format", "json", "--setting-sources", "project,local", "--strict-mcp-config"])
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = hidden(&mut cmd).spawn().map_err(|e| format!("Não rodei o Claude Code: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"/usage");
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let raw = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(raw.trim()).map_err(|_| "O Claude Code não devolveu o uso.".to_string())?;
    let text = v.get("result").and_then(Value::as_str).unwrap_or("").to_string();
    let limits = parse_usage(&text);
    if limits.is_empty() {
        let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("sem texto").to_string();
        return Err(format!("Sem janelas de limite na resposta: {first}"));
    }
    let billing = text.lines().next().unwrap_or("").to_string();
    Ok((limits, billing))
}

/// Abre um console visível para a pessoa entrar na conta. `console` usa o Anthropic Console (cobrança por API).
pub fn open_login(exe: &Path, account: &Account, console: bool) -> std::io::Result<()> {
    if !account.is_default() {
        std::fs::create_dir_all(&account.dir)?;
    }
    let flag = if console { " --console" } else { "" };
    let set = account.env().map(|(k, v)| format!("set \"{k}={v}\" && ")).unwrap_or_default();
    let line = format!("{set}\"{}\" auth login{flag}", exe.display());
    #[cfg(windows)]
    {
        Command::new("cmd").args(["/c", "start", "Entrar no Claude", "cmd", "/k", &line]).spawn()?;
    }
    #[cfg(not(windows))]
    {
        let _ = line;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug original (image-7): não havia como remover conta, e a Padrão aparecia como "~/.claude".
    #[test]
    fn remover_conta_nunca_tira_a_principal() {
        let mut list = normalize(vec![Account { id: "trabalho".into(), name: "Trabalho".into(), dir: "C:/x".into() }]);
        assert!(!remove(&mut list, "padrao"));
        assert_eq!(list.len(), 2);
        assert!(remove(&mut list, "trabalho"));
        assert_eq!(list, vec![Account::default_account()]);
        assert_eq!(display_name(&Account::default_account()), "Principal");
    }

    // Recorte real da resposta do `/usage` do Claude Code 2.1.283 (18/11/2026).
    const USAGE: &str = "You are currently using your subscription to power your Claude Code usage\n\nCurrent session: 37% used · resets 5:30pm (America/Sao_Paulo)\nCurrent week (all models): 11% used · resets Nov 24, 3am (America/Sao_Paulo)\nCurrent week (Fable): 14% used · resets Nov 24, 3am (America/Sao_Paulo)\n\nWhat's contributing to your limits usage?\nLast 24h · 1102 requests · 18 sessions\n  89% of your usage was at >150k context\n";

    #[test]
    fn uso_le_as_janelas_de_5h_e_semana_com_o_modelo() {
        let limits = parse_usage(USAGE);
        assert_eq!(limits.len(), 3, "as linhas de comportamento não viram janela");
        assert_eq!(
            limits[0],
            Limit { window: "session".into(), model: String::new(), pct: 37.0, resets: "17h30".into(), month_day: None, hour_min: Some((17, 30)) }
        );
        assert_eq!(
            limits[1],
            Limit { window: "week".into(), model: String::new(), pct: 11.0, resets: "24 nov, 3h".into(), month_day: Some((11, 24)), hour_min: Some((3, 0)) }
        );
        assert_eq!(limits[2].model, "Fable");
        assert_eq!(limits[2].title(), "Semana · Fable");
        assert_eq!(limits[0].title(), "5 horas");
        assert!(parse_usage("nada aqui").is_empty());
    }

    #[test]
    fn carimbo_da_renovacao_no_horario_local() {
        let limits = parse_usage(USAGE);
        assert_eq!(reset_stamp(&limits[1], "2026-11-18 08:30:00").as_deref(), Some("2026-11-24 03:00:00"));
        assert_eq!(reset_stamp(&limits[0], "2026-11-18 08:30:00").as_deref(), Some("2026-11-18 17:30:00"));
        assert_eq!(reset_stamp(&limits[0], "2026-11-18 18:00:00").as_deref(), Some("2026-11-19 17:30:00"), "hora que já passou é amanhã");
        assert_eq!(reset_stamp(&limits[0], "2026-12-31 18:00:00").as_deref(), Some("2027-01-01 17:30:00"));
        let jan = Limit { month_day: Some((1, 2)), hour_min: Some((3, 0)), ..Default::default() };
        assert_eq!(reset_stamp(&jan, "2026-12-30 10:00:00").as_deref(), Some("2027-01-02 03:00:00"), "data antes de hoje é no ano seguinte");
    }

    #[test]
    fn renovacao_em_portugues() {
        assert_eq!(resets_pt("Nov 24, 3am (America/Sao_Paulo)"), "24 nov, 3h");
        assert_eq!(resets_pt("Dec 1, 12pm"), "1 dez, 12h");
        assert_eq!(resets_pt("12am"), "0h");
        assert_eq!(resets_pt("11:05pm (UTC)"), "23h05");
    }

    #[test]
    fn estado_da_conta_mascara_o_email_e_nomeia_o_plano() {
        let s = parse_status(r#"{"loggedIn":true,"authMethod":"claude.ai","email":"pessoa@exemplo.com","subscriptionType":"max"}"#);
        assert!(s.logged_in);
        assert_eq!(s.email, "p•••@exemplo.com");
        assert_eq!(plan_label(&s), "Max");
        assert_eq!(plan_label(&parse_status(r#"{"loggedIn":true,"authMethod":"console"}"#)), "Console (API)");
        assert_eq!(plan_label(&parse_status(r#"{"loggedIn":false}"#)), "Sem login");
        assert!(!parse_status("lixo").error.is_empty());
    }

    #[test]
    fn lista_de_contas_tem_sempre_a_padrao_primeiro_e_sem_repeticao() {
        let list = normalize(vec![
            Account { id: "sett".into(), name: "Sett".into(), dir: "C:/x".into() },
            Account { id: "sett".into(), name: "Outra".into(), dir: "C:/y".into() },
            Account { id: "padrao".into(), name: "Falsa".into(), dir: "C:/z".into() },
        ]);
        assert_eq!(list.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), vec!["padrao", "sett"]);
        assert!(list[0].env().is_none());
        assert_eq!(list[1].env(), Some(("CLAUDE_CONFIG_DIR".into(), "C:/x".into())));
        assert_eq!(new_id("Conta da Sett", &list), "conta-da-sett");
        assert_eq!(new_id("Sett", &list), "sett-2");
        assert_eq!(new_id("", &list), "conta");
    }

    #[test]
    fn contas_sao_gravadas_sem_a_padrao_e_lidas_de_volta() {
        let dir = std::env::temp_dir().join(format!("rizoma-contas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("claude-contas.json");
        assert_eq!(load(&file), vec![Account::default_account()]);
        let list = vec![Account::default_account(), Account { id: "b".into(), name: "B".into(), dir: "C:/b".into() }];
        save(&file, &list).unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("padrao"));
        assert_eq!(load(&file), list);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
