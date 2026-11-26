//! Cron de 5 campos: `minuto hora dia mês dia-da-semana` (extra do Rizoma na tela de tarefas agendadas).

use super::calendario::{DIA_MS, MIN_MS, civil, dia_da_semana};

/// Até onde procurar: dois 29 de fevereiro ficam até 8 anos afastados (2096 → 2104).
const JANELA_DIAS: i64 = 8 * 366 + 1;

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

    /// A mesma regra escrita de um jeito só. Nos campos de dia, `*` quer dizer "sem restrição" e muda a regra (um ou
    /// o outro): um campo restrito que cobre todos os valores sai como faixa.
    pub fn canonical(&self) -> String {
        let dia = |any: bool, flags: &[bool], min: u32, max: u32| -> String {
            if any {
                return "*".into();
            }
            let campo = canon_field(flags, min, max);
            if campo == "*" { format!("{min}-{max}") } else { campo }
        };
        format!(
            "{} {} {} {} {}",
            canon_field(&self.minute, 0, 59),
            canon_field(&self.hour, 0, 23),
            dia(self.dom_any, &self.dom[1..], 1, 31),
            canon_field(&self.month[1..], 1, 12),
            dia(self.dow_any, &self.dow, 0, 6),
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

    /// Último minuto já começado, até 8 anos atrás.
    pub fn last_at(&self, now_ms: i64, offset_secs: i64) -> Option<i64> {
        self.scan(now_ms, offset_secs, false)
    }

    fn scan(&self, now_ms: i64, offset_secs: i64, forward: bool) -> Option<i64> {
        let local_now = now_ms + offset_secs * 1000;
        let today = local_now.div_euclid(DIA_MS);
        for step in 0..JANELA_DIAS {
            let day = if forward { today + step } else { today - step };
            let (_, month, d, ..) = civil(day * DIA_MS);
            if month == 0 || month > 12 || !self.month[month as usize] {
                continue;
            }
            let wd = dia_da_semana(day * DIA_MS);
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
                    let local = day * DIA_MS + (hour as i64 * 60 + minute as i64) * MIN_MS;
                    let utc = local - offset_secs * 1000;
                    if forward && utc > now_ms {
                        return Some(utc);
                    }
                    if !forward && utc <= now_ms {
                        return Some(utc);
                    }
                }
            }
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
