//! "Editar daqui": editar um pedido anterior e refazer a conversa a partir dele, como o t3code (editar a mensagem do
//! usuário volta a conversa para antes dela, desfaz os arquivos dos turnos seguintes e manda o pedido novo).
//!
//! Adaptado do t3code (`apps/web/src/components/chat/MessagesTimeline.tsx` e `ChatComposer.tsx`: editar e reenviar),
//! Copyright (c) 2026 T3 Tools Inc., MIT. No Rizoma a sessão do CLI recomeça e o histórico até ali vai na próxima
//! mensagem (a mesma passagem usada ao bifurcar, `handoff.rs`); os arquivos voltam pelo ponto de restauração do turno.

use crate::threads::{Message, Role, Thread};

/// O que a edição precisa fazer além de cortar a conversa.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rewind {
    /// O ponto de restauração do primeiro turno depois do pedido editado (a pasta volta para antes dele).
    pub checkpoint: Option<String>,
    /// Quantas mensagens saíram da conversa.
    pub removed: usize,
}

/// Dá para editar a mensagem `at`? Só pedidos do usuário, com a conversa parada.
pub fn can_edit(thread: &Thread, at: usize, running: bool) -> bool {
    !running && thread.messages.get(at).is_some_and(|m| m.role == Role::User)
}

/// Volta a conversa para antes do pedido `at`: corta dali em diante, recomeça a sessão, guarda o histórico que fica
/// para a próxima mensagem e registra uma nota. Devolve `None` se a mensagem não pode ser editada.
pub fn rewind(thread: &mut Thread, at: usize, now: &str) -> Option<Rewind> {
    if !can_edit(thread, at, thread.running()) {
        return None;
    }
    let checkpoint = thread.messages[at + 1..]
        .iter()
        .find(|m| m.role == Role::Agent && !m.checkpoint.is_empty())
        .map(|m| m.checkpoint.clone());
    let removed = thread.messages.len() - at;
    thread.messages.truncate(at);
    thread.session = None;
    thread.sessions.clear();
    thread.queue.clear();
    thread.adds = 0;
    thread.dels = 0;
    let label = thread.target.label().to_owned();
    thread.notice_next = if thread.messages.iter().any(|m| m.role != Role::Note) {
        crate::handoff::build(thread, &label, &label, crate::handoff::BUDGET)
    } else {
        String::new()
    };
    thread.messages.push(Message {
        role: Role::Note,
        text: format!("Pedido editado: a conversa voltou para antes da mensagem {}.", at + 1),
        ok: Some(true),
        at: now.to_owned(),
        ..Default::default()
    });
    Some(Rewind { checkpoint, removed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversa() -> Thread {
        let raw = serde_json::json!({
            "id": "t", "title": "x", "project": "p", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "session": "s1",
            "messages": [
                {"role": "user", "text": "primeiro", "ok": true},
                {"role": "agent", "text": "resposta 1", "ok": true, "checkpoint": "c1"},
                {"role": "user", "text": "segundo", "ok": true},
                {"role": "agent", "text": "resposta 2", "ok": true, "checkpoint": "c2"},
            ],
        });
        serde_json::from_value(raw).unwrap()
    }

    #[test]
    fn editar_o_segundo_pedido_volta_a_conversa_e_os_arquivos() {
        let mut t = conversa();
        let r = rewind(&mut t, 2, "agora").unwrap();
        assert_eq!(r, Rewind { checkpoint: Some("c2".into()), removed: 2 });
        assert_eq!(t.messages.len(), 3);
        assert_eq!(t.messages[2].role, Role::Note);
        assert!(t.session.is_none(), "a sessão recomeça");
        assert!(t.notice_next.contains("resposta 1"), "o histórico até ali vai na próxima mensagem");
        assert!(!t.notice_next.contains("resposta 2"));
    }

    #[test]
    fn editar_o_primeiro_pedido_recomeca_do_zero() {
        let mut t = conversa();
        let r = rewind(&mut t, 0, "agora").unwrap();
        assert_eq!(r.checkpoint.as_deref(), Some("c1"));
        assert!(t.notice_next.is_empty());
        assert_eq!(t.messages.len(), 1);
    }

    #[test]
    fn so_edita_pedido_do_usuario() {
        let mut t = conversa();
        assert!(rewind(&mut t, 1, "agora").is_none());
        assert!(rewind(&mut t, 9, "agora").is_none());
        assert_eq!(t.messages.len(), 4);
    }
}
