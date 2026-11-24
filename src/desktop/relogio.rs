//! Os relógios do T3 na tela (`useNowSecond`, `useNowMinute`, `useDeadline`; contrato em `contratos::prazo`).
//!
//! O egui só redesenha quando algo pede; um texto que depende da hora ("Trabalhando há 12 s", "Reiniciou às 15:00",
//! a prévia "Daqui a 1 hora 16:05") ficaria parado. `a_cada` pede o próximo quadro na virada do segundo ou do minuto
//! do relógio de parede; `no_prazo` pede o quadro do instante em que o prazo passa.

use crate::contratos::prazo::{deadline_passed, tick_delay, timer_delay};
use eframe::egui;
use std::time::Duration;

pub(in crate::desktop) const SEGUNDO: i64 = 1_000;
pub(in crate::desktop) const MINUTO: i64 = 60_000;

/// `useNowSecond`/`useNowMinute`: redesenha na próxima fronteira do período. Devolve a espera pedida (ms).
pub(in crate::desktop) fn a_cada(ctx: &egui::Context, periodo_ms: i64, agora_ms: i64) -> i64 {
    let espera = tick_delay(periodo_ms, agora_ms);
    ctx.request_repaint_after(Duration::from_millis(espera as u64));
    espera
}

/// `useDeadline`: o prazo já passou? Se não, redesenha quando passar (prazo `None` nunca passa).
pub(in crate::desktop) fn no_prazo(ctx: &egui::Context, prazo_ms: Option<i64>, agora_ms: i64) -> bool {
    let passou = deadline_passed(prazo_ms, agora_ms);
    if let (false, Some(p)) = (passou, prazo_ms) {
        ctx.request_repaint_after(Duration::from_millis(timer_delay(p, agora_ms) as u64));
    }
    passou
}
