//! Prazos e relógios: espelha `useDeadline`, `clock.ts` e `useEnvironmentDisconnectDelay`.

pub const MAX_TIMEOUT_MS: i64 = 2_147_483_647;

/// Prazo `null` nunca passa; senão passa quando `agora >= prazo`.
pub fn deadline_passed(deadline_ms: Option<i64>, now_ms: i64) -> bool {
    deadline_ms.is_some_and(|d| now_ms >= d)
}

/// Espera até o prazo, limitada ao teto do temporizador (acima dele dispararia na hora).
pub fn timer_delay(deadline_ms: i64, now_ms: i64) -> i64 {
    (deadline_ms - now_ms).clamp(0, MAX_TIMEOUT_MS)
}

/// Cada tique cai na fronteira do relógio de parede.
pub fn tick_delay(period_ms: i64, now_ms: i64) -> i64 {
    period_ms - now_ms.rem_euclid(period_ms)
}

#[cfg(test)]
pub fn second_tick(now_ms: i64) -> i64 {
    now_ms.div_euclid(1000) * 1000
}
