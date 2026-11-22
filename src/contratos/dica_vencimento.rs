//! Dica de vencimento da agenda (`apps/server/src/scheduling/DueHint.ts`).
//! Um tick ocioso pula o trabalho enquanto a dica é mais nova que 10 minutos.
//! `invalidate` depois de cada escrita; `record` só grava se ninguém escreveu desde a leitura.

const DUE_HINT_MAX_AGE_MS: i64 = 10 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hint {
    due_at_ms: i64,
    checked_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DueHint {
    version: u64,
    hint: Option<Hint>,
}

impl DueHint {
    pub fn new() -> Self {
        Self { version: 0, hint: None }
    }

    pub fn invalidate(&mut self) {
        self.version += 1;
        self.hint = None;
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn is_idle(&self, now_ms: i64) -> bool {
        match self.hint {
            Some(hint) => hint.due_at_ms > now_ms && now_ms - hint.checked_at_ms < DUE_HINT_MAX_AGE_MS,
            None => false,
        }
    }

    pub fn record(&mut self, read_version: u64, due_at_ms: i64, now_ms: i64) {
        if read_version == self.version {
            self.hint = Some(Hint { due_at_ms, checked_at_ms: now_ms });
        }
    }
}

impl Default for DueHint {
    fn default() -> Self {
        Self::new()
    }
}
