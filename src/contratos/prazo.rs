//! Prazos e relógios: espelha `useDeadline`, `clock.ts` e `useEnvironmentDisconnectDelay`.

pub const MAX_TIMEOUT_MS: i64 = 2_147_483_647;
pub const DISCONNECT_DELAY_MS: i64 = 20_000;

/// Prazo `null` nunca passa; senão passa quando `agora >= prazo`.
pub fn deadline_passed(deadline_ms: Option<i64>, now_ms: i64) -> bool {
    deadline_ms.is_some_and(|d| now_ms >= d)
}

pub fn deadline_after(now_ms: i64, delay_ms: i64) -> i64 {
    now_ms + delay_ms
}

/// Espera até o prazo, limitada ao teto do temporizador (acima dele dispararia na hora).
pub fn timer_delay(deadline_ms: i64, now_ms: i64) -> i64 {
    (deadline_ms - now_ms).clamp(0, MAX_TIMEOUT_MS)
}

/// Cada tique cai na fronteira do relógio de parede.
pub fn tick_delay(period_ms: i64, now_ms: i64) -> i64 {
    period_ms - now_ms.rem_euclid(period_ms)
}

pub fn second_tick(now_ms: i64) -> i64 {
    now_ms.div_euclid(1000) * 1000
}

/// Diferença do relógio do ambiente: a mais próxima de 0 dentro da janela do pedido.
pub fn server_clock_offset(server_time_ms: Option<f64>, requested_at: i64, received_at: i64) -> Option<i64> {
    let s = server_time_ms.filter(|v| v.is_finite())? as i64;
    Some(if s > received_at {
        s - received_at
    } else if s < requested_at {
        s - requested_at
    } else {
        0
    })
}

/// Quanto tempo o mesmo id não nulo ficou igual; toda troca reinicia o prazo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldFor {
    environment_id: Option<String>,
    deadline: i64,
}

impl HeldFor {
    pub fn new(environment_id: Option<&str>, delay_ms: i64, now_ms: i64) -> Self {
        Self { environment_id: environment_id.map(str::to_owned), deadline: now_ms + delay_ms }
    }

    pub fn step(&mut self, environment_id: Option<&str>, delay_ms: i64, now_ms: i64) -> bool {
        if self.environment_id.as_deref() != environment_id {
            *self = Self::new(environment_id, delay_ms, now_ms);
        }
        environment_id.is_some() && deadline_passed(self.environment_id.as_ref().map(|_| self.deadline), now_ms)
    }
}
