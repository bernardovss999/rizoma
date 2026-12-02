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

/// Onde o texto e o botão do aviso ficam, em x relativo à esquerda da pílula.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::desktop) struct Disposicao {
    pub texto: String,
    pub texto_x: f32,
    pub rotulo: String,
    pub botao_x: f32,
    pub botao_largura: f32,
}

const MARGEM_ESQ: f32 = 14.0;
const MARGEM_DIR: f32 = 8.0;
const FOLGA_BOTAO: f32 = 16.0;
const ENTRE: f32 = 10.0;

/// Põe o texto à esquerda e o botão à direita sem sobrepor: com o atalho no rótulo ("Ctrl+Z para desfazer") sem espaço,
/// o botão cai para "Desfazer"; o texto é elidido com "…" no que sobrar.
pub(in crate::desktop) fn dispor(
    medir_texto: &dyn Fn(&str) -> f32,
    medir_botao: &dyn Fn(&str) -> f32,
    resumo: &str,
    rotulo: &str,
    largura: f32,
) -> Disposicao {
    let minimo_do_texto = medir_texto(resumo).min(medir_texto("Arquivada…"));
    let mut rotulo = rotulo.to_owned();
    if MARGEM_ESQ + minimo_do_texto + ENTRE + medir_botao(&rotulo) + FOLGA_BOTAO + MARGEM_DIR > largura {
        rotulo = "Desfazer".to_owned();
    }
    let botao_largura = medir_botao(&rotulo) + FOLGA_BOTAO;
    let botao_x = (largura - MARGEM_DIR - botao_largura).max(MARGEM_ESQ);
    let disponivel = (botao_x - ENTRE - MARGEM_ESQ).max(0.0);
    let texto = crate::desktop::barra_lateral::elidir_texto(medir_texto, resumo, disponivel);
    Disposicao { texto, texto_x: MARGEM_ESQ, rotulo, botao_x, botao_largura }
}

#[cfg(test)]
#[path = "../../tests/regression/lateral-aviso-de-desfazer-texto-sobre-o-botao.rs"]
mod texto_sobre_o_botao;
