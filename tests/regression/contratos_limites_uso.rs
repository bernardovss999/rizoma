// Limites de uso: troca do modelo da conversa nova, janela esgotada por driver, ritmo, contas mescladas, poços com peso por plano, /usage-limits, cobertura do comando, uso externo, avisos e textos (porte de usageLimits.test.ts e usageLimitsCopy).
use crate::contratos::limites_uso::*;
use serde_json::{json, Value};

fn now() -> f64 {
    crate::contratos::data_iso::parse_iso_ms("2026-09-03T12:00:00.000Z").unwrap() as f64
}

fn janela(extra: Value) -> Value {
    let mut w = json!({"id": "five_hour", "kind": "session", "label": "Session", "usedPercent": 40, "windowDurationMins": 300, "resetsAt": "2026-09-03T14:00:00.000Z"});
    for (k, v) in extra.as_object().unwrap() {
        if v.is_null() {
            w.as_object_mut().unwrap().remove(k);
        } else {
            w[k] = v.clone();
        }
    }
    w
}

fn provider(extra: Value) -> Value {
    let mut p = json!({
        "instanceId": "codex", "driver": "codex", "enabled": true, "installed": true, "version": null, "status": "ready",
        "auth": {"status": "authenticated"}, "checkedAt": "2026-09-03T11:00:00.000Z", "models": [], "slashCommands": [], "skills": []
    });
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    p
}

const CHECKED: &str = "2026-09-03T11:00:00.000Z";

fn limitado() -> Value {
    provider(json!({"usageLimits": {"checkedAt": CHECKED, "windows": [janela(json!({"usedPercent": 100}))]}}))
}

fn disponivel() -> Value {
    provider(json!({"instanceId": "claude", "driver": "claudeAgent"}))
}

fn sel() -> Value {
    json!({"instanceId": "codex", "model": "gpt-6.1-sol"})
}

fn reserva() -> Value {
    json!({"instanceId": "claude", "model": "claude-fable-5-1"})
}

fn resolve(default: Option<&Value>, explicit: Option<&Value>, fb: Option<&Value>, providers: &[Value], agora: f64, settings: Option<&Value>) -> Option<Value> {
    resolve_new_thread_model_selection(default, explicit, fb, providers, agora, settings, None).selection
}

#[test]
fn conversa_nova_troca_para_a_reserva_so_quando_o_padrao_esta_esgotado() {
    let ps = [limitado(), disponivel()];
    let (s, r) = (sel(), reserva());
    assert_eq!(resolve(Some(&s), None, Some(&r), &ps, now(), None), Some(r.clone()));
    assert_eq!(resolve(Some(&s), Some(&s), Some(&r), &ps, now(), None), Some(s.clone()));
    assert_eq!(resolve(None, None, Some(&r), &ps, now(), None), None);
    assert_eq!(resolve(Some(&s), None, None, &ps, now(), None), Some(s.clone()));
    let depois = crate::contratos::data_iso::parse_iso_ms("2026-09-04T00:00:00Z").unwrap() as f64;
    assert_eq!(resolve(Some(&s), None, Some(&r), &ps, depois, None), Some(s.clone()));
    let desligado = json!({"providerInstances": {"claude": {"driver": "claudeAgent", "enabled": false, "config": {}}}});
    assert_eq!(resolve(Some(&s), None, Some(&r), &ps, now(), Some(&desligado)), Some(s.clone()));
    let x = resolve_new_thread_model_selection(Some(&s), None, Some(&r), &ps, now(), None, None);
    assert_eq!(x.fallback.map(|(p, at)| (p["instanceId"].clone(), at)), Some((json!("codex"), Some("2026-09-03T14:00:00.000Z".to_string()))));
}

#[test]
fn recusa_reserva_que_nao_pode_rodar() {
    for extra in [json!({"enabled": false}), json!({"installed": false}), json!({"auth": {"status": "unauthenticated"}}), json!({"availability": "unavailable"}), json!({"usageLimits": limitado()["usageLimits"]})] {
        let mut fb = disponivel();
        for (k, v) in extra.as_object().unwrap() {
            fb[k] = v.clone();
        }
        assert_eq!(resolve(Some(&sel()), None, Some(&reserva()), &[limitado(), fb], now(), None), Some(sel()), "{extra}");
    }
}

#[test]
fn reinicio_desconhecido_conta_como_esgotado() {
    for resets in [Value::Null, json!("invalid")] {
        let p = provider(json!({"usageLimits": {"checkedAt": CHECKED, "windows": [janela(json!({"usedPercent": 100, "resetsAt": resets}))]}}));
        assert!(exhausted_usage_window(Some(&p), now(), None).is_some());
    }
}

#[test]
fn casa_os_pocos_de_cada_driver_com_o_modelo() {
    type Caso<'a> = (&'a str, &'a [&'a str], &'a str, bool, Option<Vec<&'a str>>, Option<Vec<&'a str>>);
    let casos: Vec<Caso> = vec![
        ("cursor", &["autoPercentUsed"], "claude-opus-5-5", false, None, None),
        ("cursor", &["autoPercentUsed"], "composer-2.5", false, None, None),
        ("cursor", &["autoPercentUsed", "apiPercentUsed"], "composer-2.5", true, None, None),
        ("antigravity", &["gemini-weekly"], "claude-opus-5-5", false, None, None),
        ("antigravity", &["3p-weekly"], "claude-opus-5-5", true, None, None),
        ("antigravity", &["gemini-weekly"], "antigravity-default", true, None, None),
        ("codex", &["individual"], "gpt-5.5", true, None, None),
        ("opencode", &["go_weekly"], "opencode/big-pickle", false, None, None),
        ("opencode", &["go_weekly"], "opencode-go/big-pickle", true, None, None),
        ("opencode", &["budget_model"], "opencode/other", false, Some(vec!["opencode/limited"]), None),
        ("opencode", &["budget_model"], "opencode/limited", true, Some(vec!["opencode/limited"]), None),
        ("opencode", &["budget_set"], "other/model", false, Some(vec!["opencode/limited", "opencode/second"]), None),
        ("opencode", &["budget_set"], "opencode/second", true, Some(vec!["opencode/limited", "opencode/second"]), None),
        ("opencode", &["budget_empty"], "opencode/other", false, Some(vec![]), None),
        ("opencode", &["budget_all"], "anthropic/claude", false, None, Some(vec!["opencode", "console-custom"])),
        ("opencode", &["budget_all"], "opencode-go/model", false, None, Some(vec!["opencode", "console-custom"])),
        ("opencode", &["budget_all"], "opencode/model", true, None, Some(vec!["opencode", "console-custom"])),
        ("opencode", &["budget_all"], "console-custom/model", true, None, Some(vec!["opencode", "console-custom"])),
        ("opencode", &["budget_all"], "opencode/model", false, None, Some(vec![])),
    ];
    for (driver, ids, model, usa_reserva, model_ids, provider_ids) in casos {
        let windows: Vec<Value> = ids
            .iter()
            .map(|id| {
                let mut w = janela(json!({"id": id, "usedPercent": 100}));
                if let Some(m) = &model_ids {
                    w["modelIds"] = json!(m);
                }
                if let Some(p) = &provider_ids {
                    w["providerIds"] = json!(p);
                }
                w
            })
            .collect();
        let p = provider(json!({"driver": driver, "usageLimits": {"checkedAt": CHECKED, "windows": windows}}));
        let padrao = json!({"instanceId": "codex", "model": model});
        let r = resolve(Some(&padrao), None, Some(&reserva()), &[p, disponivel()], now(), None);
        assert_eq!(r, Some(if usa_reserva { reserva() } else { padrao.clone() }), "{driver} {ids:?} {model}");
    }
}

#[test]
fn ritmo_tres_quintos_de_uma_janela_de_cinco_horas() {
    let w = janela(json!({}));
    assert!((elapsed_share(&w, now()).unwrap() - 0.6).abs() < 1e-9);
    assert_eq!(pace_remaining_percent(&w, now()), Some(40.0));
    assert_eq!(pace_of(&w, now()), Some("under"));
    assert_eq!(pace_of(&janela(json!({"usedPercent": 62})), now()), Some("on"));
    assert_eq!(pace_of(&janela(json!({"usedPercent": 80})), now()), Some("ahead"));
    assert_eq!(remaining_percent(&janela(json!({"usedPercent": 140}))), 0.0);
}

fn ap(env: &str, label: &str, config: Value) -> Apresentacao {
    Apresentacao { environment_id: env.into(), label: label.into(), server_config: Some(config) }
}

fn fonte(accounts: Value) -> Value {
    json!({"id": "hub", "kind": "cliproxy", "label": "hub", "checkedAt": CHECKED, "accounts": accounts})
}

#[test]
fn mescla_uma_conta_nativa_em_dois_ambientes_e_num_hub() {
    let native = provider(json!({"driver": "claudeAgent", "instanceId": "claude", "auth": {"status": "authenticated", "email": "Same@example.com"}, "usageLimits": {"checkedAt": CHECKED, "windows": [janela(json!({"usedPercent": 40}))]}}));
    let mut b = native.clone();
    b["usageLimits"] = json!({"checkedAt": "2026-09-03T11:30:00.000Z", "windows": [janela(json!({"usedPercent": 55}))]});
    let hub = fonte(json!([{"id": "claude-same@example.com.json", "driver": "claudeAgent", "email": "same@example.com", "plan": "Claude Subscription", "usageLimits": {"checkedAt": CHECKED, "windows": [janela(json!({"usedPercent": 10}))]}}]));
    let contas = collect_limit_accounts(&[ap("env-a", "Laptop", json!({"providers": [native]})), ap("env-b", "Desktop", json!({"providers": [b], "usageLimitSources": [hub]}))]);
    assert_eq!(contas.len(), 1);
    let c = &contas[0];
    assert_eq!(c.key, "env-a:claude");
    assert_eq!(c.source_label, None);
    assert_eq!(c.redeem, Some(("env-b".into(), json!({"instanceId": "claude"}))));
    assert_eq!(c.environments, vec![("env-a".to_string(), "Laptop".to_string()), ("env-b".into(), "Desktop".into())]);
    assert_eq!(c.limits["windows"][0]["usedPercent"], 55);
    assert_eq!(c.plan.as_deref(), Some("Claude Subscription"));
}

fn semanal(extra: Value) -> Value {
    let mut w = json!({"id": "seven_day", "kind": "weekly", "label": "Weekly", "windowDurationMins": 10080, "resetsAt": "2026-09-06T12:00:00.000Z"});
    for (k, v) in extra.as_object().unwrap() {
        w[k] = v.clone();
    }
    w
}

fn pocos_codex(contas: Value) -> Vec<Poco> {
    collect_limit_pools(&collect_limit_accounts(&[ap("env-a", "Laptop", json!({"providers": [], "usageLimitSources": [fonte(contas)]}))]), now())
}

#[test]
fn agrupa_janelas_do_codex_pelo_tipo_qualquer_que_seja_o_slot() {
    let conta = |id: &str, slots: &[&str]| json!({"id": id, "driver": "codex", "usageLimits": {"checkedAt": CHECKED, "windows": slots.iter().map(|s| semanal(json!({"id": s, "usedPercent": 50}))).collect::<Vec<_>>()}});
    for ordem in [json!([conta("business", &["primary"]), conta("plus", &["secondary"])]), json!([conta("plus", &["secondary"]), conta("business", &["primary"])])] {
        let w = &pocos_codex(ordem)[0].windows;
        assert_eq!(w.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["weekly"]);
        assert_eq!(w[0].members.len(), 2);
    }
    let w = &pocos_codex(json!([conta("a", &["secondary"]), conta("b", &["primary", "secondary"])]))[0].windows;
    assert_eq!(w.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["weekly", "weekly:secondary"]);
}

#[test]
fn pesa_a_cota_do_codex_pela_capacidade_do_plano() {
    let contas: Vec<Value> = [("pro", "ChatGPT Pro 200 Subscription", 100), ("plus", "ChatGPT Plus Subscription", 0)]
        .iter()
        .map(|(id, plan, used)| json!({"id": id, "email": format!("{id}@example.com"), "driver": "codex", "plan": plan, "usageLimits": {"checkedAt": CHECKED, "windows": [semanal(json!({"id": "secondary", "usedPercent": used}))]}}))
        .collect();
    let p = pocos_codex(json!(contas));
    let w = &p[0].windows[0];
    // O Pro 20x tem 20 das 21 partes do poço.
    assert_eq!(w.remaining_percent, 5.0);
    let pro = p[0].accounts.iter().find(|c| c.email.as_deref() == Some("pro@example.com")).unwrap();
    assert!(w.resets.iter().any(|(k, _, r)| *k == pro.key && *r == 95.0));
    // Uma coluna por conta, na ordem do poço.
    assert_eq!(w.columns.len(), 2);
}

#[test]
fn sessao_bloqueada_pela_semana_esgotada_entra_cheia_no_poco() {
    let conta = json!([{"id": "a", "email": "a@x.com", "driver": "claudeAgent", "usageLimits": {"checkedAt": CHECKED, "windows": [janela(json!({"usedPercent": 30})), semanal(json!({"usedPercent": 100}))]}}]);
    let p = collect_limit_pools(&collect_limit_accounts(&[ap("env", "L", json!({"providers": [], "usageLimitSources": [fonte(conta)]}))]), now());
    let sessao = p[0].windows.iter().find(|w| w.kind == "session").unwrap();
    assert_eq!(sessao.used_percent, 100.0);
    assert_eq!(sessao.members[0].window.get("windowDurationMins"), None);
    // A sessão (14h) volta antes da semana (dia 6): o reinício útil é o da semana, com 100%.
    assert_eq!(sessao.members[0].window["resetsAt"], "2026-09-06T12:00:00.000Z");
    assert_eq!(sessao.members[0].refill_percent, 100.0);
}

#[test]
fn janelas_do_cursor_e_do_antigravity_na_ordem_da_tela() {
    let cursor = |ids: &[&str]| -> Poco {
        let ws: Vec<Value> = ids.iter().map(|id| json!({"id": id, "kind": "monthly", "label": id, "usedPercent": 10})).collect();
        let p = provider(json!({"driver": "cursor", "instanceId": "cursor", "auth": {"status": "authenticated", "email": "c@x.com"}, "usageLimits": {"checkedAt": CHECKED, "windows": ws}}));
        collect_limit_pools(&collect_limit_accounts(&[ap("e", "L", json!({"providers": [p]}))]), now()).remove(0)
    };
    let p = cursor(&["apiPercentUsed", "totalPercentUsed", "autoPercentUsed"]);
    assert_eq!(display_limit_windows(&p).iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), ["autoPercentUsed", "apiPercentUsed"]);
    let so_total = cursor(&["totalPercentUsed"]);
    assert_eq!(cursor_usage_window_details("totalPercentUsed", &so_total), Some((None, None)));
    assert_eq!(cursor_usage_window_details("apiPercentUsed", &p), Some((Some("Other Models"), Some("Usage allowance for third-party models such as Claude, GPT, and Gemini."))));
    // Total igual ao Auto: o total some e os rótulos também.
    let dup = cursor(&["totalPercentUsed", "autoPercentUsed"]);
    assert_eq!(display_limit_windows(&dup).iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), ["autoPercentUsed"]);
    let ag = {
        let ws: Vec<Value> = ["claude-weekly", "gemini-pro-weekly", "gemini-pro-5h"].iter().map(|id| json!({"id": id, "kind": if id.ends_with("5h") { "session" } else { "weekly" }, "label": id, "usedPercent": 1})).collect();
        let p = provider(json!({"driver": "antigravity", "instanceId": "ag", "auth": {"status": "authenticated", "email": "g@x.com"}, "usageLimits": {"checkedAt": CHECKED, "windows": ws}}));
        collect_limit_pools(&collect_limit_accounts(&[ap("e", "L", json!({"providers": [p]}))]), now()).remove(0)
    };
    assert_eq!(display_limit_windows(&ag).iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), ["gemini-pro-5h", "gemini-pro-weekly", "claude-weekly"]);
}

fn fontes_usage() -> Value {
    let limits = json!({"checkedAt": CHECKED, "windows": [janela(json!({}))]});
    json!([{"id": "hub", "kind": "cliproxy", "label": "Accounts", "checkedAt": CHECKED, "accounts": [
        {"id": "duplicate", "driver": "codex", "email": "SAME@example.com", "usageLimits": limits},
        {"id": "oss", "driver": "codex", "plan": "Codex OSS", "usageLimits": limits},
        {"id": "other-provider", "driver": "claude", "usageLimits": limits}
    ]}])
}

fn selecionado() -> Value {
    provider(json!({"usageLimits": {"checkedAt": CHECKED, "windows": [janela(json!({}))]}, "auth": {"status": "authenticated", "email": "same@example.com"}}))
}

#[test]
fn usage_limits_usa_credito_e_resgate_do_hub_inclusive_na_duplicata_nativa() {
    let mut hubs = fontes_usage();
    for a in hubs[0]["accounts"].as_array_mut().unwrap() {
        let id = a["id"].as_str().unwrap().to_string();
        a["usageLimits"]["resetCredits"] = json!({"availableCount": 2, "nextCreditId": format!("{id}-credit")});
    }
    let r = collect_provider_usage_limits("codex", &[selecionado()], hubs.as_array().unwrap(), "2026-09-03T12:00:00.000Z").unwrap();
    let contas = r["accounts"].as_array().unwrap();
    assert_eq!(contas[0]["limits"]["resetCredits"]["availableCount"], 2);
    assert_eq!(contas[0]["resetCreditInput"], json!({"sourceId": "hub", "accountId": "duplicate", "creditId": "duplicate-credit"}));
    let oss = contas.iter().find(|c| c["id"] == "hub:oss").unwrap();
    assert_eq!(oss["resetCreditInput"], json!({"sourceId": "hub", "accountId": "oss", "creditId": "oss-credit"}));
    assert_eq!(oss["label"], "Accounts · oss");
    assert_eq!(oss["sourceLabel"], "CLI Proxy");
    // A duplicata do hub não vira linha própria; o provedor de outro driver fica de fora.
    assert!(!contas.iter().any(|c| c["id"] == "hub:duplicate" || c["id"] == "hub:other-provider"));
    assert_eq!(contas[0]["label"], "codex [codex]");
}

#[test]
fn usage_limits_avisa_erro_so_da_fonte_que_tem_o_driver() {
    let fontes = json!([
        {"id": "a", "kind": "cliproxy", "label": "A", "checkedAt": CHECKED, "accounts": [{"id": "x", "driver": "claude", "usageLimits": {"checkedAt": CHECKED, "windows": []}}], "error": "partial"},
        {"id": "b", "kind": "cliproxy", "label": "B", "checkedAt": CHECKED, "accounts": [], "error": "token expired"}
    ]);
    let r = collect_provider_usage_limits("codex", &[selecionado()], fontes.as_array().unwrap(), "t").unwrap();
    assert_eq!(r["notices"], json!(["B: token expired"]));
    assert!(collect_provider_usage_limits("nada", &[selecionado()], &[], "t").is_none());
}

#[test]
fn anuncia_o_comando_so_para_quem_aparece_nos_limites() {
    let com_ws = provider(json!({"workspaceSnapshots": [{"cwd": "/tmp/project", "checkedAt": CHECKED, "slashCommands": [], "skills": []}]}));
    let fontes = fontes_usage();
    let nomes = |p: &Value| p["slashCommands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let sup = &with_usage_limits_commands(std::slice::from_ref(&com_ws), fontes.as_array().unwrap())[0];
    assert_eq!(nomes(sup), ["usage-limits"]);
    assert_eq!(sup["workspaceSnapshots"][0]["slashCommands"][0]["name"], "usage-limits");
    assert_eq!(with_usage_limits_commands(std::slice::from_ref(&com_ws), &[])[0]["slashCommands"], json!([]));
    let proprio = provider(json!({"slashCommands": [{"name": "usage-limits", "description": "Provider's own"}]}));
    assert_eq!(with_usage_limits_commands(&[proprio], &[])[0]["slashCommands"], json!([{"name": "usage-limits", "description": "Provider's own"}]));
    let mut ilegivel = fontes[0].clone();
    ilegivel["accounts"] = json!([]);
    ilegivel["error"] = json!("token expired");
    assert_eq!(nomes(&with_usage_limits_commands(std::slice::from_ref(&com_ws), &[ilegivel])[0]), ["usage-limits"]);
    let sem_relacao = provider(json!({"driver": "claudeAgent"}));
    let mut desligado = sem_relacao.clone();
    desligado["enabled"] = json!(false);
    desligado["usageLimits"] = json!({"checkedAt": CHECKED, "windows": [janela(json!({}))]});
    let misto = with_usage_limits_commands(&[selecionado(), com_ws, sem_relacao.clone(), desligado.clone()], &[]);
    assert_eq!(misto.iter().map(nomes).collect::<Vec<_>>(), vec![vec!["usage-limits".to_string()], vec!["usage-limits".into()], vec![], vec![]]);
    assert_eq!(misto[2], sem_relacao);
    assert_eq!(misto[3], desligado);
    assert!(is_usage_limits_command("  /Usage-Limits "));
}

#[test]
fn cobertura_do_comando_ignora_cota_mas_nao_drivers_nem_falha() {
    let base = |accounts: Value, erro: Option<&str>| {
        let mut f = json!({"id": "hub", "kind": "cliproxy", "label": "Accounts", "checkedAt": CHECKED, "accounts": accounts});
        if let Some(e) = erro {
            f["error"] = json!(e);
        }
        vec![f]
    };
    let codex = |checked: &str| json!([{"id": "a", "driver": "codex", "usageLimits": {"checkedAt": checked, "windows": []}}]);
    assert!(same_usage_limit_command_coverage(&base(codex(CHECKED), None), &base(codex("2026-09-03T12:00:00.000Z"), None)));
    assert!(!same_usage_limit_command_coverage(&base(codex(CHECKED), None), &base(json!([]), None)));
    let (vazio, falhou) = (base(json!([]), None), base(json!([]), Some("token expired")));
    assert!(!same_usage_limit_command_coverage(&vazio, &falhou));
    assert!(!same_usage_limit_command_coverage(&falhou, &vazio));
    assert!(same_usage_limit_command_coverage(&falhou, &base(json!([]), Some("still down"))));
}

#[test]
fn uso_externo_sem_inventar_poco_e_aviso_uma_vez() {
    let gerido = provider(json!({"usageLimits": {"checkedAt": CHECKED, "windows": [], "unavailable": {"reason": "unsupported", "message": "Track usage in ChatGPT."}, "externalUsage": {"label": "ChatGPT usage", "url": "https://chatgpt.com/#settings/Usage"}}}));
    let mut pessoal = gerido.clone();
    pessoal["instanceId"] = json!("personal");
    let aps = [ap("a", "A", json!({"providers": [gerido.clone(), pessoal]})), ap("b", "B", json!({"providers": [gerido]}))];
    assert_eq!(
        collect_external_usage_links(&aps),
        vec![LinkUsoExterno { label: "ChatGPT usage".into(), url: CHATGPT_USAGE_URL.into(), message: Some("Track usage in ChatGPT.".into()), accounts: vec!["codex on A".into(), "personal on A".into(), "codex on B".into()] }]
    );
    assert!(collect_limit_accounts(&aps).is_empty());
    assert!(collect_limit_notices(&aps).is_empty());
    let falhando = provider(json!({"usageLimits": {"checkedAt": CHECKED, "windows": [], "unavailable": {"reason": "probeFailed"}}}));
    let host = |e: &str| ap(e, "Host", json!({"providers": [falhando.clone()]}));
    assert_eq!(collect_limit_notices(&[host("a"), host("b"), host("c")]), ["Host · codex: Could not read limits."]);
    let sem_contas = ap("x", "X", json!({"providers": [], "usageLimitSources": [{"id": "h", "label": "Hub", "accounts": []}]}));
    assert_eq!(collect_limit_notices(&[sem_contas]), ["Hub: No accounts reported."]);
}

#[test]
fn compartilhamento_do_chatgpt_exige_metadado_verificado() {
    let codex = provider(json!({"auth": {"status": "authenticated", "type": "chatgpt"}}));
    assert!(!uses_chatgpt_sharing(Some(&codex)));
    let mut com = codex.clone();
    com["auth"]["subscriptionSharing"] = json!(true);
    assert!(uses_chatgpt_sharing(Some(&com)));
    let sem = provider(json!({"auth": {"status": "unauthenticated", "subscriptionSharing": true}}));
    assert!(!uses_chatgpt_sharing(Some(&sem)));
}

#[test]
fn textos_de_duracao_reinicio_e_creditos() {
    let h = 3_600_000.0;
    assert_eq!(format_duration(2.0 * 24.0 * h + 3.0 * h), "2d 3h");
    assert_eq!(format_duration(2.0 * h + 5.0 * 60_000.0), "2h 5m");
    assert_eq!(format_duration(-5.0), "0m");
    let w = janela(json!({}));
    assert_eq!(format_resets_in(&w, now(), "full").as_deref(), Some("resets in 2h 0m"));
    assert_eq!(format_resets_in(&w, now(), "in").as_deref(), Some("in 2h 0m"));
    assert_eq!(format_resets_in(&w, now(), "refill").as_deref(), Some("↻ 2h 0m"));
    assert_eq!(format_resets_in(&janela(json!({"resetsAt": "2026-09-03T12:00:30.000Z"})), now(), "full").as_deref(), Some("Resets momentarily"));
    assert_eq!(format_resets_in(&janela(json!({"resetsAt": "2026-09-03T11:00:00.000Z"})), now(), "full").as_deref(), Some("resets now"));
    assert_eq!(format_resets_in(&janela(json!({"resetsAt": null})), now(), "full"), None);
    let input = json!({"instanceId": "codex"});
    let c = reset_credit_choices(&json!({"availableCount": 1, "nextExpiresAt": "2026-09-04T12:00:00.000Z"}), &input, now(), false);
    assert_eq!(c[0].summary, "1 reset credit banked · next expires in 1d 0h");
    assert_eq!(reset_credit_choices(&json!({"availableCount": 3}), &input, now(), false)[0].summary, "3 reset credits banked");
    assert_eq!(reset_credit_choices(&json!({"availableCount": 3}), &input, now(), true)[0].summary, "3 banked");
    assert_eq!(reset_credit_choices(&json!({"availableCount": 0}), &input, now(), true)[0].summary, "No reset credits banked");
    let opcoes = json!({"availableCount": 2, "options": [{"creditId": "c1", "label": "Weekly reset", "description": "Clears the week.", "availableCount": 2, "expiresAt": "2026-09-03T14:00:00.000Z"}]});
    let o = reset_credit_choices(&opcoes, &input, now(), false);
    assert_eq!(o[0].summary, "Weekly reset · 2 left · expires in 2h 0m");
    assert_eq!(o[0].confirm_description, "Weekly reset: Clears the week. This cannot be undone.");
    assert_eq!(o[0].input, json!({"instanceId": "codex", "creditId": "c1"}));
    assert_eq!(o[0].action_label, "Use");
}
