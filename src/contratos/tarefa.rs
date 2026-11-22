//! Validação da agenda no fio do T3 (`packages/contracts/src/scheduledTask.ts`).
//!
//! O app não abre porta: o webhook fica só como formato. A execução local continua em `agenda.rs`.

use serde_json::Value;

pub const MIN_INTERVAL_MS: i64 = 60_000;
pub const MAX_WEBHOOK_FILTERS: usize = 16;

pub fn decode_schedule(value: &Value) -> Result<Value, String> {
    decode(value, false)
}

pub fn decode_upsert_schedule(value: &Value) -> Result<Value, String> {
    decode(value, true)
}

fn decode(value: &Value, upsert: bool) -> Result<Value, String> {
    let kind = value.get("type").and_then(Value::as_str).ok_or("falta type")?;
    match kind {
        "interval" => {
            let every = value.get("everyMs").and_then(Value::as_i64).ok_or("everyMs inválido")?;
            if every <= 0 {
                return Err("everyMs tem de ser positivo".into());
            }
            if upsert && every < MIN_INTERVAL_MS {
                return Err("everyMs mínimo é 60000".into());
            }
            Ok(serde_json::json!({"type": "interval", "everyMs": every}))
        }
        "fixed_time" => {
            let time = value.get("timeOfDay").and_then(Value::as_str).ok_or("falta timeOfDay")?;
            if !is_time_of_day(time.trim()) {
                return Err("timeOfDay tem de ser HH:MM".into());
            }
            let mut out = serde_json::json!({"type": "fixed_time", "timeOfDay": time.trim()});
            if let Some(days) = value.get("weekdays") {
                let days = days.as_array().ok_or("weekdays inválido")?;
                let mut parsed = Vec::new();
                for day in days {
                    let n = day.as_i64().ok_or("dia inválido")?;
                    if !(0..=6).contains(&n) {
                        return Err("dia da semana fora de 0–6".into());
                    }
                    parsed.push(n);
                }
                out["weekdays"] = Value::from(parsed);
            }
            Ok(out)
        }
        "once" => {
            let run_at = value.get("runAt").and_then(Value::as_str).unwrap_or("").trim();
            if !is_iso_with_offset(run_at) {
                return Err("runAt tem de ser uma data ISO com fuso".into());
            }
            Ok(serde_json::json!({"type": "once", "runAt": run_at}))
        }
        "webhook" => decode_webhook(value),
        _ => Err("tipo de agenda desconhecido".into()),
    }
}

fn decode_webhook(value: &Value) -> Result<Value, String> {
    let mut out = serde_json::json!({"type": "webhook"});
    if value.get("signature").is_some() {
        out["signature"] = value.get("signature").cloned().unwrap_or(Value::Null);
    }
    if let Some(dedupe) = value.get("dedupe") {
        let obj = dedupe.as_object().ok_or("dedupe inválido")?;
        for key in ["replayKey", "coalesceKey"] {
            if let Some(template) = obj.get(key).and_then(Value::as_str)
                && !is_dedupe_template(template)
            {
                return Err(format!("{key} inválido"));
            }
        }
        if let Some(window) = obj.get("coalesceWindowSeconds").and_then(Value::as_i64)
            && !(10..=3600).contains(&window)
        {
            return Err("janela de coalesce fora de 10–3600".into());
        }
        out["dedupe"] = dedupe.clone();
    }
    if let Some(filters) = value.get("filters") {
        let filters = filters.as_array().ok_or("filters inválido")?;
        if filters.len() > MAX_WEBHOOK_FILTERS {
            return Err("no máximo 16 filtros".into());
        }
        for filter in filters {
            check_filter(filter)?;
        }
        out["filters"] = Value::Array(filters.clone());
    }
    Ok(out)
}

fn check_filter(filter: &Value) -> Result<(), String> {
    let path = filter.get("path").and_then(Value::as_str).unwrap_or("").trim();
    if path.is_empty() || !webhook_path(path) {
        return Err("caminho de filtro inválido".into());
    }
    let op = filter.get("op").and_then(Value::as_str).unwrap_or("");
    match op {
        "exists" => Ok(()),
        "equals" | "notEquals" | "startsWith" => {
            if !filter.get("value").is_some_and(Value::is_string) {
                return Err("filtro sem valor".into());
            }
            Ok(())
        }
        "in" => {
            let values = filter.get("value").and_then(Value::as_array).ok_or("in exige lista")?;
            if values.is_empty() {
                return Err("lista in vazia".into());
            }
            for value in values {
                let text = value.as_str().ok_or("item de in inválido")?;
                if !in_value(text) {
                    return Err("item de in com vírgula ou espaço nas pontas".into());
                }
            }
            Ok(())
        }
        _ => Err("operação de filtro desconhecida".into()),
    }
}

fn webhook_path(path: &str) -> bool {
    path == "body" || path == "headers" || path == "query" || path.starts_with("body.") || path.starts_with("headers.") || path.starts_with("query.")
}

fn in_value(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty() && !bytes[0].is_ascii_whitespace() && !bytes[bytes.len() - 1].is_ascii_whitespace() && !text.contains(',')
}

pub fn is_dedupe_template(template: &str) -> bool {
    let mut rest = template;
    let mut found = 0;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return false;
        };
        let inner = after[..end].trim();
        if !placeholder(inner) {
            return false;
        }
        found += 1;
        rest = &after[end + 2..];
    }
    found > 0 && !rest.contains("{{") && !rest.contains("}}")
}

fn placeholder(inner: &str) -> bool {
    if inner == "request" {
        return true;
    }
    let (head, tail) = inner.split_once('.').map(|(h, t)| (h, Some(t))).unwrap_or((inner, None));
    if head != "body" && head != "headers" && head != "query" {
        return false;
    }
    match tail {
        None => true,
        Some(tail) => !tail.is_empty() && tail.split('.').all(|part| !part.is_empty() && !part.chars().any(char::is_whitespace)),
    }
}

fn is_time_of_day(value: &str) -> bool {
    let Some((h, m)) = value.split_once(':') else { return false };
    let Ok(h) = h.parse::<u8>() else { return false };
    let Ok(m) = m.parse::<u8>() else { return false };
    h <= 23 && m <= 59 && m.to_string().len() == 2.max(m.to_string().len()) && value.matches(':').count() == 1 && m < 60 && h_digits(h, value)
}

fn h_digits(hour: u8, value: &str) -> bool {
    let (h, m) = value.split_once(':').unwrap();
    !h.is_empty() && h.len() <= 2 && m.len() == 2 && h.chars().all(|c| c.is_ascii_digit()) && m.chars().all(|c| c.is_ascii_digit()) && hour == h.parse::<u8>().unwrap_or(99)
}

fn is_iso_with_offset(value: &str) -> bool {
    parse_iso_with_offset(value).is_some()
}

fn parse_iso_with_offset(value: &str) -> Option<i64> {
    if value.len() < 17 {
        return None;
    }
    let (date, time) = value.split_once('T')?;
    let mut date = date.split('-');
    let year = date.next()?;
    let month = date.next()?;
    let day = date.next()?;
    if date.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let year: i64 = year.parse().ok()?;
    let month: u32 = month.parse().ok()?;
    let day: u32 = day.parse().ok()?;
    let (clock, offset) = split_offset(time)?;
    let mut clock = clock.split(':');
    let hour = clock.next()?;
    let minute = clock.next()?;
    let second = clock.next();
    if clock.next().is_some() || hour.len() != 2 || minute.len() != 2 {
        return None;
    }
    let hour: u32 = hour.parse().ok()?;
    let minute: u32 = minute.parse().ok()?;
    if hour > 23 || minute > 59 || month == 0 || month > 12 || day == 0 {
        return None;
    }
    let (second, millis) = match second {
        None => (0, 0),
        Some(sec) => {
            let (sec, frac) = sec.split_once('.').unwrap_or((sec, ""));
            if sec.len() != 2 || !frac.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let second: u32 = sec.parse().ok()?;
            if second > 59 {
                return None;
            }
            let millis = if frac.is_empty() {
                0
            } else {
                frac.chars().take(3).collect::<String>().parse::<u32>().unwrap_or(0) * 10u32.pow(3 - frac.len().min(3) as u32)
            };
            (second, millis)
        }
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let max = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(month - 1) as usize];
    if day > max {
        return None;
    }
    let local_days = crate::agenda::days_for_tests(year, month, day);
    let local_ms = local_days * 86_400_000 + (((hour as i64) * 60 + minute as i64) * 60 + second as i64) * 1000 + millis as i64;
    let utc = local_ms - offset * 60_000;
    let min_utc = crate::agenda::days_for_tests(0, 1, 1) * 86_400_000;
    let max_utc = crate::agenda::days_for_tests(10_000, 1, 1) * 86_400_000;
    (utc >= min_utc && utc < max_utc).then_some(utc)
}

fn split_offset(time: &str) -> Option<(&str, i64)> {
    if let Some(clock) = time.strip_suffix('Z') {
        return Some((clock, 0));
    }
    let (clock, sign, rest) = if let Some(i) = time.rfind('+') {
        (&time[..i], 1, &time[i + 1..])
    } else if let Some(i) = time.rfind('-') {
        (&time[..i], -1, &time[i + 1..])
    } else {
        return None;
    };
    let (h, m) = rest.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let h: i64 = h.parse().ok()?;
    let m: i64 = m.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some((clock, sign * (h * 60 + m)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn intervalo_antigo_abaixo_de_um_minuto_ainda_le_e_o_upsert_nao() {
        assert!(decode_schedule(&json!({"type": "interval", "everyMs": MIN_INTERVAL_MS - 1})).is_ok());
        assert!(decode_upsert_schedule(&json!({"type": "interval", "everyMs": MIN_INTERVAL_MS - 1})).is_err());
        assert!(decode_upsert_schedule(&json!({"type": "interval", "everyMs": MIN_INTERVAL_MS})).is_ok());
    }

    #[test]
    fn data_unica_so_com_fuso_e_dia_real() {
        for run_at in ["2026-11-03T09:00Z", "2026-11-03T09:00:00.000-08:00"] {
            assert!(decode_upsert_schedule(&json!({"type": "once", "runAt": run_at})).is_ok(), "{run_at}");
        }
        for run_at in ["2026-11-03T09:00", "2026-13-03T09:00Z", "2026-02-30T09:00Z", "9999-12-31T23:30-01:00", "0000-01-01T00:00+00:01", "tomorrow"] {
            assert!(decode_upsert_schedule(&json!({"type": "once", "runAt": run_at})).is_err(), "{run_at}");
        }
    }

    #[test]
    fn modelo_de_dedupe_e_filtros_de_webhook() {
        for replay in ["literal", " ", "\t\n", "{{body.bad", "{{unknown.field}}"] {
            assert!(decode_upsert_schedule(&json!({"type": "webhook", "dedupe": {"replayKey": replay}})).is_err(), "{replay}");
        }
        assert!(decode_upsert_schedule(&json!({"type": "webhook", "dedupe": {"replayKey": "{{body.action}}"}})).is_ok());
        let accepts = |filters: Value| decode_upsert_schedule(&json!({"type": "webhook", "filters": filters})).is_ok();
        assert!(!accepts(json!([{"path": "", "op": "exists"}])));
        assert!(!accepts(json!([{"path": "  ", "op": "exists"}])));
        assert!(!accepts(json!([{"path": "request", "op": "exists"}])));
        assert!(!accepts(json!([{"path": "header.x-github-event", "op": "exists"}])));
        assert!(!accepts(json!([{"path": "body.action", "op": "in", "value": "opened"}])));
        assert!(!accepts(json!([{"path": "body.action", "op": "in", "value": []}])));
        for value in ["", " opened", "opened ", "a,b"] {
            assert!(!accepts(json!([{"path": "body.action", "op": "in", "value": [value]}])), "{value}");
        }
        assert!(accepts(json!([{"path": "body.label.name", "op": "in", "value": ["needs review"]}])));
        assert!(!accepts(json!([{"path": "body.action", "op": "equals"}])));
        assert!(!accepts(json!([{"path": "body.action", "op": "matches", "value": "^opened$"}])));
    }
}
