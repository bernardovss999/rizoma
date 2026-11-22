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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoEntry {
    pub action: UndoAction,
    pub claim_key: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct UndoNotice {
    pub action: UndoAction,
    pub count: usize,
}

/// `claims` representa `ThreadUndo`: uma reivindicação some ao ser invalidada ou concluída.
#[derive(Default)]
pub struct UndoCenter {
    claims: HashSet<String>,
    live: Vec<UndoEntry>,
    shortcut_claimed: bool,
}

impl UndoCenter {
    pub fn begin(&mut self, key: &str) {
        self.claims.insert(key.to_owned());
    }

    /// Invalida a reivindicação; entradas obsoletas saem do aviso na hora. Devolve as já confirmadas (commit).
    pub fn invalidate(&mut self, key: &str) -> Vec<UndoEntry> {
        self.claims.remove(key);
        self.drop_stale()
    }

    fn drop_stale(&mut self) -> Vec<UndoEntry> {
        let (vivas, obsoletas): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.live).into_iter().partition(|e| self.claims.contains(&e.claim_key));
        self.live = vivas;
        obsoletas
    }

    /// Mostra o aviso; reivindicação já inválida é ignorada. O atalho Ctrl+Z passa a valer.
    pub fn show(&mut self, entry: UndoEntry) -> bool {
        if !self.claims.contains(&entry.claim_key) {
            return false;
        }
        self.live.push(entry);
        self.shortcut_claimed = true;
        true
    }

    /// Aviso atual: o grupo final de entradas com a mesma ação da mais recente.
    pub fn notice(&self) -> Option<UndoNotice> {
        let latest = self.live.last()?;
        let count = self.live.iter().rev().take_while(|e| e.action == latest.action).count();
        Some(UndoNotice { action: latest.action, count })
    }

    /// Reivindica o grupo antes de aguardar, para que repetir não restaure duas vezes. Devolve as chaves a desfazer.
    pub fn begin_undo(&mut self) -> Vec<UndoEntry> {
        let Some(notice) = self.notice() else { return Vec::new() };
        let start = self.live.len() - notice.count;
        let grupo: Vec<UndoEntry> = self.live.drain(start..).collect();
        let atuais: Vec<UndoEntry> = grupo.into_iter().filter(|e| self.claims.contains(&e.claim_key)).collect();
        for e in &atuais {
            self.claims.remove(&e.claim_key);
        }
        atuais
    }

    /// Passados 5 s tudo vira definitivo; devolve as entradas a confirmar.
    pub fn expire(&mut self) -> Vec<UndoEntry> {
        let expiradas = std::mem::take(&mut self.live);
        for e in &expiradas {
            self.claims.remove(&e.claim_key);
        }
        expiradas
    }

    pub fn claims_shortcut(&self) -> bool {
        self.shortcut_claimed && !self.live.is_empty()
    }

    /// Qualquer outra tecla ou edição devolve Ctrl+Z ao campo de texto.
    pub fn release_shortcut(&mut self) {
        self.shortcut_claimed = false;
    }
}
