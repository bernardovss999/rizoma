//! Dados vivos do ecossistema: uso e assinaturas.
//!
//! Tudo é lido na hora e em modo somente leitura:
//! - `~/.claude.json` (plano e uso semanal que o próprio Claude Code guarda em cache);
//! - o rollout mais recente do Codex em `~/.codex/sessions` (plano e limites de 5 h e da semana);
//! - `opencode.db` e o `state.db` do Hermes (tokens e custo por sessão).
//!
//! Nada aqui lê arquivos de credenciais (`.credentials.json`, `auth.json`, `.env`). E-mails saem mascarados.
//! O [`Watch`] confere a data de modificação dos arquivos de configuração e dos bancos para o app
//! atualizar as telas assim que algo muda.

use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Fontes {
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

/// O script que lê todas as fontes. Cada seção falha sozinha, sem derrubar as outras.
pub const PROBE_PY: &str = r#"
import json, os, sqlite3, glob
from pathlib import Path
from datetime import datetime, timezone, timedelta
H = Path(os.environ.get("RIZOMA_HOME") or os.environ["USERPROFILE"])
L = Path(os.environ.get("RIZOMA_LOCALAPPDATA") or os.environ["LOCALAPPDATA"])
R = Path(os.environ.get("RIZOMA_APPDATA") or os.environ["APPDATA"])
out = {"subs": {}, "cwds": [], "errors": []}
now = datetime.now(timezone.utc)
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
    fn le_o_json_completo_das_fontes() {
        let raw = r#"{"subs":{"claude":{"plan":"Ultra","week":{"pct":5.0,"resets":"24/11/2026 03:00","minutes":10080}},
                    "codex":{"plan":"plus","primary":{"pct":91.0,"resets":"x","minutes":300}}},
            "errors":["Hermes: OperationalError"],"read_at":"17/11 23:59:00"}"#;
        let fontes: Fontes = serde_json::from_str(raw).unwrap();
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
        for dir in ["home/.codex/sessions/2026/11/17", "home/.local/share/opencode", "local/hermes", "roaming"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let setup = r#"
import sys, json
from pathlib import Path
root = Path(sys.argv[1])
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
