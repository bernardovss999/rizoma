// Janela de contexto: último uso do provedor ativo, fork herdando uso, retrato pós-compactação, oferta de compactar ao voltar e compactar antes de enviar (porte de contextWindow.test.ts e da lógica de contextWindow.ts).
use crate::contratos::janela_contexto::*;
use serde_json::{json, Value};

const LAST: &str = "2026-10-30T14:23:02.000Z";
const RETURNED: &str = "2026-10-30T23:03:21.000Z";

fn projection(used: f64, earlier_only: bool, extra: impl FnOnce(&mut Value)) -> Value {
    let mut p = json!({
        "thread": {"id": "t", "modelSelection": {"instanceId": "claudeAgent"}, "activeProviderThreadId": "pt-current"},
        "providerThreads": [{"id": "pt-earlier", "contextUsage": null, "updatedAt": LAST}, {"id": "pt-current", "contextUsage": null, "updatedAt": LAST}],
        "providerTurns": [{"providerThreadId": if earlier_only { "pt-earlier" } else { "pt-current" }, "tokenUsage": {"usedTokens": used, "updatedAt": LAST}}],
        "runs": [{"id": "run-1", "status": "completed", "startedAt": "2026-10-30T14:20:00.000Z"}],
        "runtimeRequests": [],
        "contextTransfers": []
    });
    extra(&mut p);
    p
}

fn items(text: &str) -> Vec<Value> {
    vec![json!({"type": "user_message", "runId": "run-1", "text": text, "attachments": []})]
}

struct Caso<'a> {
    p: Value,
    items: Vec<Value>,
    driver: Option<&'a str>,
    slash: Vec<&'a str>,
    idle: &'a str,
    handoff: bool,
    text: &'a str,
    idle_thread: bool,
    now: &'a str,
    selection: &'a str,
}

fn base<'a>() -> Caso<'a> {
    Caso { p: projection(293_611.0, false, |_| {}), items: items("Fix the build"), driver: Some("claudeAgent"), slash: vec!["compact"], idle: "onReturn", handoff: false, text: "continue", idle_thread: true, now: RETURNED, selection: "claudeAgent" }
}

fn run(c: &Caso) -> Option<f64> {
    compact_before_send_tokens(&EnvioOcioso {
        projection: &c.p,
        visible_turn_items: &c.items,
        selection_instance_id: c.selection,
        provider_driver: c.driver,
        provider_slash_commands: &c.slash,
        idle_compaction: c.idle,
        pending_handoff: c.handoff,
        text: c.text,
        thread_idle: c.idle_thread,
        now: c.now,
    })
}

#[test]
fn compacta_antes_de_enviar_numa_conversa_parada_do_claude() {
    assert_eq!(run(&base()), Some(293_611.0));
    let mut c = base();
    c.items = vec![json!({"type": "assistant_message", "text": "Build fixed"})];
    assert_eq!(run(&c), Some(293_611.0), "prompt fora da janela carregada");
    let mut c = base();
    c.idle = "beforeCacheExpires";
    assert_eq!(run(&c), Some(293_611.0));
    let mut c = base();
    c.p = projection(293_611.0, false, |p| p["providerTurns"][0]["tokenUsage"]["promptCacheTtlMs"] = json!(300_000));
    c.now = "2026-10-30T14:30:00.000Z";
    assert_eq!(run(&c), Some(293_611.0), "TTL informado menor que o padrão");
    let mut c = base();
    c.selection = "claude_work";
    assert_eq!(run(&c), Some(293_611.0), "outra instância que continua a conversa");
}

#[test]
fn nao_compacta_quando_nao_deve() {
    let casos: Vec<(&str, Box<dyn Fn(&mut Caso)>)> = vec![
        ("dentro do TTL padrão", Box::new(|c| c.now = "2026-10-30T15:23:02.000Z")),
        ("abaixo de 200K", Box::new(|c| c.p = projection(150_000.0, false, |_| {}))),
        ("compactação ociosa desligada", Box::new(|c| c.idle = "off")),
        ("Codex", Box::new(|c| c.driver = Some("codex"))),
        ("só a conversa anterior informou uso", Box::new(|c| c.p = projection(293_611.0, true, |_| {}))),
        ("provedor sem /compact", Box::new(|c| c.slash = vec![])),
        ("passagem pendente", Box::new(|c| c.handoff = true)),
        ("Don't ask again", Box::new(|c| c.p = projection(293_611.0, false, |p| p["runtimeRequests"] = json!([{"kind": "user_input", "status": "resolved", "answers": {"This session is 1h 30m old and uses 250,000 tokens. Compact it before continuing?": "Don't ask again"}}])))),
        ("fila segurada", Box::new(|c| c.p = projection(293_611.0, false, |p| p["runs"].as_array_mut().unwrap().push(json!({"id": "q", "status": "queued", "queueHeld": true, "startedAt": null}))))),
        ("pedido esperando resposta", Box::new(|c| c.p = projection(293_611.0, false, |p| p["runtimeRequests"] = json!([{"kind": "approval", "status": "pending"}])))),
        ("conversa trabalhando", Box::new(|c| c.idle_thread = false)),
        ("só /compact na conversa", Box::new(|c| {
            c.items = items("/compact");
        })),
        ("/compact digitado", Box::new(|c| c.text = "/compact keep the plan")),
        ("sem provedor", Box::new(|c| c.driver = None)),
    ];
    for (nome, muda) in casos {
        let mut c = base();
        muda(&mut c);
        assert_eq!(run(&c), None, "{nome}");
    }
}

#[test]
fn comando_compact_digitado() {
    assert!(is_compact_command("/compact"));
    assert!(is_compact_command("/COMPACT keep"));
    assert!(!is_compact_command("/compactar"));
    assert!(!is_compact_command(" /compact"));
}

#[test]
fn ultimo_uso_e_fork_que_herda() {
    let turns = vec![
        json!({"providerThreadId": "a", "tokenUsage": {"usedTokens": 1, "updatedAt": "2026-01-01T00:00:02.000Z"}}),
        json!({"providerThreadId": "b", "tokenUsage": {"usedTokens": 2, "updatedAt": "2026-01-01T00:00:03.000Z"}}),
        json!({"providerThreadId": "a", "tokenUsage": {"usedTokens": 3, "updatedAt": "2026-01-01T00:00:02.000Z"}}),
    ];
    assert_eq!(latest_provider_turn_token_usage(&turns, None, None).unwrap()["usedTokens"], 2);
    // Empate vai para o posterior.
    assert_eq!(latest_provider_turn_token_usage(&turns, None, Some(&json!({"id": "a"}))).unwrap()["usedTokens"], 3);
    let p = json!({
        "thread": {"id": "child", "modelSelection": {"instanceId": "claudeAgent"}, "forkedFrom": {"type": "run", "threadId": "src", "runId": "r1"}},
        "contextTransfers": [{"type": "fork", "targetThreadId": "child", "sourceThreadId": "src", "sourcePoint": {"runId": "r1"}, "sourceProviderInstanceId": "claudeAgent", "status": "pending", "sourceTokenUsage": {"usedTokens": 9, "updatedAt": LAST}}]
    });
    assert_eq!(latest_provider_turn_token_usage(&[], Some(&p), None).unwrap()["usedTokens"], 9);
    assert_eq!(latest_provider_turn_token_usage(&[], Some(&p), Some(&json!({"id": "x", "contextUsage": {"usedTokens": 1}}))), None);
}

#[test]
fn retrato_da_janela() {
    let live = json!({"usedTokens": 50_000, "maxTokens": 200_000, "updatedAt": "2026-01-01T00:00:00.000Z", "inputTokens": 10});
    let snap = derive_latest_context_window_snapshot(&[], Some(&live), None).unwrap();
    assert_eq!(snap.used_percentage, Some(25.0));
    assert_eq!(snap.remaining_tokens, Some(150_000.0));
    assert_eq!(snap.remaining_percentage, Some(75.0));
    assert_eq!(snap.input_tokens, Some(10.0));
    // Compactação concluída depois do uso: o retrato é o da compactação.
    let comp = json!({"type": "compaction", "status": "completed", "afterTokenCount": 20_000, "beforeTokenCount": 180_000, "completedAt": "2026-01-01T00:01:00.000Z"});
    let snap = derive_latest_context_window_snapshot(&[comp.clone()], Some(&live), None).unwrap();
    assert_eq!(snap.used_tokens, 20_000.0);
    assert_eq!(snap.max_tokens, Some(200_000.0));
    assert_eq!(snap.total_processed_tokens, Some(180_000.0));
    assert_eq!(snap.updated_at, "2026-01-01T00:01:00.000Z");
    // No mesmo instante, vale o relatório do provedor.
    let mesmo = json!({"usedTokens": 21_000, "updatedAt": "2026-01-01T00:01:00.000Z"});
    assert_eq!(derive_latest_context_window_snapshot(&[comp.clone()], Some(&mesmo), None).unwrap().used_tokens, 21_000.0);
    // Compactação de uma conversa de provedor aposentada não conta.
    let velha = json!({"type": "compaction", "status": "completed", "afterTokenCount": 5, "providerThreadId": "old", "updatedAt": "2026-01-01T00:02:00.000Z"});
    let pt = json!({"id": "new", "contextUsage": {"usedTokens": 50, "maxTokens": 200}, "updatedAt": "2026-01-01T00:00:00.000Z"});
    let snap = derive_latest_context_window_snapshot(&[velha], None, Some(&pt)).unwrap();
    assert_eq!(snap.used_tokens, 50.0);
    assert_eq!(snap.used_percentage, Some(25.0));
    // Sem uso nenhum, a última compactação (mesmo não concluída).
    let rodando = json!({"type": "compaction", "status": "running", "afterTokenCount": 3, "startedAt": "2026-01-01T00:00:00.000Z"});
    assert_eq!(derive_latest_context_window_snapshot(&[rodando], None, None).unwrap().used_tokens, 3.0);
    assert_eq!(derive_latest_context_window_snapshot(&[], None, None), None);
}

#[test]
fn oferta_de_compactar_ao_voltar() {
    assert!(should_offer_resume_compaction(Some("claudeAgent"), Some(250_000.0), Some(LAST), None, RETURNED));
    assert!(!should_offer_resume_compaction(Some("codex"), Some(250_000.0), Some(LAST), None, RETURNED));
    assert!(!should_offer_resume_compaction(Some("claudeAgent"), Some(199_999.0), Some(LAST), None, RETURNED));
    assert!(!should_offer_resume_compaction(Some("claudeAgent"), Some(250_000.0), Some("lixo"), None, RETURNED));
    assert!(has_dismissed_resume_compaction(&[("user-input.resolved".into(), json!({"answers": {"This session is 90m old and uses 250,000 tokens. Compact it before continuing?": "Don't ask again"}}))]));
    assert!(!has_dismissed_resume_compaction(&[("user-input.resolved".into(), json!({"answers": {"Outra pergunta": "Don't ask again"}}))]));
}
