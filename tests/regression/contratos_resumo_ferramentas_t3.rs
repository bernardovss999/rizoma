// Resumo das chamadas às ferramentas MCP do T3 no log de trabalho: envelopes de resultado, falhas, contagens e plurais (porte de t3ToolSummary.test.ts).
use crate::contratos::resumo_ferramentas_t3::*;
use serde_json::{json, Value};

fn c(input: Value, output: Value) -> ChamadaFerramenta {
    ChamadaFerramenta::concluida(input, output)
}

fn label(action: &str, calls: &[ChamadaFerramenta]) -> String {
    summarize_t3_tool_calls(action, calls).label
}

#[test]
fn le_envelopes_sem_tratar_json_da_mensagem_como_resultado() {
    let result = json!({"messageId": "message-1", "threadId": "actual-thread"});
    let texto = result.to_string();
    let saidas = vec![
        result.clone(),
        json!({"structuredContent": result}),
        json!([{"type": "text", "text": texto}]),
        json!({"content": [{"text": {"text": texto}}], "isError": false}),
        Value::String(texto.clone()),
    ];
    let calls: Vec<_> = saidas
        .into_iter()
        .map(|o| c(json!({"toolName": "t3_thread_send", "args": {"threadId": "input-thread", "message": "{\"threadId\":\"fake\"}"}}), o))
        .collect();
    assert_eq!(label("thread-send", &calls), "Sent 1 message to 1 thread");
    assert_eq!(
        label("thread-send", &[c(json!({"toolName": "t3_thread_send", "args": {"threadId": "input-thread"}}), Value::Null), c(json!({"threadId": "input-thread"}), Value::Null)]),
        "Sent 2 messages to 1 thread"
    );
}

#[test]
fn conta_os_pull_requests_que_os_lotes_ligaram_e_desligaram() {
    let urls = json!(["https://github.com/o/r/pull/1", "https://github.com/o/r/pull/1", "not-a-pr"]);
    let links = c(json!({"urls": urls}), json!({"linkedCount": 1}));
    assert_eq!(label("link-pr", &[links, c(json!({"number": 3}), Value::Null)]), "Linked 2 pull requests");
    assert_eq!(label("link-pr", &[c(json!({"urls": urls}), json!({}))]), "Linked pull requests");
    let lote = c(json!({"states": ["merged"]}), json!({"unlinkedCount": 2}));
    assert_eq!(label("unlink-pr", &[lote, c(json!({"number": 3}), Value::Null)]), "Unlinked 3 pull requests");
    assert_eq!(label("unlink-pr", &[c(json!({"states": ["merged"]}), json!({"isError": false}))]), "Unlinked pull requests");
}

#[test]
fn separa_aberto_e_mesclado_de_encontrado_e_auto_merge() {
    let create = |created: bool| c(json!({"title": "t"}), json!({"number": 1, "created": created}));
    assert_eq!(label("create-pr", &[create(true)]), "Opened 1 pull request");
    assert_eq!(label("create-pr", &[create(false)]), "Found 1 open pull request");
    assert_eq!(label("create-pr", &[create(true), create(false)]), "Opened 1 pull request, found 1 open");
    let merge = |auto: bool, state: &str| c(json!({"auto": auto}), json!({"number": 1, "state": state}));
    assert_eq!(label("merge-pr", &[merge(false, "merged")]), "Merged 1 pull request");
    assert_eq!(label("merge-pr", &[merge(false, "open")]), "Queued 1 pull request to merge");
    assert_eq!(label("merge-pr", &[merge(true, "open")]), "Queued 1 pull request to merge");
    assert_eq!(label("merge-pr", &[merge(true, "merged"), merge(true, "open")]), "Merged 1 pull request, queued 1");
    assert_eq!(label("merge-pr", &[c(json!({"auto": true}), json!({"number": 1}))]), "Queued 1 pull request to merge");
    assert_eq!(label("review-pr", &[c(json!({"verdict": "approve"}), json!({}))]), "Reviewed 1 pull request");
}

#[test]
fn conta_os_checks_que_o_rerun_reiniciou_e_os_recusados() {
    let rerun = |r: &[bool]| c(json!({}), json!({"checks": r.iter().enumerate().map(|(i, o)| json!({"name": format!("c{i}"), "rerun": o})).collect::<Vec<_>>()}));
    assert_eq!(summarize_t3_tool_calls("ci-rerun", &[rerun(&[true, true])]), ResumoFerramentas { label: "Re-ran 2 checks".into(), failed_count: 0 });
    assert_eq!(summarize_t3_tool_calls("ci-rerun", &[rerun(&[true, false])]), ResumoFerramentas { label: "Re-ran 1 check, 1 refused".into(), failed_count: 1 });
    assert_eq!(summarize_t3_tool_calls("ci-rerun", &[rerun(&[false])]), ResumoFerramentas { label: "Could not re-run 1 check".into(), failed_count: 1 });
    assert_eq!(label("ci-rerun", &[rerun(&[])]), "Found no failed checks to re-run");
    assert_eq!(label("ci-rerun", &[c(json!({}), json!({})), c(json!({}), json!({}))]), "Re-ran CI 2 times");
}

#[test]
fn exclui_envios_que_falharam_ou_nao_terminaram() {
    let calls = vec![
        c(json!({"threadId": "success"}), json!({"messageId": "ok", "threadId": "success"})),
        c(json!({"threadId": "failed"}), json!({"isError": true, "structuredContent": {"threadId": "failed"}})),
        c(json!({"threadId": "failed"}), json!([{"type": "text", "text": json!({"_tag": "OrchestratorMcpFailure"}).to_string()}])),
        ChamadaFerramenta { input: json!({"threadId": "cancelled"}), output: Value::Null, outcome: "unfinished" },
    ];
    assert_eq!(summarize_t3_tool_calls("thread-send", &calls), ResumoFerramentas { label: "Sent 1 message to 1 thread".into(), failed_count: 2 });
    assert_eq!(summarize_t3_tool_calls("thread-send", &calls[1..2]), ResumoFerramentas { label: "Tried to send 1 message to 1 thread".into(), failed_count: 1 });
}

#[test]
fn falha_ou_espera_esgotada_do_filho_nao_e_falha_da_chamada() {
    let filho = json!({"taskId": "task-1", "status": "failed", "summary": "command not found"});
    assert_eq!(
        summarize_t3_tool_calls("delegate", &[c(json!({}), filho.clone()), c(json!({}), filho.clone())]),
        ResumoFerramentas { label: "Delegated 1 task".into(), failed_count: 0 }
    );
    let quatro: Vec<_> = (0..4).map(|_| c(json!({"taskId": "task-1"}), filho.clone())).collect();
    assert_eq!(label("task-status", &quatro), "Checked task status 4 times");
    assert_eq!(
        summarize_t3_tool_calls("thread-wait", &[c(json!({"threadId": "thread-1"}), json!({"threadId": "thread-1", "timedOut": true}))]),
        ResumoFerramentas { label: "Waited on 1 thread".into(), failed_count: 0 }
    );
}

#[test]
fn indica_falha_pelos_envelopes() {
    assert!(t3_tool_result_indicates_failure(&json!({"isError": true})));
    assert!(t3_tool_result_indicates_failure(&json!({"is_error": true})));
    assert!(t3_tool_result_indicates_failure(&json!({"_tag": "ThreadNotFoundError"})));
    assert!(t3_tool_result_indicates_failure(&json!({"error": "x"})));
    assert!(!t3_tool_result_indicates_failure(&json!({"error": null})));
    assert!(t3_tool_result_indicates_failure(&json!("{\"isError\": true}")));
    assert!(!t3_tool_result_indicates_failure(&json!("não é json")));
    assert!(!t3_tool_result_indicates_failure(&json!({"_tag": "ErrorLike"})));
}

#[test]
fn tabela_e_especiais_cobrem_todas_as_acoes_do_t3() {
    // Toda ação de resumo das ferramentas MCP do T3 tem rótulo.
    use crate::contratos::ferramentas_mcp_t3::resolve_t3_mcp_summary_action;
    let _ = resolve_t3_mcp_summary_action;
    assert_eq!(TABELA.len() + ESPECIAIS.len(), 83);
    for (acao, _, _, _) in TABELA {
        assert!(!ESPECIAIS.contains(acao), "{acao}");
        let l = label(acao, &[c(json!({}), json!({}))]);
        assert!(!l.is_empty() && !l.contains('{'), "{acao}: {l}");
    }
    for acao in ESPECIAIS {
        let l = label(acao, &[c(json!({}), json!({}))]);
        assert!(!l.is_empty() && !l.contains('{'), "{acao}: {l}");
    }
}

#[test]
fn rotulos_de_casos_especiais() {
    assert_eq!(label("list-prs", &[c(json!({}), json!({}))]), "Checked linked pull requests");
    assert_eq!(label("list-thread-issues", &[c(json!({}), json!({})), c(json!({}), json!({}))]), "Checked linked issues 2 times");
    assert_eq!(label("thread-read", &[c(json!({"threadId": "a"}), json!({})), c(json!({"threadId": "a"}), json!({}))]), "Read 1 thread");
    assert_eq!(label("thread-read", &[c(json!({}), json!({})), c(json!({"threadId": "a"}), json!({}))]), "Read threads 2 times");
    assert_eq!(
        label("thread-send", &[c(json!({"threadId": "a"}), json!({"messageId": "1"})), c(json!({"threadId": "b"}), json!({"messageId": "2"}))]),
        "Sent messages to 2 threads"
    );
    assert_eq!(label("thread-send", &[c(json!({}), json!({}))]), "Sent 1 message");
    assert_eq!(label("thread-create", &[c(json!({}), json!({"threads": [{"threadId": "a"}, {"threadId": "b"}, {"status": "rolled_back"}]}))]), "Created 2 threads");
    assert_eq!(label("thread-create", &[c(json!({}), json!({"ok": true}))]), "Requested thread creation 1 time");
    assert_eq!(
        label("attachment-send", &[c(json!({"threadId": "a", "attachments": [1, 2]}), json!({"messageId": "m"})), c(json!({"threadId": "a", "attachments": [1, 2, 3]}), json!({"messageId": "m2"}))]),
        "Sent 5 attachments to 1 thread"
    );
    assert_eq!(
        label("attachment-send", &[c(json!({"threadId": "a", "attachments": [1]}), json!({"messageId": "m"})), c(json!({"threadId": "a", "attachments": [1, 2, 3]}), json!({"messageId": "m"}))]),
        "Sent 3 attachments to 1 thread",
        "a última chamada da mesma mensagem vale"
    );
    assert_eq!(label("attachment-send", &[c(json!({"threadId": "a"}), json!({})), c(json!({"threadId": "b"}), json!({}))]), "Sent attachments to 2 threads 2 times");
    assert_eq!(label("attachment-send", &[c(json!({"attachments": [1]}), json!({}))]), "Sent 1 attachment");
    let guias = |o: &[&str]| c(json!({}), json!({"guides": o.iter().map(|x| json!({"outcome": x})).collect::<Vec<_>>()}));
    assert_eq!(summarize_t3_tool_calls("write-pr-guides", &[guias(&["started", "failed"])]), ResumoFerramentas { label: "Started 1 review guide, 1 failed".into(), failed_count: 1 });
    assert_eq!(label("write-pr-guides", &[guias(&["failed", "failed"])]), "Could not start 2 review guides");
    assert_eq!(label("write-pr-guides", &[guias(&["started", "started"])]), "Started 2 review guides");
    assert_eq!(label("write-pr-guides", &[c(json!({}), json!({}))]), "Started writing review guides");
    let falhou = ChamadaFerramenta { input: json!({}), output: json!({"isError": true}), outcome: "completed" };
    assert_eq!(label("create-pr", &[falhou.clone()]), "Tried to open 1 pull request");
    assert_eq!(label("ci-rerun", &[falhou]), "Tried to re-run CI 1 time");
}

#[test]
fn contagens_da_tabela_por_entidade_projeto_e_conversa() {
    assert_eq!(label("delegate", &[c(json!({}), json!({"taskId": "a"})), c(json!({}), json!({"taskId": "b"})), c(json!({}), json!({}))]), "Delegated 3 tasks");
    let nao = ChamadaFerramenta { input: json!({}), output: Value::Null, outcome: "unfinished" };
    assert_eq!(label("delegate", &[nao]), "Tried to delegate 1 task");
}

#[test]
fn plural_icu_aninhado() {
    let m = "{messages, plural, one {Sent {messages} message to {threads, plural, one {{threads} thread} other {{threads} threads}}} other {Sent {messages} messages to {threads, plural, one {{threads} thread} other {{threads} threads}}}}";
    assert_eq!(resolve_icu_plural(m, &[("messages", 1), ("threads", 1)]), "Sent 1 message to 1 thread");
    assert_eq!(resolve_icu_plural(m, &[("messages", 3), ("threads", 2)]), "Sent 3 messages to 2 threads");
    assert_eq!(resolve_icu_plural("{n, plural, =0 {none} one {# item} other {# items}}", &[("n", 0)]), "none");
    assert_eq!(resolve_icu_plural("{n, plural, =0 {none} one {# item} other {# items}}", &[("n", 2)]), "2 items");
    assert_eq!(resolve_icu_plural("Found no failed checks to re-run", &[]), "Found no failed checks to re-run");
}
