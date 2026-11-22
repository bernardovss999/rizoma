//! Migração única das visitas locais para o estado de cada conversa. Espelha `useThreadVisitedMigration.ts`.

use std::collections::{HashMap, HashSet};

pub struct ThreadShellVisit {
    pub environment_id: String,
    pub thread_id: String,
    /// `None` = servidor antigo (não rastreia visitas); `Some(None)` = rastreia, sem visita.
    pub last_visited_at: Option<Option<String>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct VisitSeed {
    pub environment_id: String,
    pub thread_id: String,
    pub visited_at: String,
}

fn iso_valida(texto: &str) -> bool {
    let b = texto.as_bytes();
    texto.is_ascii()
        && texto.len() >= 10
        && b[4] == b'-'
        && b[7] == b'-'
        && texto[..4].bytes().all(|c| c.is_ascii_digit())
        && texto[5..7].bytes().all(|c| c.is_ascii_digit())
        && texto[8..10].bytes().all(|c| c.is_ascii_digit())
        && (texto.len() == 10 || b[10] == b'T')
}

#[derive(Default)]
pub struct ThreadVisitedMigration {
    migrated: HashSet<String>,
}

impl ThreadVisitedMigration {
    /// Devolve as visitas a semear; cada conversa é vista uma só vez, com ou sem visita local.
    pub fn migrate(&mut self, threads: &[ThreadShellVisit], local_visits: &HashMap<String, String>) -> Vec<VisitSeed> {
        let mut seeds = Vec::new();
        for thread in threads {
            if !matches!(thread.last_visited_at, Some(None)) {
                continue;
            }
            let key = format!("{}:{}", thread.environment_id, thread.thread_id);
            if !self.migrated.insert(key.clone()) {
                continue;
            }
            let Some(local) = local_visits.get(&key).filter(|l| !l.is_empty()) else { continue };
            if !iso_valida(local) {
                continue;
            }
            seeds.push(VisitSeed {
                environment_id: thread.environment_id.clone(),
                thread_id: thread.thread_id.clone(),
                visited_at: local.clone(),
            });
        }
        seeds
    }
}
