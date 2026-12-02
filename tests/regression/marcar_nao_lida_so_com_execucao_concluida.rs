// "Marcar como não lida" some enquanto roda e antes de qualquer execução concluída (T3 #41365).
use crate::threads::{Message, Role, Target, Thread};

#[test]
fn barra_lateral_so_oferece_com_resposta_concluida() {
    let mut t = nova();
    t.messages.push(Message { role: Role::User, ..Default::default() });
    assert!(!crate::desktop::barra_logica::pode_marcar_nao_lida(&t, false));
    t.messages.push(Message { role: Role::Agent, ok: Some(true), ..Default::default() });
    assert!(crate::desktop::barra_logica::pode_marcar_nao_lida(&t, false));
    assert!(!crate::desktop::barra_logica::pode_marcar_nao_lida(&t, true));
}

fn nova() -> Thread {
        Thread {
            id: "t".into(),
            title: "t".into(),
            project: "p".into(),
            target: Target::Cli { label: "Claude Code".into() },
            cwd: String::new(),
            edit: false,
            access: String::new(),
            mode: String::new(),
            session: None,
            created: "2026-11-23T00:00:00Z".into(),
            updated: "2026-11-23T00:00:00Z".into(),
            messages: Vec::new(),
            adds: 0,
            dels: 0,
            effort: String::new(),
            plan: false,
            model: String::new(),
            account: String::new(),
            notice_next: String::new(),
            queue: Vec::new(),
            verify_command: Vec::new(),
            worktree_from: String::new(),
            mcp: false,
            titled: false,
            watch_pr: String::new(),
            watch_fix: false,
            watch_seen: Vec::new(),
            pinned: false,
            archived: false,
            settled: false,
            snoozed_until: 0,
            marked_unread: false,
            forked_from: String::new(),
            group: String::new(),
            participants: Vec::new(),
            sessions: Default::default(),
            import_metadata: None,
        }
}
