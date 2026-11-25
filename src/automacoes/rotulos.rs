//! Os textos das tarefas agendadas em pt-BR: a agenda (`scheduleLabel`), a próxima execução relativa
//! (`relativeLabel`), a linha de estado da lista e a linha curta do painel da conversa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/web/src/components/settings/scheduledTasksSettings.logic.ts`, `ScheduledTasksSettings.tsx` e
//! `apps/web/src/components/chat/ThreadAutomationsPanel.tsx`.

use crate::agenda::{Agendado, Cron, Freq};

/// Dia da semana abreviado (0 = domingo), como o `weekdayShortLabel` em pt-BR.
pub const DIAS_CURTOS: [&str; 7] = ["dom.", "seg.", "ter.", "qua.", "qui.", "sex.", "sáb."];
/// Os botões de dia do editor (`WEEKDAY_SHORT`), na ordem de segunda a domingo (`WEEKDAY_ORDER`).
pub const DIAS_BOTOES: [&str; 7] = ["Do", "Se", "Te", "Qa", "Qi", "Sx", "Sá"];
pub const ORDEM_DIAS: [u8; 7] = [1, 2, 3, 4, 5, 6, 0];

/// `formatTimeOfDay` com o ajuste "Formato da hora" (`locale`, `12-hour`, `24-hour`). pt-BR usa 24 horas.
pub fn hora(hour: u32, minute: u32, formato: &str) -> String {
    let (hour, minute) = (hour % 24, minute % 60);
    if formato != "12-hour" {
        return format!("{hour:02}:{minute:02}");
    }
    let (h, sufixo) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{h}:{minute:02} {sufixo}")
}

/// `formatDateTimeTimestamp`: data média e hora curta ("20 de nov. de 2026, 17:30").
pub fn data_hora(utc_ms: i64, offset_secs: i64, formato: &str) -> String {
    const MESES: [&str; 12] = ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."];
    let local = utc_ms + offset_secs * 1000;
    let (y, m, d) = super::fuso::civil_from_days(local.div_euclid(86_400_000));
    let resto = local.rem_euclid(86_400_000) / 60_000;
    format!("{d} de {} de {y}, {}", MESES[(m - 1) as usize], hora((resto / 60) as u32, (resto % 60) as u32, formato))
}

/// A agenda da tarefa (`scheduleLabel`). O fuso só entra nos horários fixos, como no T3.
pub fn agenda(a: &Agendado, formato: &str, zona: Option<&str>) -> String {
    let com_zona = |texto: String| match zona {
        Some(z) => format!("{texto} {z}"),
        None => texto,
    };
    let quando = hora(a.hour as u32, a.minute as u32, formato);
    match a.freq() {
        Freq::Data(t) => format!("Uma vez, {}", data_hora(t, super::fuso::offset_at(t), formato)),
        Freq::Intervalo(_) => {
            let ms = a.interval_ms();
            if ms % 60_000 == 0 { format!("A cada {} min", ms / 60_000) } else { format!("A cada {} s", (ms + 500) / 1000) }
        }
        Freq::Diaria => com_zona(format!("Todo dia às {quando}")),
        Freq::Semanal(dias) if dias.len() == 5 && dias.iter().all(|d| (1..=5).contains(d)) => com_zona(format!("Dias úteis às {quando}")),
        Freq::Semanal(dias) => {
            let nomes: Vec<&str> = dias.iter().map(|d| DIAS_CURTOS.get(*d as usize).copied().unwrap_or("")).collect();
            com_zona(format!("{} às {quando}", nomes.join(", ")))
        }
        // Extra do Rizoma: cron de 5 campos.
        Freq::Cron(expr) => match Cron::parse(&expr) {
            Ok(cron) => com_zona(format!("Cron {}", cron.canonical())),
            Err(_) => format!("Cron inválido: {expr}"),
        },
        Freq::Manual => "Manual".into(),
        Freq::AoAbrir => "Ao abrir o Rizoma".into(),
    }
}

/// O rótulo de uma agenda de horário fixo vem com o fuso; os outros, sem.
pub fn agenda_com_fuso(a: &Agendado, formato: &str, offset_secs: i64) -> String {
    agenda(a, formato, Some(&super::fuso::zone_label(offset_secs)))
}

/// `relativeLabel`: quando é a próxima execução. No passado, o tempo decorrido; sem horário, "Não agendada".
pub fn relativo(valor: Option<i64>, agora_ms: i64) -> String {
    let Some(valor) = valor else { return "Não agendada".into() };
    let diff = valor - agora_ms;
    if diff <= 0 {
        let passou = -diff;
        return if passou < 60_000 {
            "agora mesmo".into()
        } else if passou < 3_600_000 {
            format!("há {} min", passou / 60_000)
        } else if passou < 86_400_000 {
            format!("há {} h", passou / 3_600_000)
        } else {
            format!("há {} d", passou / 86_400_000)
        };
    }
    let minutos = (diff + 59_999) / 60_000;
    if minutos < 2 {
        return "em menos de um minuto".into();
    }
    if minutos < 60 {
        return format!("em {minutos} min");
    }
    let horas = (minutos as f64 / 60.0).round() as i64;
    if horas < 24 {
        return format!("em {horas} h");
    }
    format!("em {} d", (horas as f64 / 24.0).round() as i64)
}

/// A linha de estado da lista (`ScheduledTaskRow`): agenda · Pausada / Próxima execução em… / Não agendada.
pub fn linha_lista(a: &Agendado, proxima: Option<i64>, agora_ms: i64, formato: &str, offset_secs: i64) -> String {
    let agenda = agenda_com_fuso(a, formato, offset_secs);
    let estado = if !a.enabled {
        "Pausada".to_owned()
    } else if proxima.is_some() {
        format!("Próxima execução {}", relativo(proxima, agora_ms))
    } else {
        "Não agendada".to_owned()
    };
    format!("{agenda} · {estado}")
}

/// A linha curta do painel da conversa (`taskScheduleLine`): agenda · próxima em… / · pausada.
pub fn linha_painel(a: &Agendado, proxima: Option<i64>, agora_ms: i64, formato: &str, offset_secs: i64) -> String {
    let agenda = agenda_com_fuso(a, formato, offset_secs);
    if !a.enabled {
        format!("{agenda} · pausada")
    } else if proxima.is_some() {
        format!("{agenda} · próxima {}", relativo(proxima, agora_ms))
    } else {
        agenda
    }
}
