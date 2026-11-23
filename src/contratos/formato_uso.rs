//! Formatação de uso (T3 `packages/shared/src/usageFormat.ts`). Parte pura, locale en-US:
//! sem fuso IANA (`formatHourShort`, `formatDateTimeShort`, `formatRelativeHourShort`) e sem `Intl` de outros idiomas.

use crate::contratos::uso_resumo::UsageSource;

pub fn format_malformed_usage_warning(count: u64) -> String {
    format!("{count} malformed or inconsistent usage record(s) were skipped; usage may be incomplete.")
}

pub fn usage_source_messages(sources: &[UsageSource]) -> Vec<String> {
    let mut messages: Vec<String> = Vec::new();
    let mut malformed: Vec<((String, String, String, String), u64)> = Vec::new();
    for source in sources {
        let fp = &source.fingerprint;
        let relevant = source.status == "partial"
            || source.status == "failed"
            || fp.provider == "cursor"
            || (source.status == "missing" && source.malformed_records > 0);
        if !relevant {
            continue;
        }
        let mut message = source.message.clone();
        if source.malformed_records > 0 {
            let key = (fp.host_id.clone(), fp.provider.clone(), fp.resolved_home_path.clone(), fp.volume_id.clone());
            match malformed.iter_mut().find(|(k, _)| *k == key) {
                Some((_, count)) => *count = (*count).max(source.malformed_records),
                None => malformed.push((key, source.malformed_records)),
            }
            let warning = format_malformed_usage_warning(source.malformed_records);
            if let Some(text) = &message {
                if let Some(head) = text.strip_suffix(&warning) {
                    message = Some(head.trim().to_string());
                }
            }
        }
        if let Some(text) = message.filter(|t| !t.is_empty()) {
            if !messages.contains(&text) {
                messages.push(text);
            }
        }
    }
    let total: u64 = malformed.iter().map(|(_, c)| *c).sum();
    if total > 0 {
        let warning = format_malformed_usage_warning(total);
        if !messages.contains(&warning) {
            messages.push(warning);
        }
    }
    messages
}

fn group_thousands(digits: &str) -> String {
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn format_usd(value: f64) -> String {
    let fixed = format!("{:.2}", value.abs());
    let (int, frac) = fixed.split_once('.').unwrap_or((&fixed, "00"));
    let sign = if value < 0.0 && fixed != "0.00" { "-" } else { "" };
    format!("{sign}${}.{frac}", group_thousands(int))
}

pub fn format_count(value: f64) -> String {
    let rounded = js_round(value);
    let digits = format!("{:.0}", rounded.abs());
    let sign = if rounded < 0.0 { "-" } else { "" };
    format!("{sign}{}", group_thousands(&digits))
}

fn trim(value: f64) -> String {
    let abs = value.abs();
    let digits = if abs >= 100.0 { 0 } else if abs >= 10.0 { 1 } else { 2 };
    let text = format!("{value:.digits$}");
    match text.split_once('.') {
        Some((int, frac)) if frac.chars().all(|c| c == '0') => int.to_string(),
        _ => text,
    }
}

pub fn format_tokens(value: f64) -> String {
    if js_round(value).abs() < 1e3 {
        return format_count(value);
    }
    const SUFFIXES: [&str; 4] = ["K", "M", "B", "T"];
    let mut scaled = value / 1e3;
    let mut unit = 0;
    while trim(scaled).parse::<f64>().map(|v| v.abs()).unwrap_or(0.0) >= 1e3 && unit < SUFFIXES.len() - 1 {
        scaled /= 1e3;
        unit += 1;
    }
    format!("{}{}", trim(scaled), SUFFIXES[unit])
}

pub fn format_percent(share: f64, digits: usize) -> String {
    let percent = share * 100.0;
    let smallest = 10f64.powi(-(digits as i32));
    if percent > 0.0 && percent < smallest {
        return format!("<{smallest:.digits$}%");
    }
    format!("{percent:.digits$}%")
}

pub fn format_day_short(day: &str) -> String {
    let parts: Vec<&str> = day.split('-').collect();
    if parts.len() < 3 {
        return day.to_string();
    }
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let month = parts[1].trim().parse::<usize>().ok();
    let name = month.and_then(|m| m.checked_sub(1)).and_then(|m| MONTHS.get(m)).copied().unwrap_or("");
    let day_of_month = parts[2].trim().parse::<f64>().map(|d| format!("{d}")).unwrap_or_else(|_| "NaN".into());
    format!("{name} {day_of_month}")
}

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub(crate) fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub(crate) fn parse_day(day: &str) -> Option<i64> {
    let b = day.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i64 = day[0..4].parse().ok()?;
    let m: i64 = day[5..7].parse().ok()?;
    let d: i64 = day[8..10].parse().ok()?;
    if !(1..=12).contains(&m) || d < 1 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    (civil_from_days(days) == (y, m, d)).then_some(days)
}

pub fn enumerate_days(since_day: &str, until_day: &str) -> Vec<String> {
    let (Some(start), Some(end)) = (parse_day(since_day), parse_day(until_day)) else { return Vec::new() };
    (start..=end)
        .map(|d| {
            let (y, m, dd) = civil_from_days(d);
            format!("{y:04}-{m:02}-{dd:02}")
        })
        .collect()
}

const HOUR_MS: i64 = 3_600_000;

fn parse_instant_ms(text: &str) -> Option<i64> {
    let text = text.strip_suffix('Z')?;
    let (date, time) = text.split_once('T')?;
    let days = parse_day(date)?;
    let (hms, millis) = match time.split_once('.') {
        Some((h, f)) if !f.is_empty() && f.len() <= 3 && f.bytes().all(|c| c.is_ascii_digit()) => (h, format!("{f:0<3}").parse::<i64>().ok()?),
        Some(_) => return None,
        None => (time, 0),
    };
    let p: Vec<&str> = hms.split(':').collect();
    if p.len() != 3 || p.iter().any(|s| s.len() != 2 || !s.bytes().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let (h, m, s): (i64, i64, i64) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    if h > 23 || m > 59 || s > 59 {
        return None;
    }
    Some(days * 86_400_000 + h * HOUR_MS + m * 60_000 + s * 1000 + millis)
}

pub fn instant_iso(ms: i64) -> String {
    let (y, m, d) = civil_from_days(ms.div_euclid(86_400_000));
    let rest = ms.rem_euclid(86_400_000);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rest / HOUR_MS, rest % HOUR_MS / 60_000, rest % 60_000 / 1000, rest % 1000)
}

pub fn enumerate_hour_starts(since_time: &str, until_time: &str) -> Vec<String> {
    let (Some(start), Some(end)) = (parse_instant_ms(since_time), parse_instant_ms(until_time)) else { return Vec::new() };
    if end <= start {
        return Vec::new();
    }
    (0..).map(|i| start + i * HOUR_MS).take_while(|c| *c < end).map(instant_iso).collect()
}

/// Janela horária de `makeWindow(.., "hour")`: alinhada ao minuto, 24 h para trás. Devolve (sinceTime, untilTime).
pub fn hour_window(now_ms: i64) -> (String, String) {
    let until = now_ms.div_euclid(60_000) * 60_000;
    (instant_iso(until - 24 * HOUR_MS), instant_iso(until))
}

pub fn parse_instant(text: &str) -> Option<i64> {
    parse_instant_ms(text)
}
