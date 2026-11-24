//! Próxima execução de uma tarefa agendada. Origem: `apps/server/src/scheduledTasks/Schedule.ts`.
//! O relógio é civil, com o fuso que o chamador passa em segundos.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Agenda {
    HoraFixa { hora: u8, minuto: u8, dias: Vec<u8> },
}

pub fn proxima(agenda: &Agenda, de_ms: i64, fuso_segs: i64) -> Option<i64> {
    match agenda {
        Agenda::HoraFixa { hora, minuto, dias } => proxima_hora_fixa(*hora, *minuto, dias, de_ms, fuso_segs),
    }
}

fn proxima_hora_fixa(hora: u8, minuto: u8, dias: &[u8], de_ms: i64, fuso_segs: i64) -> Option<i64> {
    let local = de_ms + fuso_segs * 1000;
    let (ano, mes, dia) = civil(local.div_euclid(86_400_000));
    let filtro: Vec<u8> = {
        let mut d: Vec<u8> = dias.iter().copied().filter(|d| *d <= 6).collect();
        d.sort_unstable();
        d.dedup();
        d
    };
    for desloca in 0..=7 {
        let (a, m, d) = soma_dias(ano, mes, dia, desloca);
        let candidato = unix_ms(a, m, d, hora, minuto) - fuso_segs * 1000;
        if candidato <= de_ms {
            continue;
        }
        if !filtro.is_empty() && filtro.len() < 7 && !filtro.contains(&dia_da_semana(a, m, d)) {
            continue;
        }
        return Some(candidato);
    }
    None
}

/// Instante UTC em milissegundos de uma data civil. O dia da semana usa 0 = domingo.
pub fn unix_ms(ano: i32, mes: u32, dia: u32, hora: u8, minuto: u8) -> i64 {
    (dias_desde_era(ano, mes, dia) as i64) * 86_400_000 + (hora as i64) * 3_600_000 + (minuto as i64) * 60_000
}

pub fn dia_da_semana(ano: i32, mes: u32, dia: u32) -> u8 {
    // 1970-01-01 foi quinta; 0 = domingo.
    (dias_desde_era(ano, mes, dia) + 4).rem_euclid(7) as u8
}

fn dias_desde_era(ano: i32, mes: u32, dia: u32) -> i32 {
    // Howard Hinnant, days_from_civil. A época Unix é 1970-01-01, uma quinta; somamos 4 para domingo = 0
    // só no dia da semana. Aqui devolvemos dias desde 1970-01-01.
    let y = if mes <= 2 { ano - 1 } else { ano };
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u32;
    let mp = if mes > 2 { mes - 3 } else { mes + 9 };
    let doy = (153 * mp + 2) / 5 + dia - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i32 - 719468
}

fn civil(dias: i64) -> (i32, u32, u32) {
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i32 + era as i32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = if m <= 2 { y + 1 } else { y };
    (ano, m as u32, d as u32)
}

fn soma_dias(ano: i32, mes: u32, dia: u32, n: i32) -> (i32, u32, u32) {
    civil(dias_desde_era(ano, mes, dia) as i64 + n as i64)
}

/// `nextScheduledRunAt` no relógio local de verdade: o horário fixo fica no calendário local mesmo quando o horário
/// de verão começa ou termina entre agora e a próxima execução. `regra`: `utc_ms -> deslocamento em segundos`.
/// Um horário pulado pelo horário de verão naquele dia passa para o dia seguinte.
pub fn proxima_no_fuso(agenda: &Agenda, de_ms: i64, regra: &dyn Fn(i64) -> i64) -> Option<i64> {
    let Agenda::HoraFixa { hora, minuto, dias } = agenda;
    let mut filtro: Vec<u8> = dias.iter().copied().filter(|d| *d <= 6).collect();
    filtro.sort_unstable();
    filtro.dedup();
    let hoje = (de_ms + regra(de_ms) * 1000).div_euclid(86_400_000);
    for desloca in 0..=8 {
        let (a, m, d) = civil(hoje + desloca);
        if !filtro.is_empty() && filtro.len() < 7 && !filtro.contains(&dia_da_semana(a, m, d)) {
            continue;
        }
        let parede = unix_ms(a, m, d, *hora, *minuto);
        let Some(utc) = crate::automacoes::fuso::local_to_utc(parede, None, regra) else { continue };
        if utc > de_ms {
            return Some(utc);
        }
    }
    None
}

#[cfg(test)]
/// `2026-11-01T03:00:00-05:00` e `2026-11-01T08:00:00.000Z` caem no mesmo instante.
pub fn analisar_instante(texto: &str) -> Option<i64> {
    let texto = texto.trim();
    let (data, hora) = texto.split_once('T')?;
    let mut partes = data.split('-');
    let ano: i32 = partes.next()?.parse().ok()?;
    let mes: u32 = partes.next()?.parse().ok()?;
    let dia: u32 = partes.next()?.parse().ok()?;
    let hora = hora.trim_end_matches('Z');
    let (relogio, fuso) = if let Some(p) = hora.rfind(['+', '-']) {
        if p > 0 { (&hora[..p], Some(&hora[p..])) } else { (hora, None) }
    } else {
        (hora, None)
    };
    let mut pedacos = relogio.split(':');
    let h: u8 = pedacos.next()?.parse().ok()?;
    let m: u8 = pedacos.next()?.parse().ok()?;
    let s: f64 = pedacos.next().unwrap_or("0").parse().ok()?;
    let mut ms = unix_ms(ano, mes, dia, h, m) + (s * 1000.0) as i64;
    if let Some(fuso) = fuso {
        let sinal = if fuso.starts_with('-') { 1 } else { -1 };
        let corpo = &fuso[1..];
        let (fh, fm) = corpo.split_once(':').unwrap_or((corpo, "0"));
        let fh: i64 = fh.parse().ok()?;
        let fm: i64 = fm.parse().ok()?;
        ms += sinal * (fh * 3_600_000 + fm * 60_000);
    }
    Some(ms)
}
