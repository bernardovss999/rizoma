// Despacho do compositor com turno rodando, comandos de barra locais, progresso do uso e preparo do workspace.
use crate::contratos::despacho_compositor::*;
use crate::contratos::progresso_uso::*;

// Porte de packages/client-runtime/src/state/composerDispatch.test.ts.
#[test]
fn modo_de_despacho() {
    use ModoDespacho::*;
    assert_eq!(resolve_composer_dispatch_mode(false, true, Some(Queue), true), Auto);
    assert_eq!(resolve_composer_dispatch_mode(true, false, None, true), Steer);
    assert_eq!(resolve_composer_dispatch_mode(true, true, None, true), Queue);
    assert_eq!(resolve_composer_dispatch_mode(true, true, Some(Queue), true), Steer);
    assert_eq!(resolve_composer_dispatch_mode(true, false, Some(Restart), true), Restart);
    assert_eq!(resolve_composer_dispatch_mode(true, true, Some(Restart), true), Queue);
    assert_eq!(resolve_composer_dispatch_mode(true, false, Some(Steer), false), Queue, "/compact explícito só enfileira");
    assert_eq!(alternate_composer_dispatch_action(None), Queue);
    assert_eq!(alternate_composer_dispatch_action(Some(Queue)), Steer);
}

#[test]
fn compactacao_bloqueia_conducao() {
    let msgs = [MensagemDoTurno { id: "m1", texto: " /compact agora", anexos: 0 }, MensagemDoTurno { id: "m2", texto: "/compactar", anexos: 0 }];
    assert!(compaction_blocks_steering(true, false, true, None, &msgs));
    assert!(!compaction_blocks_steering(false, false, false, None, &msgs));
    assert!(compaction_blocks_steering(false, true, false, None, &msgs));
    assert!(!compaction_blocks_steering(false, true, true, None, &msgs));
    assert!(compaction_blocks_steering(false, true, true, Some("m1"), &msgs));
    assert!(!compaction_blocks_steering(false, true, true, Some("m2"), &msgs));
    let com_anexo = [MensagemDoTurno { id: "m1", texto: "/compact", anexos: 1 }];
    assert!(!compaction_blocks_steering(false, true, true, Some("m1"), &com_anexo));
}

#[test]
fn comandos_de_barra_locais() {
    assert!(is_clear_composer_command("  /CLEAR  "));
    assert!(!is_clear_composer_command("/clear tudo"));
    assert_eq!(parse_side_chat_command("/side  ver isso "), Some("ver isso".into()));
    assert_eq!(parse_side_chat_command("/BTW"), Some(String::new()));
    assert_eq!(parse_side_chat_command("/sidebar"), None);
    assert!(is_usage_limits_command(" /Usage-Limits "));
    assert_eq!(parse_codex_feedback_command("/feedback"), Some(None));
    assert_eq!(parse_codex_feedback_command("/feedback lento demais"), Some(Some("lento demais".into())));
    assert_eq!(parse_codex_feedback_command("/feedbacks"), None);
    assert_eq!(replace_text_range("abc", 1, 2, "XY"), ("aXYc".into(), 3));
    let base = RascunhoLocal { texto: "/side oi", so_texto: false, conversa_lateral: true, limites_de_uso: false, feedback_codex: false, sessao_nova: false };
    assert!(composer_runs_draft_locally(&base));
    assert!(!composer_runs_draft_locally(&RascunhoLocal { texto: "/usage-limits", limites_de_uso: true, ..base }));
    assert!(composer_runs_draft_locally(&RascunhoLocal { texto: "/usage-limits", limites_de_uso: true, so_texto: true, ..base }));
    assert!(composer_runs_draft_locally(&RascunhoLocal { texto: "/clear", sessao_nova: true, so_texto: true, ..base }));
    assert!(!composer_runs_draft_locally(&RascunhoLocal { texto: "/clear", so_texto: true, ..base }));
}

fn amb(rotulo: &str, conectado: bool, pendente: bool, fontes: Option<Vec<(&str, bool)>>) -> AmbienteUso {
    AmbienteUso {
        rotulo: rotulo.into(),
        conectado,
        pendente,
        erro: None,
        fontes: fontes.map(|v| v.into_iter().map(|(p, a)| FonteUso { provedor: p.into(), atualizando: a }).collect()),
    }
}

// Porte de packages/client-runtime/src/state/usageProgress.test.ts.
#[test]
fn progresso_do_uso() {
    let nome = |p: &str| p.to_uppercase();
    assert_eq!(usage_environment_progress(&amb("A", false, false, None), false), FaseUso::Inactive);
    assert_eq!(usage_environment_progress(&amb("A", true, false, None), false), FaseUso::Loading);
    assert_eq!(usage_environment_progress(&amb("A", true, false, Some(vec![])), true), FaseUso::Stale);
    assert_eq!(usage_environment_progress(&amb("A", true, false, Some(vec![])), false), FaseUso::Ready);
    let parcial = amb("A", true, true, Some(vec![("codex", true), ("claude", false), ("codex", true)]));
    assert_eq!(usage_environment_progress(&parcial, false), FaseUso::Partway(vec!["codex".into()]));
    assert_eq!(usage_progress(&[parcial.clone()], false, nome), ProgressoUso { esmaecido: false, rotulo: Some("Atualizando CODEX…".into()) });
    assert_eq!(usage_progress(&[amb("A", true, false, None)], false, nome).rotulo.as_deref(), Some("Atualizando…"));
    let dois = [amb("Casa", true, false, None), amb("PC", true, false, Some(vec![]))];
    assert_eq!(usage_progress(&dois, false, nome).rotulo.as_deref(), Some("Atualizando Casa…"));
    let tres = [amb("A", true, false, None), amb("B", true, false, None)];
    assert_eq!(usage_progress(&tres, false, nome).rotulo.as_deref(), Some("Atualizando 2 ambientes…"));
    let velho = [amb("A", true, true, Some(vec![]))];
    assert!(usage_progress(&velho, false, nome).esmaecido);
    let pronto = [amb("A", true, false, Some(vec![]))];
    assert_eq!(usage_progress(&pronto, false, nome), ProgressoUso { esmaecido: false, rotulo: None });
    let c = usage_loading_state(&[parcial, amb("B", true, false, Some(vec![]))], false);
    assert!(c.parcial && !c.todos && c.provedores.contains("codex"));
    assert_eq!(updating_providers_label(&["a".into(), "b".into()], |p| p.into()), "Atualizando 2 provedores…");
}

// Porte de packages/client-runtime/src/state/turnItemPresentation.test.ts.
#[test]
fn preparo_do_workspace_na_linha_do_tempo() {
    let cmd = ItemTurno::Comando { entrada: "Preparing workspace".into() };
    let cancel = ItemTurno::Erro { status: "cancelled".into(), codigo: WORKSPACE_PREPARATION_FAILURE_CODE.into(), rodada: None };
    assert!(turn_item_is_workspace_preparation(&cmd));
    assert!(turn_item_is_workspace_preparation(&cancel));
    assert!(!turn_item_is_workspace_preparation(&ItemTurno::Comando { entrada: "ls".into() }));
    let itens = [
        ItemTurno::Erro { status: "failed".into(), codigo: WORKSPACE_PREPARATION_FAILURE_CODE.into(), rodada: Some("r1".into()) },
        ItemTurno::Erro { status: "failed".into(), codigo: WORKSPACE_PREPARATION_FAILURE_CODE.into(), rodada: Some("r2".into()) },
        ItemTurno::Erro { status: "failed".into(), codigo: "outro".into(), rodada: Some("r3".into()) },
    ];
    let rodadas = [
        RodadaPreparo { id: "r1", status: "failed", com_preparo: true },
        RodadaPreparo { id: "r2", status: "failed", com_preparo: false },
        RodadaPreparo { id: "r3", status: "failed", com_preparo: true },
    ];
    let ids = workspace_preparation_retry_run_ids(&rodadas, &itens);
    assert_eq!(ids.into_iter().collect::<Vec<_>>(), vec!["r1".to_string()]);
    assert!(workspace_preparation_retry_run_ids(&[], &itens).is_empty());
}
