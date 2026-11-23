// Busca digitada de PRs, reações de PR, suporte de item V2 e atividade de ferramenta (portes dos *.test.ts do T3).
use crate::contratos::atividade_ferramenta::*;
use crate::contratos::pr_consulta::*;
use crate::contratos::reacoes_pr::*;
use serde_json::json;
use std::collections::HashMap;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn busca_de_pr_aspas_negacao_e_listas() {
    let p = parse_pull_request_query("label:\"needs design\" -label:wip Fix the parser");
    assert_eq!(p.text, "Fix the parser");
    assert_eq!(p.filters.labels, Some(vec![s(&["needs design"])]));
    assert_eq!(p.filters.excluded_labels, Some(s(&["wip"])));
    assert_eq!(parse_pull_request_query("label:\"needs design\",\"wip\"").filters.labels, Some(vec![s(&["needs design", "wip"])]));
    assert_eq!(parse_pull_request_query("label:a,,b").filters.labels, Some(vec![s(&["a", "b"])]));
    assert_eq!(parse_pull_request_query("label:bug label:a,b").filters.labels, Some(vec![s(&["bug"]), s(&["a", "b"])]));
    assert_eq!(parse_pull_request_query("label:\"needs,triage\",wip").filters.labels, Some(vec![s(&["needs,triage", "wip"])]));
    assert_eq!(parse_pull_request_query("-label:\"needs,triage\"").filters.excluded_labels, Some(s(&["needs,triage"])));
}

#[test]
fn busca_de_pr_qualificadores_escalares() {
    let f = parse_pull_request_query("author:octocat DRAFT:false review:changes_requested status:failure").filters;
    assert_eq!(f.author.as_deref(), Some("octocat"));
    assert_eq!(f.draft, Some(FiltroRascunho::Hide));
    assert_eq!(f.review, Some(FiltroRevisao::ChangesRequested));
    assert_eq!(f.checks, Some(FiltroChecks::Failing));
    assert_eq!(parse_pull_request_query("-draft:true").filters, FiltrosListaPr { draft: Some(FiltroRascunho::Hide), ..Default::default() });
    let p = parse_pull_request_query("milestone:v2 draft:maybe status: parser");
    assert_eq!(p.filters, FiltrosListaPr { labels: Some(vec![s(&["milestone:v2"])]), ..Default::default() });
    assert_eq!(p.text, "draft:maybe status: parser");
    let p = parse_pull_request_query("review:constructor checks:__proto__ Status:toString");
    assert_eq!(p.text, "review:constructor checks:__proto__ Status:toString");
    assert_eq!(p.filters, FiltrosListaPr::default());
    // regressão #30131: busca colada do github.com
    let p = parse_pull_request_query("is:pr state:open archived:false repo:org/repo org:org user:alice sort:updated-desc -repo:org/fork -state:closed fix");
    assert_eq!((p.text.as_str(), p.filters), ("fix", FiltrosListaPr::default()));
    assert_eq!(parse_pull_request_query("author:alice author:bob").filters, FiltrosListaPr::default());
    assert_eq!(parse_pull_request_query("author:me author:@me").filters.author.as_deref(), Some("me"));
}

#[test]
fn busca_de_pr_corta_ao_que_o_contrato_leva() {
    let many = (0..14).map(|i| format!("l{i}")).collect::<Vec<_>>().join(",");
    let long = "x".repeat(240);
    let p = parse_pull_request_query(&format!("label:{many} label:{long} author:{long} {}", "fix ".repeat(80)));
    let l = p.filters.labels.unwrap();
    assert_eq!(l[0].len(), 10);
    assert_eq!(l[1], vec!["x".repeat(200)]);
    assert_eq!(p.filters.author, Some("x".repeat(200)));
    assert_eq!(p.text, "fix ".repeat(50).trim());
}

#[test]
fn busca_de_pr_etiquetas_com_namespace() {
    assert_eq!(parse_pull_request_query("size:XXL").filters.labels, Some(vec![s(&["size:XXL"])]));
    assert_eq!(parse_pull_request_query("size:XXL").text, "");
    assert_eq!(parse_pull_request_query("size:S,XS").filters.labels, Some(vec![s(&["size:S", "size:XS"])]));
    assert_eq!(parse_pull_request_query("size:S,size:XS").filters.labels, Some(vec![s(&["size:S", "size:XS"])]));
    assert_eq!(parse_pull_request_query("-size:S,XS").filters.excluded_labels, Some(s(&["size:S", "size:XS"])));
    let p = parse_pull_request_query("\"size:XXL\"");
    assert_eq!((p.filters.labels, p.text.as_str()), (None, "\"size:XXL\""));
    assert_eq!(parse_pull_request_query("priority-1:high").filters.labels, Some(vec![s(&["priority-1:high"])]));
    let p = parse_pull_request_query("https://github.com/pingdotgg/t3code/pull/1");
    assert_eq!((p.filters.labels, p.text.as_str()), (None, "https://github.com/pingdotgg/t3code/pull/1"));
    let p = parse_pull_request_query("area:web draft:true wizard label:bug");
    assert_eq!(p.filters, FiltrosListaPr { labels: Some(vec![s(&["area:web"]), s(&["bug"])]), draft: Some(FiltroRascunho::Only), ..Default::default() });
    assert_eq!(p.text, "wizard");
}

#[test]
fn menu_de_rascunho_tira_o_qualificador_digitado() {
    let so = |d| FiltrosListaPr { draft: Some(d), ..Default::default() };
    assert_eq!(
        apply_pull_request_draft_filter_change("draft:false fix label:\"needs design\"", &FiltrosListaPr::default(), &so(FiltroRascunho::Only)),
        ("fix label:\"needs design\"".to_owned(), so(FiltroRascunho::Only))
    );
    assert_eq!(
        apply_pull_request_draft_filter_change("draft:true \"draft:false\" fix", &so(FiltroRascunho::Only), &FiltrosListaPr::default()),
        ("\"draft:false\" fix".to_owned(), FiltrosListaPr::default())
    );
    let next = FiltrosListaPr { draft: Some(FiltroRascunho::Hide), checks: Some(FiltroChecks::Passing), ..Default::default() };
    assert_eq!(
        apply_pull_request_draft_filter_change("draft:false fix", &so(FiltroRascunho::Only), &next),
        ("draft:false fix".to_owned(), FiltrosListaPr { draft: Some(FiltroRascunho::Only), checks: Some(FiltroChecks::Passing), ..Default::default() })
    );
}

fn reacao(c: ConteudoReacao, n: u32, atores: &[&str], eu: bool) -> ReacaoPr {
    ReacaoPr { content: c, count: n, actors: s(atores), viewer_has_reacted: eu }
}

#[test]
fn reacoes_de_pr_permissao_pendentes_e_dica() {
    assert!(can_react_pull_request_comment("gitcafe", true, "issue-comment"));
    assert!(can_react_pull_request_comment("gitcafe", true, "review-comment"));
    assert!(can_react_pull_request_comment("github", true, "review"));
    assert!(!can_react_pull_request_comment("gitcafe", true, "review"));
    assert!(!can_react_pull_request_comment("github", false, "issue-comment"));
    use ConteudoReacao::*;
    let p = |v: &[(ConteudoReacao, bool)]| v.iter().cloned().collect::<HashMap<_, _>>();
    assert_eq!(
        apply_pending_pull_request_reactions(&[reacao(Rocket, 2, &["a", "b"], false)], &p(&[(ThumbsUp, true)])),
        vec![reacao(ThumbsUp, 1, &[], true), reacao(Rocket, 2, &["a", "b"], false)]
    );
    assert_eq!(apply_pending_pull_request_reactions(&[reacao(Heart, 2, &["a", "b"], false)], &p(&[(Heart, true)])), vec![reacao(Heart, 3, &["a", "b"], true)]);
    assert_eq!(apply_pending_pull_request_reactions(&[reacao(Heart, 2, &["a", "b"], true)], &p(&[(Heart, false)])), vec![reacao(Heart, 1, &["a", "b"], false)]);
    assert_eq!(apply_pending_pull_request_reactions(&[reacao(Heart, 1, &["octocat"], true)], &p(&[(Heart, false)])), vec![]);
    let r = vec![reacao(Heart, 3, &["octocat"], true)];
    assert_eq!(apply_pending_pull_request_reactions(&r, &p(&[(Heart, true)])), r);
    assert_eq!(apply_pending_pull_request_reactions(&[], &p(&[(Heart, false)])), vec![]);
    assert_eq!(pull_request_reactions_signature(&[reacao(Heart, 3, &[], true), reacao(Eyes, 1, &[], false)]), "heart:3:1 eyes:1:0");
    assert_eq!(pull_request_reaction_emoji(Rocket), "🚀");
    assert_eq!(pull_request_reaction_tooltip(&reacao(Heart, 2, &["ana"], true), "pt-BR"), "Você e ana reagiram com o emoji de coração");
    assert_eq!(pull_request_reaction_tooltip(&reacao(Eyes, 6, &["a", "b", "c", "d"], false), "pt-BR"), "a, b, c e 3 outras pessoas reagiram com o emoji de olhos");
    assert_eq!(pull_request_reaction_tooltip(&reacao(Eyes, 1, &[], false), "pt-BR"), "1 pessoa reagiu com o emoji de olhos");
}

#[test]
fn suporte_de_item_v2_liga_execucao_e_provedor() {
    let e = |id: &str, v: Option<&str>, p: Option<&str>| EntidadeV2 { id: id.into(), vinculo: v.map(Into::into), pedido: p.map(Into::into) };
    let item = ItemTurnoV2 {
        id: "item-1".into(),
        tipo: "command_execution".into(),
        run_id: Some("run-1".into()),
        node_id: Some("node-1".into()),
        provider_thread_id: Some("pt-1".into()),
        provider_turn_id: Some("pturn-1".into()),
        alvo: None,
    };
    let proj = ProjecaoV2 {
        turn_items: vec![item.clone()],
        runs: vec![e("run-1", None, None)],
        attempts: vec![e("att-1", Some("run-1"), None), e("att-x", Some("run-2"), None)],
        nodes: vec![e("node-1", None, Some("req-1"))],
        provider_sessions: vec![e("ps-1", None, None)],
        provider_threads: vec![e("pt-1", Some("ps-1"), None)],
        provider_turns: vec![e("pturn-1", None, None)],
        runtime_requests: vec![e("req-1", None, None)],
        ..Default::default()
    };
    let sup = resolve_v2_item_support(&proj, "item-1");
    assert!(std::ptr::eq(sup.item.unwrap(), &proj.turn_items[0]));
    assert!(std::ptr::eq(sup.run.unwrap(), &proj.runs[0]));
    assert_eq!(sup.attempts.len(), 1);
    assert!(std::ptr::eq(sup.attempts[0], &proj.attempts[0]));
    assert_eq!(sup.provider_session.unwrap().id, "ps-1");
    assert_eq!(sup.runtime_request.unwrap().id, "req-1");
    assert!(sup.checkpoint.is_none());
    assert!(v2_item_support_equal(&sup, &resolve_v2_item_support(&proj, "item-1")));
    assert!(!v2_item_support_equal(&sup, &resolve_v2_item_support(&proj, "nada")));
    assert!(resolve_v2_item_support(&proj, "nada").item.is_none());
    // item sintético achado pela sequência visível
    let proj2 = ProjecaoV2 { visible_turn_items: vec![ItemVisivelV2 { source_item_id: "src".into(), item }], ..Default::default() };
    assert_eq!(resolve_v2_item_support(&proj2, "src").item.unwrap().id, "item-1");
}

#[test]
fn atividade_de_ferramenta_classifica_sem_ler_titulo() {
    let c = |d: serde_json::Value| classify_tool_activity(None, None, Some(&d));
    assert_eq!(c(json!({"kind": "read"})), AcaoFerramenta::Read);
    assert_eq!(c(json!({"toolName": "Grep"})), AcaoFerramenta::Search);
    assert_eq!(c(json!({"toolName": "Read"})), AcaoFerramenta::Read);
    for t in ["github.read_file", "mongodb.find", "mcp__github__read_file"] {
        assert_eq!(c(json!({ "toolName": t })), AcaoFerramenta::Other);
    }
    assert_eq!(c(json!({})), AcaoFerramenta::Other);
    for t in ["Glob", "Grep", "LS"] {
        assert_eq!(classify_tool_activity(None, Some("file-read"), Some(&json!({ "toolName": t }))), AcaoFerramenta::Search);
    }
    assert_eq!(classify_tool_activity(None, Some("file-read"), Some(&json!({"toolName": "Read"}))), AcaoFerramenta::Read);
}

#[test]
fn atividade_de_ferramenta_junta_e_resume() {
    assert_eq!(
        merge_tool_activity_data(&json!({"rawInput": {"path": "src/a.ts"}}), &json!({"rawInput": {}, "kind": "read"})),
        Some(json!({"rawInput": {"path": "src/a.ts"}, "kind": "read"}))
    );
    assert_eq!(
        merge_tool_activity_data(&json!({"rawInput": {"path": "src/a.ts"}}), &json!({"rawInput": {"startLine": 4}})),
        Some(json!({"rawInput": {"startLine": 4}}))
    );
    assert_eq!(merge_tool_activity_data(&json!({"a": 1, "b": 2}), &json!({"b": null})), Some(json!({"a": 1})));
    assert_eq!(dynamic_tool_surface(Some("cua_repl.js"), &json!({})), Some("computer"));
    for n in ["js", "node_repl.js"] {
        assert_eq!(dynamic_tool_surface(Some(n), &json!({"code": "await sky.get_app_state(app);"})), Some("computer"));
        assert_eq!(dynamic_tool_surface(Some(n), &json!({"code": "const sky = await import('@oai/sky');"})), Some("computer"));
        assert_eq!(dynamic_tool_surface(Some(n), &json!({"code": "await fs.readFile(path);"})), None);
    }
    assert_eq!(dynamic_tool_surface(Some("github.js"), &json!({"code": "await sky.click(app);"})), None);
    assert_eq!(dynamic_tool_title(Some("js"), &json!({}), Some("js")).as_deref(), Some("Executar JavaScript"));
    assert_eq!(dynamic_tool_title(Some("js"), &json!({}), Some("Abrir app")).as_deref(), Some("Abrir app"));
    assert_eq!(dynamic_tool_title(Some("Skill"), &json!({"skill": " revisar "}), None).as_deref(), Some("Skill: revisar"));
    let a = derive_tool_activity_presentation(Some("command_execution"), None, None, Some(&json!({"item": {"command": ["git", "status"]}})), None);
    assert_eq!((a.summary.as_str(), a.detail.as_deref()), ("Executou comando", Some("git status")));
    let a = derive_tool_activity_presentation(None, Some("Run `ls -la`"), None, Some(&json!({"kind": "execute"})), None);
    assert_eq!(a.detail.as_deref(), Some("ls -la"));
    let a = derive_tool_activity_presentation(None, None, None, Some(&json!({"kind": "read", "locations": [{"path": "src/x.rs"}]})), None);
    assert_eq!(a.summary, "Leu src/x.rs");
    let a = derive_tool_activity_presentation(None, None, None, Some(&json!({"toolName": "Grep", "rawInput": {"pattern": "foo", "path": "C:\\r\\src"}})), None);
    assert_eq!(a.summary, "Buscou foo em src");
    let a = derive_tool_activity_presentation(None, Some("Fetch"), Some("Fetch completed"), Some(&json!({})), None);
    assert_eq!(a, ApresentacaoFerramenta { summary: "Fetch".into(), detail: None });
    let a = derive_tool_activity_presentation(None, Some("Fetch"), Some("200 OK\n<exited with exit code 0>"), Some(&json!({})), None);
    assert_eq!(a.detail.as_deref(), Some("200 OK"));
    assert_eq!(format_read_tool_label("", 2), "Leu arquivo +2");
    assert_eq!(collect_tool_file_paths(&json!({"changes": [{"path": "a"}, {"newPath": "b", "oldPath": "a"}]})), vec!["a", "b"]);
}
