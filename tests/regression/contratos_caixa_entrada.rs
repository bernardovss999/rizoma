// Caixa de entrada: conversa que para segura o lugar 2 s, pedido de atenção sai na hora, corrida antiga sai na hora, ordem por retorno e por envio (porte do threadInbox.test.ts).
use crate::contratos::caixa_entrada::*;

fn th(id: &str, working: bool) -> InboxThread {
    InboxThread {
        id: id.into(),
        environment_id: "environment-1".into(),
        created_at: "2026-06-01T00:00:00.000Z".into(),
        interaction_mode: "default".into(),
        runtime: working.then(|| Runtime { status: "running".into(), active_run_id: None, last_error: None }),
        ..Default::default()
    }
}

#[test]
fn carimba_quando_para_mas_nunca_na_primeira_observacao() {
    let mut r = RastreadorRetorno::new();
    let primeira = r.observe(Some(&[th("a", true), th("b", false)]), 10_000);
    assert_eq!(primeira.returned_at(&th("a", true)), None);
    let segurada = r.observe(Some(&[th("a", false), th("b", false)]), 10_000);
    let segunda = r.observe(Some(&[th("a", false), th("b", false)]), 12_000);
    assert!(segunda.returned_at(&th("a", false)).is_some());
    assert_eq!(segunda.returned_at(&th("b", false)), None);
    assert_eq!(r.returned_at(&th("a", false)), segunda.returned_at(&th("a", false)));
    assert!(segurada.is_working(&th("a", false)));
    assert_eq!(segurada.returned_at(&th("a", false)), None);
}

#[test]
fn segura_so_o_lugar_e_vence_sem_outro_evento() {
    let mut r = RastreadorRetorno::new();
    r.observe(Some(&[th("a", true)]), 10_000);
    r.observe(Some(&[th("a", false)]), 10_000);
    assert!(!is_thread_working(&th("a", false)));
    assert!(r.is_working(&th("a", false)));
    assert_eq!(r.proximo_prazo(), Some(12_000));
    r.observe(Some(&[th("a", false)]), 11_999);
    assert!(r.is_working(&th("a", false)));
    assert!(r.tick(12_000));
    assert!(!r.is_working(&th("a", false)));
    assert_eq!(r.returned_at(&th("a", false)), Some(12_000));
    assert_eq!(r.versao(), 1);
}

#[test]
fn corrida_que_terminou_ha_muito_sai_na_hora() {
    let mut r = RastreadorRetorno::new();
    let terminada = InboxThread { latest_run: Some(Run { run_id: "x".into(), status: "completed".into(), requested_at: Some("1970-01-01T00:00:02.000Z".into()), completed_at: Some("1970-01-01T00:00:09.000Z".into()) }), ..th("a", false) };
    r.observe(Some(&[th("a", true)]), 10_000);
    r.observe(Some(&[terminada.clone()]), 200_000);
    assert!(!r.is_working(&terminada));
    assert_eq!(r.returned_at(&terminada), Some(200_000));
}

#[test]
fn retomar_cancela_o_retorno_e_ganha_prazo_novo() {
    let mut r = RastreadorRetorno::new();
    r.observe(Some(&[th("a", false)]), 10_000);
    r.observe(Some(&[th("a", true)]), 10_000);
    r.observe(Some(&[th("a", false)]), 10_000);
    r.observe(Some(&[th("a", true)]), 11_500);
    r.tick(12_500);
    assert_eq!(r.returned_at(&th("a", true)), None);
    r.observe(Some(&[th("a", false)]), 12_500);
    r.tick(14_499);
    assert!(r.is_working(&th("a", false)));
    r.tick(14_500);
    assert_eq!(r.returned_at(&th("a", false)), Some(14_500));
}

#[test]
fn pedido_de_atencao_ou_fora_da_lista_sai_sem_prazo() {
    let variantes: Vec<InboxThread> = vec![
        InboxThread { has_pending_approvals: true, ..th("a", false) },
        InboxThread { has_pending_user_input: true, ..th("a", false) },
        InboxThread { pending_subagent_request: Some("approval".into()), ..th("a", false) },
        InboxThread { pending_guest_message_count: 1, ..th("a", false) },
        InboxThread { interaction_mode: "plan".into(), has_actionable_proposed_plan: true, ..th("a", false) },
        InboxThread { runtime: Some(Runtime { status: "failed".into(), active_run_id: None, last_error: Some("failed".into()) }), ..th("a", false) },
        InboxThread { pinned_at: Some("2026-06-01T00:00:01Z".into()), ..th("a", false) },
        InboxThread { settled_override: Some("settled".into()), ..th("a", false) },
        InboxThread { snoozed_until: Some("2026-06-02T00:00:00Z".into()), ..th("a", false) },
    ];
    for v in variantes {
        let mut r = RastreadorRetorno::new();
        r.observe(Some(&[th("a", true)]), 1_780_000_000_000);
        r.observe(Some(&[v.clone()]), 1_780_000_000_000);
        assert!(!r.is_working(&v), "{v:?}");
    }
}

#[test]
fn remover_e_desligar_esquece_e_ordens() {
    let mut r = RastreadorRetorno::new();
    r.observe(Some(&[th("a", true)]), 10_000);
    r.observe(Some(&[th("a", false)]), 10_000);
    r.observe(Some(&[]), 10_500);
    assert_eq!(r.proximo_prazo(), None);
    let off = r.observe(None, 10_600);
    assert!(off.is_working(&th("b", true)));
    let mut a = th("a", false);
    a.created_at = "2026-06-01T00:00:00Z".into();
    let mut b = th("b", false);
    b.created_at = "2026-06-01T00:00:00Z".into();
    let ret = |t: &InboxThread| if t.id == "a" { Some(1_780_000_000_000) } else { None };
    assert_eq!(sort_inbox_threads_by_return(&[b.clone(), a.clone()], ret).iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
    let enviada = InboxThread { latest_user_authored_message_at: Some(Some("2026-06-03T00:00:00Z".into())), latest_run: Some(Run { requested_at: Some("2026-06-09T00:00:00Z".into()), ..Default::default() }), ..th("x", false) };
    let corrida = InboxThread { latest_run: Some(Run { requested_at: Some("2026-06-05T00:00:00Z".into()), ..Default::default() }), ..th("y", false) };
    assert_eq!(sort_working_threads_by_send(&[enviada, corrida]).iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["y", "x"]);
    let lancando = as_launching_thread(&th("z", false));
    assert_eq!(lancando.runtime.unwrap().status, "preparing");
    assert!(is_thread_working(&InboxThread { runtime: Some(Runtime { status: "idle".into(), ..Default::default() }), ..th("w", false) }));
}
