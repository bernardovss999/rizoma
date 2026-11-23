//! O aviso de desfazer da barra lateral com os textos e o prazo do T3 (`showThreadUndoNotice.ts`, contrato em
//! `contratos::aviso_desfazer`): "Arquivada: 1 conversa", 5 segundos, o botão diz o atalho ("Ctrl+Z para desfazer",
//! `threadUndoLabel`) e, depois de desfazer, "Desfeito: arquivamento de 1 conversa".

use crate::contratos::aviso_desfazer::{UndoAction, UNDO_NOTICE_TTL_MS};
use crate::t3::navegacao::{UndoKind, UndoNotice};

fn acao(kind: &UndoKind) -> UndoAction {
    match kind {
        UndoKind::Archived => UndoAction::Archived,
        UndoKind::Snoozed => UndoAction::Snoozed,
        UndoKind::Settled => UndoAction::Settled,
    }
}

pub(in crate::desktop) fn resumo(n: &UndoNotice) -> String {
    acao(&n.kind).summary(n.ids.len())
}

pub(in crate::desktop) fn desfeito(n: &UndoNotice) -> String {
    acao(&n.kind).undone(n.ids.len())
}

/// `threadUndoLabel`: "Ctrl+Z para desfazer" com o atalho `thread.undo`; sem atalho, "Desfazer".
pub(in crate::desktop) fn rotulo_botao(atalho: &str) -> String {
    if atalho.trim().is_empty() { "Desfazer".to_owned() } else { format!("{atalho} para desfazer") }
}

/// O aviso some 5 s depois de aparecer (`now` e `shown_at` em segundos do egui).
pub(in crate::desktop) fn expirou(n: &UndoNotice, now: f64) -> bool {
    now - n.shown_at > UNDO_NOTICE_TTL_MS as f64 / 1000.0
}
