//! Ordem congelada enquanto a lista está aberta. Espelha `useOrderWhileOpen.ts`.

use std::collections::{HashMap, HashSet};

/// Ordena `items` pela ordem de abertura; chaves ausentes seguem no fim, na ordem própria.
pub fn keep_order<T: Clone>(items: &[T], order: Option<&[String]>, key: impl Fn(&T) -> String) -> Vec<T> {
    let Some(order) = order else { return items.to_vec() };
    let rank: HashMap<&str, usize> = order.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
    let mut ranked: Vec<(usize, &T)> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (rank.get(key(item).as_str()).copied().unwrap_or(order.len() + i), item))
        .collect();
    ranked.sort_by_key(|(r, _)| *r);
    ranked.into_iter().map(|(_, item)| item.clone()).collect()
}

/// `order` com as chaves novas no fim; sem novidade devolve a própria ordem.
pub fn with_arrived_keys(order: Option<&[String]>, keys: &[String]) -> Option<Vec<String>> {
    let known: HashSet<&str> = order.unwrap_or(&[]).iter().map(String::as_str).collect();
    let arrived: Vec<String> = keys.iter().filter(|k| !known.contains(k.as_str())).cloned().collect();
    if arrived.is_empty() {
        return order.map(<[String]>::to_vec);
    }
    let mut next = order.map(<[String]>::to_vec).unwrap_or_default();
    next.extend(arrived);
    Some(next)
}

/// Estado do gancho: fechada descarta a ordem; aberta congela e acrescenta o que chegou.
#[derive(Default)]
pub struct OrderWhileOpen {
    order: Option<Vec<String>>,
}

impl OrderWhileOpen {
    pub fn apply<T: Clone>(&mut self, items: &[T], key: impl Fn(&T) -> String, open: bool) -> Vec<T> {
        if !open {
            self.order = None;
            return items.to_vec();
        }
        let ordered = keep_order(items, self.order.as_deref(), &key);
        let keys: Vec<String> = ordered.iter().map(&key).collect();
        self.order = with_arrived_keys(self.order.as_deref(), &keys);
        ordered
    }
}
