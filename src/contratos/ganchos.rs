//! A lógica sem tela de hooks do T3: a ordem que a lista tinha ao abrir, a releitura uma vez por mutação da
//! pasta de trabalho e o arrasto que redimensiona um painel (largura padrão até o usuário escolher uma, gravada
//! só quando o ponteiro de fato andou).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useOrderWhileOpen.ts`,
//! `useWorkspaceMutationRefresh.ts`, `useResizeDrag.ts` e `useResizableWidth.ts`.

use std::collections::HashMap;

/// `keepOrder`: põe `items` na ordem `order` pela chave; os que não estão em `order` vêm depois, na ordem deles.
pub fn keep_order<T: Clone>(items: &[T], order: Option<&[String]>, key: impl Fn(&T) -> String) -> Vec<T> {
    let Some(order) = order else { return items.to_vec() };
    let rank: HashMap<&str, usize> = order.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
    let mut ranked: Vec<(usize, &T)> = items.iter().enumerate().map(|(i, item)| (rank.get(key(item).as_str()).copied().unwrap_or(order.len() + i), item)).collect();
    ranked.sort_by_key(|(r, _)| *r);
    ranked.into_iter().map(|(_, item)| item.clone()).collect()
}

/// `withArrivedKeys`: `order` com as chaves novas no fim, ou `None` quando nada chegou (a mesma ordem).
pub fn with_arrived_keys(order: Option<&[String]>, keys: &[String]) -> Option<Vec<String>> {
    let known: std::collections::HashSet<&str> = order.unwrap_or(&[]).iter().map(String::as_str).collect();
    let arrived: Vec<String> = keys.iter().filter(|k| !known.contains(k.as_str())).cloned().collect();
    if arrived.is_empty() {
        return None;
    }
    let mut next = order.map(<[String]>::to_vec).unwrap_or_default();
    next.extend(arrived);
    Some(next)
}

/// `useOrderWhileOpen`: enquanto a lista está aberta, a linha que um pino (ou uma edição) moveria não escorrega
/// de baixo do ponteiro; o que chega depois entra no fim e também segura o lugar. Fechada, a ordem é a da fonte.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrdemAoAbrir {
    order: Option<Vec<String>>,
}

impl OrdemAoAbrir {
    pub fn aplicar<T: Clone>(&mut self, items: &[T], key: impl Fn(&T) -> String, open: bool) -> Vec<T> {
        if !open {
            self.order = None;
            return items.to_vec();
        }
        let ordered = keep_order(items, self.order.as_deref(), &key);
        let keys: Vec<String> = ordered.iter().map(&key).collect();
        if let Some(next) = with_arrived_keys(self.order.as_deref(), &keys) {
            self.order = Some(next);
        }
        ordered
    }
}

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;

fn relative_time_unit_ms(elapsed_ms: i64) -> i64 {
    if elapsed_ms < HOUR_MS {
        MINUTE_MS
    } else if elapsed_ms < DAY_MS {
        HOUR_MS
    } else {
        DAY_MS
    }
}

/// `relativeTimeElapsedMs`: o tempo passado arredondado para baixo na precisão do rótulo; rótulos iguais dão
/// valores iguais (a tela só muda quando o texto muda).
pub fn relative_time_elapsed_ms(at_ms: i64, now_ms: i64) -> i64 {
    let elapsed = (now_ms - at_ms).max(0);
    let unit = relative_time_unit_ms(elapsed);
    elapsed / unit * unit
}

/// `msUntilRelativeTimeChange`: quanto falta para o rótulo mudar, com teto de um dia.
pub fn ms_until_relative_time_change(at_ms: i64, now_ms: i64) -> i64 {
    let elapsed = (now_ms - at_ms).max(0);
    let unit = relative_time_unit_ms(elapsed);
    let next = at_ms + (elapsed / unit + 1) * unit;
    (next - now_ms).min(DAY_MS)
}

/// As partes do rótulo: o valor curto ("5 min") e a frase inteira ("há 5 min").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TempoRelativo {
    pub value: String,
    pub label: String,
}

pub fn format_relative_elapsed(elapsed_ms: i64) -> TempoRelativo {
    let seconds = elapsed_ms / 1000;
    if seconds < 60 {
        return TempoRelativo { value: "agora mesmo".into(), label: "agora mesmo".into() };
    }
    let minutes = seconds / 60;
    let value = if minutes < 60 {
        format!("{minutes} min")
    } else if minutes / 60 < 24 {
        format!("{} h", minutes / 60)
    } else {
        format!("{} d", minutes / 60 / 24)
    };
    TempoRelativo { label: format!("há {value}"), value }
}

/// `useRelativeTimeState`: sem data, data inválida ou o rótulo relativo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EstadoTempoRelativo {
    Missing,
    Invalid,
    Relative(TempoRelativo),
}

pub fn relative_time_state(at_ms: Option<i64>, now_ms: i64) -> EstadoTempoRelativo {
    match at_ms {
        None => EstadoTempoRelativo::Missing,
        Some(at) if at <= 0 => EstadoTempoRelativo::Invalid,
        Some(at) => EstadoTempoRelativo::Relative(format_relative_elapsed(relative_time_elapsed_ms(at, now_ms))),
    }
}
