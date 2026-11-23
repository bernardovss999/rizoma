//! O fuso de cada instante, com o horário de verão do sistema, e a conversão de um horário de parede para UTC.
//!
//! O T3 usa o fuso IANA do servidor (`DateTime.withCurrentZoneLocal`); aqui o servidor é o próprio app, então vale o
//! fuso do Windows (`SystemTimeToTzSpecificLocalTime`, que aplica a regra de horário de verão da data pedida). Os
//! cálculos recebem a regra como função (`utc_ms -> deslocamento em segundos`) para os testes usarem um fuso fixo ou
//! um fuso com horário de verão sem depender da máquina.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/settings/scheduledTasksSettings.logic.ts` (`toDateTimeLocalValue`, horário pulado ou
//! repetido) e `packages/client-runtime/src/scheduledTaskTimeZone.ts`.

const DAY_MS: i64 = 86_400_000;
const MIN_MS: i64 = 60_000;

/// O deslocamento (segundos) do fuso do sistema no instante `utc_ms`.
pub fn offset_at(utc_ms: i64) -> i64 {
    #[cfg(windows)]
    {
        if let Some(offset) = windows_offset_at(utc_ms) {
            return offset;
        }
    }
    let _ = utc_ms;
    crate::ledger::local_offset_secs()
}

#[cfg(windows)]
fn windows_offset_at(utc_ms: i64) -> Option<i64> {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SystemTimeToTzSpecificLocalTime(zone: *const std::ffi::c_void, utc: *const SystemTime, local: *mut SystemTime) -> i32;
    }
    let (y, m, d) = civil_from_days(utc_ms.div_euclid(DAY_MS));
    if !(1601..=30827).contains(&y) {
        return None;
    }
    let rest = utc_ms.rem_euclid(DAY_MS);
    let utc = SystemTime { year: y as u16, month: m as u16, day: d as u16, hour: (rest / 3_600_000) as u16, minute: (rest / MIN_MS % 60) as u16, ..Default::default() };
    let mut local = SystemTime::default();
    // SAFETY: as duas estruturas têm o layout de SYSTEMTIME e vivem até o fim da chamada; fuso nulo = o ativo.
    let ok = unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) };
    if ok == 0 {
        return None;
    }
    let local_ms = days_from_civil(local.year as i64, local.month as u32, local.day as u32) * DAY_MS + (local.hour as i64 * 60 + local.minute as i64) * MIN_MS;
    let utc_minute = utc_ms - utc_ms.rem_euclid(MIN_MS);
    Some((local_ms - utc_minute) / 1000)
}

/// O instante UTC de um horário de parede (`local_ms`: data e hora locais contadas como se fossem UTC).
/// `None` quando o horário não existe (pulado pelo horário de verão). Num horário que se repete, vale o
/// deslocamento `preferido` se ele servir (a edição que fica na mesma hora repetida); senão, o primeiro.
pub fn local_to_utc(local_ms: i64, preferido: Option<i64>, regra: &dyn Fn(i64) -> i64) -> Option<i64> {
    let mut candidatos: Vec<i64> = Vec::new();
    for offset in [regra(local_ms - DAY_MS), regra(local_ms), regra(local_ms + DAY_MS)] {
        let utc = local_ms - offset * 1000;
        if regra(utc) == offset && !candidatos.contains(&utc) {
            candidatos.push(utc);
        }
    }
    candidatos.sort_unstable();
    if let Some(p) = preferido
        && let Some(utc) = candidatos.iter().find(|utc| local_ms - **utc == p * 1000)
    {
        return Some(*utc);
    }
    candidatos.first().copied()
}

/// O horário de parede (ms "como se fosse UTC") de um instante.
pub fn utc_to_local(utc_ms: i64, regra: &dyn Fn(i64) -> i64) -> i64 {
    utc_ms + regra(utc_ms) * 1000
}

/// O rótulo curto do fuso (`scheduleTimeZoneLabel`): `UTC` sem deslocamento, senão `GMT-3`, `GMT+5:30`.
pub fn zone_label(offset_secs: i64) -> String {
    if offset_secs == 0 {
        return "UTC".into();
    }
    let sign = if offset_secs < 0 { '-' } else { '+' };
    let total = offset_secs.abs() / 60;
    let (h, m) = (total / 60, total % 60);
    if m == 0 { format!("GMT{sign}{h}") } else { format!("GMT{sign}{h}:{m:02}") }
}

/// Dias desde 1970-01-01 de uma data civil.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A data civil de um dia contado desde 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Uma regra de fuso de teste com horário de verão no estilo dos EUA (segundo domingo de março às 2h até o primeiro
/// domingo de novembro às 2h), com o deslocamento padrão em segundos. Só para testes e documentação.
pub fn regra_eua(padrao_secs: i64) -> impl Fn(i64) -> i64 {
    move |utc_ms: i64| {
        let (y, ..) = civil_from_days((utc_ms + padrao_secs * 1000).div_euclid(DAY_MS));
        let domingo = |mes: u32, n: u32| {
            let primeiro = days_from_civil(y, mes, 1);
            let dow = (primeiro + 4).rem_euclid(7);
            primeiro + (7 - dow) % 7 + 7 * (n as i64 - 1)
        };
        // Começa às 2h no horário padrão; termina às 2h no horário de verão (= 1h padrão).
        let inicio = domingo(3, 2) * DAY_MS + 2 * 3_600_000 - padrao_secs * 1000;
        let fim = domingo(11, 1) * DAY_MS + 2 * 3_600_000 - (padrao_secs + 3600) * 1000;
        if utc_ms >= inicio && utc_ms < fim { padrao_secs + 3600 } else { padrao_secs }
    }
}
