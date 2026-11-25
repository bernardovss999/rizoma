//! Quando uma rotina vence e quando é a próxima. Contas em ms UTC; o fuso entra como deslocamento em segundos (ou
//! como regra `utc_ms -> segundos`, que acompanha o horário de verão).
//!
//! Um horário que passou com o app fechado nunca vira rajada: vence uma vez (com "recuperar") ou é dado como perdido
//! uma vez, e a contagem recomeça.

use super::{Gatilho, Opcoes, cron::Cron};

pub const DIA_MS: i64 = 86_400_000;
pub const MIN_MS: i64 = 60_000;
/// Com "recuperar ao abrir", um horário perdido ainda roda se o app abrir em até 12 h.
pub const LIMITE_ATRASO_MS: i64 = 12 * 3_600_000;
/// Folga antes de um horário contar como perdido (o relógio confere de poucos em poucos segundos).
pub const MARGEM_MS: i64 = 10 * MIN_MS;

/// O que fazer com uma rotina agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vencimento {
    Nada,
    Rodar { recuperada: bool },
    /// O horário (ms) passou e não será recuperado.
    Perdida(i64),
}

/// A agenda de uma rotina, com o que as contas precisam saber além do gatilho.
#[derive(Clone, Copy, Debug)]
pub struct Quando<'a> {
    pub gatilho: &'a Gatilho,
    /// Intervalo exato em ms (0 = o do gatilho).
    pub intervalo_ms: i64,
    /// O último horário já tratado.
    pub ultimo_ms: i64,
    pub recuperar: bool,
}

impl<'a> Quando<'a> {
    pub fn de(gatilho: &'a Gatilho, opcoes: &Opcoes, ultimo_ms: i64) -> Self {
        Self { gatilho, intervalo_ms: opcoes.intervalo_ms, ultimo_ms, recuperar: opcoes.recuperar }
    }

    /// O intervalo em ms, nunca abaixo de 1 minuto.
    pub fn intervalo(&self) -> i64 {
        let minutos = match self.gatilho {
            Gatilho::Intervalo { minutos } => *minutos as i64,
            _ => 0,
        };
        // O intervalo exato só vale enquanto arredonda para os minutos do gatilho (editar o gatilho vence).
        let exato = self.intervalo_ms > 0 && ((self.intervalo_ms + MIN_MS / 2) / MIN_MS).max(1) == minutos;
        (if exato { self.intervalo_ms } else { minutos * MIN_MS }).max(MIN_MS)
    }

    /// O horário mais recente que já passou (horário fixo, cron e data única).
    pub fn ultimo_horario(&self, agora_ms: i64, offset_secs: i64) -> Option<i64> {
        match self.gatilho {
            Gatilho::Unica { quando_ms } => (*quando_ms <= agora_ms).then_some(*quando_ms),
            Gatilho::Cron { expressao } => Cron::parse(expressao).ok().and_then(|c| c.last_at(agora_ms, offset_secs)),
            Gatilho::Diario { hora, minuto, dias } => (0..=7)
                .map(|d| horario_do_dia(*hora, *minuto, agora_ms - d * DIA_MS, offset_secs))
                .find(|h| *h <= agora_ms && dias[dia_da_semana(h + offset_secs * 1000)]),
            Gatilho::Manual | Gatilho::AoAbrirApp | Gatilho::Intervalo { .. } => None,
        }
    }

    /// Venceu agora? Quem chama já conferiu se a rotina está ativa. "Ao abrir o Rizoma" é decidido pelo motor.
    pub fn vencimento(&self, agora_ms: i64, offset_secs: i64) -> Vencimento {
        if let Gatilho::Intervalo { .. } = self.gatilho {
            let cada = self.intervalo();
            if self.ultimo_ms <= 0 {
                return Vencimento::Rodar { recuperada: false };
            }
            let atraso = agora_ms - self.ultimo_ms;
            return if atraso < cada {
                Vencimento::Nada
            } else if !self.recuperar && atraso >= cada + MARGEM_MS {
                Vencimento::Perdida(self.ultimo_ms + cada)
            } else {
                Vencimento::Rodar { recuperada: atraso >= 2 * cada }
            };
        }
        let Some(horario) = self.ultimo_horario(agora_ms, offset_secs) else { return Vencimento::Nada };
        if horario <= self.ultimo_ms {
            return Vencimento::Nada;
        }
        let atraso = agora_ms - horario;
        let limite = match (self.recuperar, self.gatilho) {
            // A data única não tem próxima: com "recuperar", roda mesmo muito atrasada.
            (true, Gatilho::Unica { .. }) => i64::MAX,
            (true, _) => LIMITE_ATRASO_MS,
            (false, _) => MARGEM_MS,
        };
        if atraso < limite { Vencimento::Rodar { recuperada: atraso > MARGEM_MS } } else { Vencimento::Perdida(horario) }
    }

    /// A próxima execução prevista. `None` sem horário (manual, ao abrir) ou com a data única já tratada.
    pub fn proxima(&self, agora_ms: i64, offset_secs: i64) -> Option<i64> {
        match self.gatilho {
            Gatilho::Manual | Gatilho::AoAbrirApp => None,
            Gatilho::Unica { quando_ms } => (*quando_ms > self.ultimo_ms).then_some(*quando_ms),
            // Atrasada (app fechado): fica no passado e a tela mostra "agora".
            Gatilho::Intervalo { .. } if self.ultimo_ms <= 0 => Some(agora_ms),
            Gatilho::Intervalo { .. } => Some(self.ultimo_ms + self.intervalo()),
            Gatilho::Cron { expressao } => Cron::parse(expressao).ok().and_then(|c| c.next_after(agora_ms, offset_secs)),
            Gatilho::Diario { hora, minuto, dias } => {
                if let Vencimento::Rodar { .. } = self.vencimento(agora_ms, offset_secs) {
                    return self.ultimo_horario(agora_ms, offset_secs);
                }
                (0..=8)
                    .map(|d| horario_do_dia(*hora, *minuto, agora_ms + d * DIA_MS, offset_secs))
                    .find(|h| *h > agora_ms && dias[dia_da_semana(h + offset_secs * 1000)])
            }
        }
    }

    /// Como [`Quando::proxima`], no calendário local de verdade: o horário fixo continua no mesmo relógio de parede
    /// quando o horário de verão começa ou termina entre agora e a próxima execução.
    pub fn proxima_no_fuso(&self, agora_ms: i64, regra: &dyn Fn(i64) -> i64) -> Option<i64> {
        let offset = regra(agora_ms);
        if let Gatilho::Diario { hora, minuto, dias } = self.gatilho
            && !matches!(self.vencimento(agora_ms, offset), Vencimento::Rodar { .. })
        {
            let marcados: Vec<u8> = (0..7u8).filter(|d| dias[*d as usize]).collect();
            if marcados.is_empty() {
                return None;
            }
            return crate::servico::agenda::proxima_no_fuso(&crate::servico::agenda::Agenda::HoraFixa { hora: *hora, minuto: *minuto, dias: marcados }, agora_ms, regra);
        }
        self.proxima(agora_ms, offset)
    }
}

/// O horário `hora:minuto` (relógio local) do dia de `instante_ms`, em ms UTC.
pub fn horario_do_dia(hora: u8, minuto: u8, instante_ms: i64, offset_secs: i64) -> i64 {
    let local = instante_ms + offset_secs * 1000;
    let inicio = local - local.rem_euclid(DIA_MS);
    inicio + (hora as i64 * 60 + minuto as i64) * MIN_MS - offset_secs * 1000
}

/// Dia da semana (0 = domingo) de um instante local em ms desde a época.
pub fn dia_da_semana(local_ms: i64) -> usize {
    (local_ms.div_euclid(DIA_MS) + 4).rem_euclid(7) as usize
}

/// (ano, mês, dia, hora, minuto) de um instante local em ms.
pub fn civil(local_ms: i64) -> (i64, u32, u32, u32, u32) {
    let days = local_ms.div_euclid(DIA_MS);
    let rest = local_ms.rem_euclid(DIA_MS) / MIN_MS;
    // Algoritmo de Howard Hinnant (days_from_civil invertido).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (rest / 60) as u32, (rest % 60) as u32)
}

pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
