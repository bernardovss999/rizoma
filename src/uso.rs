//! Uso do ChatGPT / Codex lido na hora, sem abrir conversa nem gastar cota.
//!
//! O arquivo de sessão do Codex só ganha um evento de limites quando há um turno de verdade, então o número
//! ficava velho. O caminho oficial é o `codex app-server` (JSON-RPC por stdio), método
//! `account/rateLimits/read`: devolve o plano e as janelas de 5 h e da semana direto da conta. O pedido usa
//! `excludeResetCreditDetails` e nunca chama o método que consome crédito de reset.

use crate::fontes::{Codex, Window};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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

/// Diferença, em segundos, entre o relógio local e o UTC, tirada de um carimbo local `aaaa-mm-dd hh:mm:ss`.
pub fn local_offset(local_stamp: &str, utc_secs: i64) -> i64 {
    let num = |range: std::ops::Range<usize>| local_stamp.get(range).and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
    let local = days_from_civil(num(0..4), num(5..7), num(8..10)) * 86_400 + num(11..13) * 3600 + num(14..16) * 60 + num(17..19);
    // arredonda para o quarto de hora: os fusos são múltiplos de 15 min
    ((local - utc_secs) as f64 / 900.0).round() as i64 * 900
}

/// Segundos desde 1970 (UTC) como `dd/mm/aaaa hh:mm` no relógio local.
pub fn local_time(utc_secs: i64, offset: i64) -> String {
    let t = utc_secs + offset;
    let (y, m, d) = civil_from_days(t.div_euclid(86_400));
    let rest = t.rem_euclid(86_400);
    format!("{d:02}/{m:02}/{y} {:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

/// Lê a resposta de `account/rateLimits/read`.
pub fn parse_rate_limits(response: &Value, now_utc: i64, offset: i64) -> Option<Codex> {
    let result = &response["result"];
    let limits = if result["rateLimits"].is_object() { &result["rateLimits"] } else { result };
    let window = |value: &Value| -> Option<Window> {
        Some(Window {
            pct: value["usedPercent"].as_f64()?,
            resets: value["resetsAt"].as_i64().map(|at| local_time(at, offset)).unwrap_or_default(),
            minutes: value["windowDurationMins"].as_u64().map(|m| m as u32),
        })
    };
    let primary = window(&limits["primary"]);
    let secondary = window(&limits["secondary"]);
    if primary.is_none() && secondary.is_none() {
        return None;
    }
    let plan = [&result["planType"], &limits["planType"]].into_iter().find_map(Value::as_str).unwrap_or_default().to_owned();
    let credits = [&result["credits"], &limits["credits"]].into_iter().find(|c| c.is_object()).cloned().unwrap_or(Value::Null);
    Some(Codex {
        plan,
        primary,
        secondary,
        credits: if credits["unlimited"].as_bool() == Some(true) {
            "ilimitado".into()
        } else if credits["hasCredits"].as_bool() == Some(true) {
            credits["balance"].as_str().unwrap_or_default().to_owned()
        } else {
            String::new()
        },
        at: local_time(now_utc, offset),
        live: true,
    })
}

/// As três linhas do pedido: `initialize`, a notificação `initialized` e a leitura dos limites.
pub fn request_lines() -> [String; 3] {
    [
        json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "rizoma-desktop", "version": env!("CARGO_PKG_VERSION")}, "capabilities": {"experimentalApi": false}}}).to_string(),
        json!({"method": "initialized"}).to_string(),
        json!({"id": 2, "method": "account/rateLimits/read", "params": {"excludeResetCreditDetails": true}}).to_string(),
    ]
}

/// Pergunta os limites ao `codex app-server` e encerra o processo. Leva um a três segundos.
pub fn codex_rate_limits(exe: &Path) -> crate::local::Result<Codex> {
    let mut command = Command::new(exe);
    command.args(["app-server", "--stdio"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = crate::local::hidden(&mut command).spawn()?;
    let mut stdin = child.stdin.take().ok_or("O Codex não abriu a entrada.")?;
    let stdout = child.stdout.take().ok_or("O Codex não abriu a saída.")?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let lines = request_lines();
    let mut answer = None;
    let mut failure = String::from("O Codex não respondeu aos limites em 15 s.");
    if lines.iter().all(|line| writeln!(stdin, "{line}").is_ok()) && stdin.flush().is_ok() {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            let Ok(line) = receiver.recv_timeout(left) else { break };
            let Ok(value) = serde_json::from_str::<Value>(&line) else { continue };
            if value["id"].as_i64() == Some(2) {
                if let Some(message) = value["error"]["message"].as_str() {
                    failure = format!("O Codex recusou a leitura dos limites: {message}");
                } else {
                    answer = Some(value);
                }
                break;
            }
        }
    }
    drop(stdin);
    crate::sessions::kill_tree(child.id());
    let _ = child.wait();
    let value = answer.ok_or(failure)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let offset = local_offset(&crate::local::now_stamp(), now);
    parse_rate_limits(&value, now, offset).ok_or_else(|| "A resposta do Codex veio sem as janelas de uso.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug apontado pelo Bernardo: o uso do ChatGPT ficava desatualizado, porque vinha do último turno gravado.
    /// A resposta real de `account/rateLimits/read` (18/11/2026, sem dados da conta) vira as duas janelas.
    #[test]
    fn uso_do_codex_vem_da_conta_e_nao_do_ultimo_turno() {
        let response = json!({"id": 2, "result": {
            "ordinaryUsageAllowed": true, "planType": "plus",
            "rateLimits": {"limitId": "codex",
                "primary": {"usedPercent": 2, "windowDurationMins": 300, "resetsAt": 1795012259},
                "secondary": {"usedPercent": 1, "windowDurationMins": 10080, "resetsAt": 1795575657},
                "credits": {"hasCredits": false, "unlimited": false, "balance": "0"}},
            "rateLimitResetCredits": {"availableCount": 3, "credits": null}, "rateLimitReachedType": null}});
        let codex = parse_rate_limits(&response, 1_795_000_000, -3 * 3600).unwrap();
        assert_eq!(codex.plan, "plus");
        assert!(codex.live, "marcado como lido da conta agora");
        let primary = codex.primary.unwrap();
        assert_eq!((primary.pct, primary.minutes), (2.0, Some(300)));
        assert_eq!(primary.resets, "18/11/2026 11:30", "horário de Brasília");
        assert_eq!(codex.secondary.unwrap().resets, "25/11/2026 00:00");
        assert_eq!(codex.credits, "");
        assert!(parse_rate_limits(&json!({"id": 2, "result": {}}), 0, 0).is_none(), "sem janelas não é resposta válida");
    }

    #[test]
    fn pedido_nao_consome_credito_nem_abre_conversa() {
        let lines = request_lines();
        let init: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(init["params"]["clientInfo"]["name"], "rizoma-desktop");
        let done: Value = serde_json::from_str(&lines[1]).unwrap();
        assert!(done.get("id").is_none(), "initialized é notificação, sem id");
        let read: Value = serde_json::from_str(&lines[2]).unwrap();
        assert_eq!(read["method"], "account/rateLimits/read");
        assert_eq!(read["params"]["excludeResetCreditDetails"], true);
        let all = lines.join("\n");
        assert!(!all.contains("consume") && !all.contains("thread/") && !all.contains("turn/"));
    }

    #[test]
    fn horario_local_a_partir_do_fuso() {
        assert_eq!(local_offset("2026-11-18 07:00:05", days_from_civil(2026, 11, 18) * 86_400 + 10 * 3600 + 2), -3 * 3600);
        assert_eq!(local_time(0, 0), "01/01/1970 00:00");
        assert_eq!(local_time(86_400 + 3600, 1800), "02/01/1970 01:30");
        assert_eq!(civil_from_days(days_from_civil(2028, 2, 29)), (2028, 2, 29));
    }
}
