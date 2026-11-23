// Estado da ação de controle de versão: começar, fase e hook com última saída, ação mais nova ignora progresso antigo, eventos de outro alvo descartados, consumo até o evento terminal e textos em pt-BR (porte de vcsAction.test.ts).
use crate::contratos::acao_vcs::*;
use serde_json::json;

fn ev(id: &str, kind: EventKind) -> ProgressEvent {
    ProgressEvent { action_id: id.into(), cwd: "/repo".into(), action: "commit_push".into(), kind }
}

#[test]
fn chave_do_alvo_malformada_guarda_so_o_tamanho() {
    assert_eq!(parse_vcs_action_target_key(r#"["env-1","/repo"]"#), Ok(("env-1".into(), "/repo".into())));
    assert_eq!(parse_vcs_action_target_key("{oops"), Err(5));
    assert_eq!(parse_vcs_action_target_key(r#"["","/repo"]"#).is_err(), true);
    assert_eq!(vcs_action_target_key(Some("env-1"), Some("/repo")).as_deref(), Some(r#"["env-1","/repo"]"#));
    assert_eq!(vcs_action_target_key(None, Some("/repo")), None);
}

#[test]
fn fase_e_hook_aparecem_no_estado() {
    let s = begin_vcs_action_state("run_change_request", RUN_ACTION_LABEL, Some("a1"), 1000);
    assert!(s.is_running);
    assert_eq!(s.phase_started_at_ms, Some(1000));
    assert_eq!(vcs_action_label_text(&s, &resolver_pt_br).as_deref(), Some("Executando a ação de controle de versão"));
    let s = apply_vcs_action_progress_event(&s, &ev("a1", EventKind::PhaseStarted { label: "Committing".into() }), 2000);
    assert_eq!(s.current_label.as_deref(), Some("Committing"));
    assert_eq!(s.phase_started_at_ms, Some(2000));
    let s = apply_vcs_action_progress_event(&s, &ev("a1", EventKind::HookStarted { hook_name: "pre-commit".into() }), 3000);
    assert_eq!(s.current_label.as_deref(), Some("Running pre-commit..."));
    assert_eq!(vcs_action_label_text(&s, &resolver_pt_br).as_deref(), Some("Executando pre-commit..."));
    assert_eq!(s.hook_started_at_ms, Some(3000));
    let s = apply_vcs_action_progress_event(&s, &ev("a1", EventKind::HookOutput { text: "lint ok".into() }), 3500);
    assert_eq!(s.last_output_line.as_deref(), Some("lint ok"));
    let s = apply_vcs_action_progress_event(&s, &ev("a1", EventKind::HookFinished), 4000);
    assert_eq!(s.current_label.as_deref(), Some("Committing"));
    assert_eq!(s.hook_name, None);
    assert_eq!(s.last_output_line, None);
    // Rótulo do servidor fica como veio.
    assert_eq!(vcs_action_label_text(&s, &resolver_pt_br).as_deref(), Some("Committing"));
    let s = apply_vcs_action_progress_event(&s, &ev("a1", EventKind::ActionFailed { phase: Some("push".into()), message: "rejected".into() }), 5000);
    assert_eq!(s.error.as_deref(), Some("rejected"));
    assert_eq!(s.operation.as_deref(), Some("run_change_request"));
}

#[test]
fn progresso_de_acao_antiga_e_ignorado() {
    let s = begin_vcs_action_state("pull", "Pulling", Some("novo"), 0);
    let depois = apply_vcs_action_progress_event(&s, &ev("velho", EventKind::PhaseStarted { label: "x".into() }), 10);
    assert_eq!(depois, s);
    let local = begin_vcs_action_state("pull", "Pulling", None, 0);
    assert!(local.action_id.unwrap().starts_with("local-vcs-action:"));
}

#[test]
fn normaliza_so_o_alvo_certo_e_consome_ate_o_fim() {
    let transport = create_vcs_action_transport_id("env-1", "/repo", "a1");
    assert_eq!(transport, r#"17:["env-1","/repo"]a1"#);
    let ok = ProgressEvent { action_id: transport.clone(), ..ev("x", EventKind::ActionStarted) };
    assert_eq!(normalize_vcs_action_progress_event("/repo", &transport, "a1", &ok).unwrap().action_id, "a1");
    assert_eq!(normalize_vcs_action_progress_event("/outro", &transport, "a1", &ok), None);
    assert_eq!(normalize_vcs_action_progress_event("/repo", "outro", "a1", &ok), None);
    let fluxo = vec![
        ok.clone(),
        ProgressEvent { action_id: "alheio".into(), ..ev("x", EventKind::ActionFailed { phase: None, message: "não é meu".into() }) },
        ProgressEvent { action_id: transport.clone(), ..ev("x", EventKind::ActionFinished { result: json!({"status": "pushed"}) }) },
    ];
    let mut vistos = 0;
    assert_eq!(consume_vcs_action_progress(fluxo, "/repo", &transport, "a1", |_| vistos += 1), FimDaAcao::Concluida(json!({"status": "pushed"})));
    assert_eq!(vistos, 2);
    let falha = vec![ProgressEvent { action_id: transport.clone(), ..ev("x", EventKind::ActionFailed { phase: Some("push".into()), message: "rejeitado".into() }) }];
    assert_eq!(consume_vcs_action_progress(falha, "/repo", &transport, "a1", |_| {}), FimDaAcao::FalhaRemota { phase: Some("push".into()), remote_message_length: 9 });
    assert_eq!(consume_vcs_action_progress(vec![ok], "/repo", &transport, "a1", |_| {}), FimDaAcao::SemEventoTerminal);
}

#[test]
fn falha_local_e_texto_do_erro() {
    let s = fail_vcs_action_state("pull", "a1", None);
    assert!(!s.is_running);
    assert_eq!(vcs_action_error_text(&s, &resolver_pt_br).as_deref(), Some("A ação de controle de versão falhou."));
    let s = fail_vcs_action_state("pull", "a1", Some("timeout"));
    assert_eq!(vcs_action_error_text(&s, &resolver_pt_br).as_deref(), Some("timeout"));
    assert_eq!(VCS_ACTION_OPERATIONS.len(), 9);
}
