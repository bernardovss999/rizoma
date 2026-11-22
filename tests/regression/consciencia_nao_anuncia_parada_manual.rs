// A consciência do agente não anuncia um turno parado à mão e some quando o trabalho assentado termina.
use crate::contratos::consciencia_agente::{project_thread_awareness, turn_item_can_change_user_wait, BackgroundTask, SubagentRequest, ThreadAwarenessInput};

fn thread(status: &str) -> ThreadAwarenessInput {
    ThreadAwarenessInput {
        id: "thread-2".into(),
        title: "Integrate orchestration".into(),
        model: "gpt-5.4".into(),
        status: status.into(),
        activity_status: None,
        relationship: None,
        side_chat: false,
        creation_source: None,
        pending_kind: None,
        pending_user_only: false,
        settled: false,
        stop_requested: false,
        background_wake: false,
        tasks: Vec::new(),
        updated_at: "2026-05-22T12:00:00.000Z".into(),
        subagent: None,
    }
}

fn phase(thread: &ThreadAwarenessInput) -> Option<String> {
    project_thread_awareness("env-1", "t3code", thread).map(|state| state.phase)
}

#[test]
fn fases_do_t3() {
    assert!(turn_item_can_change_user_wait("secret_request"));
    assert!(!turn_item_can_change_user_wait("command"));
    let done = thread("completed");
    assert_eq!(phase(&done).as_deref(), Some("completed"));
    let mut stopped = done.clone();
    stopped.stop_requested = true;
    assert_eq!(phase(&stopped), None);

    let mut wake = thread("completed");
    wake.background_wake = true;
    wake.tasks = vec![BackgroundTask { task_id: "watch".into(), kind: "monitor".into(), awaited: false }];
    assert_eq!(phase(&wake).as_deref(), Some("running"));
    wake.tasks.clear();
    assert_eq!(phase(&wake).as_deref(), Some("completed"));
    wake.tasks = vec![
        BackgroundTask { task_id: "build".into(), kind: "command".into(), awaited: false },
        BackgroundTask { task_id: "watch".into(), kind: "monitor".into(), awaited: false },
    ];
    assert_eq!(phase(&wake).as_deref(), Some("running"));
    wake.tasks = vec![BackgroundTask { task_id: "build".into(), kind: "command".into(), awaited: false }];
    assert_eq!(phase(&wake).as_deref(), Some("completed"));
    wake.background_wake = false;
    wake.tasks = vec![BackgroundTask { task_id: "watch".into(), kind: "monitor".into(), awaited: false }];
    assert_eq!(phase(&wake).as_deref(), Some("completed"));

    let mut child = thread("running");
    child.relationship = Some("subagent".into());
    assert_eq!(phase(&child), None);
    child.status = "completed".into();
    assert_eq!(phase(&child), None);
    let mut side = thread("running");
    side.relationship = Some("fork".into());
    side.side_chat = true;
    assert_eq!(phase(&side), None);

    let mut older = thread("cancelled");
    older.activity_status = Some("running".into());
    let state = project_thread_awareness("env-1", "t3code", &older).unwrap();
    assert_eq!(state.phase, "running");
    assert_eq!(state.headline, "Agent is working");
    assert_eq!(state.deep_link, "/threads/env-1/thread-2");
    assert_eq!(state.detail, None);

    let mut settled = thread("completed");
    settled.settled = true;
    settled.background_wake = true;
    settled.tasks = vec![BackgroundTask { task_id: "watch".into(), kind: "monitor".into(), awaited: false }];
    assert_eq!(phase(&settled), None);
    settled.status = "failed".into();
    settled.background_wake = false;
    assert_eq!(phase(&settled), None);

    for status in ["starting", "running", "waiting"] {
        let mut live = thread(status);
        live.settled = true;
        let expected = if status == "starting" { "starting" } else { "running" };
        assert_eq!(phase(&live).as_deref(), Some(expected));
    }

    let mut asking = thread("completed");
    asking.settled = true;
    asking.pending_kind = Some("user_input".into());
    assert_eq!(phase(&asking).as_deref(), Some("waiting_for_input"));
    asking.pending_kind = Some("command".into());
    assert_eq!(phase(&asking).as_deref(), Some("waiting_for_approval"));

    let mut held = thread("completed");
    held.settled = true;
    held.tasks = vec![BackgroundTask { task_id: "watch".into(), kind: "monitor".into(), awaited: true }];
    assert_eq!(phase(&held).as_deref(), Some("running"));

    let mut command = thread("completed");
    command.tasks = vec![BackgroundTask { task_id: "dev".into(), kind: "command".into(), awaited: false }];
    assert_eq!(phase(&command).as_deref(), Some("completed"));
    command.tasks[0].kind = "monitor".into();
    assert_eq!(phase(&command).as_deref(), Some("completed"));
    command.tasks = vec![BackgroundTask { task_id: "tests".into(), kind: "command".into(), awaited: true }];
    assert_eq!(phase(&command).as_deref(), Some("running"));
    command.tasks = vec![
        BackgroundTask { task_id: "dev".into(), kind: "command".into(), awaited: false },
        BackgroundTask { task_id: "review".into(), kind: "subagent".into(), awaited: false },
    ];
    assert_eq!(phase(&command).as_deref(), Some("running"));

    let mut async_question = thread("running");
    async_question.pending_kind = Some("user_input".into());
    let state = project_thread_awareness("env-1", "t3code", &async_question).unwrap();
    assert_eq!(state.phase, "waiting_for_input");
    assert_eq!(state.headline, "Waiting for input");

    let mut refresh = thread("running");
    refresh.pending_kind = Some("auth_refresh".into());
    let state = project_thread_awareness("env-1", "t3code", &refresh).unwrap();
    assert_eq!(state.phase, "running");
    assert_eq!(state.headline, "Agent is working");

    let mut child_wait = thread("completed");
    child_wait.subagent = Some(SubagentRequest { updated_at: "2026-05-22T12:05:00.000Z".into(), waits_for_input: true });
    let state = project_thread_awareness("env-1", "t3code", &child_wait).unwrap();
    assert_eq!(state.phase, "waiting_for_input");
    assert_eq!(state.updated_at, "2026-05-22T12:05:00.000Z");
    assert_eq!(state.detail, None);
    let finished = project_thread_awareness("env-1", "t3code", &thread("completed")).unwrap();
    assert_eq!(finished.detail.as_deref(), Some("Review the completed task."));
    assert_eq!(finished.model_title, "gpt-5.4");
}
