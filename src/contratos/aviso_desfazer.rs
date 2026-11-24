//! Aviso único de desfazer para ações de conversa. Espelha `showThreadUndoNotice.ts` (sem toast/anúncio).

use std::collections::HashSet;

pub const UNDO_NOTICE_TTL_MS: u64 = 5_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UndoAction {
    Settled,
    Snoozed,
    Unpinned,
    Archived,
    Discarded,
}

impl UndoAction {
    fn noun(self, count: usize) -> &'static str {
        match (self == UndoAction::Discarded, count == 1) {
            (true, true) => "rascunho",
            (true, false) => "rascunhos",
            (false, true) => "conversa",
            (false, false) => "conversas",
        }
    }

    pub fn summary(self, count: usize) -> String {
        let verbo = match self {
            UndoAction::Settled => "Resolvida",
            UndoAction::Snoozed => "Adiada",
            UndoAction::Unpinned => "Desafixada",
            UndoAction::Archived => "Arquivada",
            UndoAction::Discarded => "Descartado",
        };
        let plural = count != 1;
        let verbo = match (self, plural) {
            (UndoAction::Discarded, true) => "Descartados".to_owned(),
            (_, true) => format!("{verbo}s"),
            _ => verbo.to_owned(),
        };
        format!("{verbo}: {count} {}", self.noun(count))
    }

    pub fn undone(self, count: usize) -> String {
        let acao = match self {
            UndoAction::Settled => "resolução",
            UndoAction::Snoozed => "adiamento",
            UndoAction::Unpinned => "desafixação",
            UndoAction::Archived => "arquivamento",
            UndoAction::Discarded => "descarte",
        };
        format!("Desfeito: {acao} de {count} {}", self.noun(count))
    }
}

