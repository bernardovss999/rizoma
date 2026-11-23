// Estado das issues e lista da tela: página de continuação, paginador de comentários antigos, listas e candidatos mesclados, cursores por host, agrupamento e escopos de filtro (porte de state/issues.test.ts e issueList.test.ts).
use crate::contratos::issues_estado::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

fn entry(key: &str, extra: Value) -> Value {
    let mut e = json!({
        "tracker": "github", "host": "github.com", "scope": "acme/app", "displayKey": format!("#{key}"),
        "title": format!("Issue {key}"), "url": format!("https://github.com/acme/app/issues/{key}"),
        "author": null, "state": {"category": "open", "name": "open"},
        "createdAt": "2026-10-01T00:00:00.000Z", "updatedAt": "2026-10-01T00:00:00.000Z", "closedAt": null,
        "assignees": [], "labels": [], "commentCount": 0, "projectId": "project-1", "projectTitle": "App", "key": key
    });
    for (k, v) in extra.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

fn keys(v: &[Value]) -> Vec<String> {
    v.iter().map(|e| e["key"].as_str().unwrap().to_string()).collect()
}

#[test]
fn mantem_linhas_de_outros_escopos_e_ordena_por_atualizacao() {
    let held = vec![entry("1", json!({"updatedAt": "2026-10-03T00:00:00.000Z"})), entry("9", json!({"scope": "acme/other", "updatedAt": "2026-10-02T00:00:00.000Z"}))];
    let page = vec![entry("2", json!({"updatedAt": "2026-10-04T00:00:00.000Z"}))];
    assert_eq!(keys(&merge_issue_list_page(&held, &page)), ["2", "1", "9"]);
}

#[test]
fn linha_repetida_troca_pelas_palavras_novas() {
    let merged = merge_issue_list_page(&[entry("1", json!({"title": "Old title"}))], &[entry("1", json!({"title": "New title", "state": {"category": "closed", "name": "closed"}}))]);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0]["title"], "New title");
    assert_eq!(merged[0]["state"]["category"], "closed");
}

#[test]
fn chave_sem_caixa_no_host_e_escopo_e_exata_na_chave() {
    assert_eq!(issue_entry_key(&entry("1", json!({"host": "GitHub.com", "scope": "Acme/App"}))), issue_entry_key(&entry("1", json!({}))));
    assert_ne!(issue_entry_key(&entry("ENG-1", json!({}))), issue_entry_key(&entry("eng-1", json!({}))));
}

fn comment(id: &str) -> Value {
    json!({"id": id, "author": null, "body": id, "createdAt": "2026-10-01T00:00:00.000Z", "url": null})
}

fn ids(v: &VistaComentarios) -> Vec<String> {
    v.comments.iter().map(|c| c["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn paginas_antigas_sobrevivem_a_atualizacao_que_falha() {
    let detalhe = DetalheComentarios { comments: vec![comment("newest")], comments_cursor: Some("first".into()) };
    let mut p = PaginadorComentarios::novo();
    let b = p.comeca_pagina(Some(&detalhe), false).unwrap();
    assert_eq!(b.cursor, "first");
    p.termina_pagina(b, Ok((vec![comment("older")], None)));
    assert!(p.comeca_atualizacao());
    // A leitura falhou: o detalhe anterior continua (previousSuccess).
    p.termina_atualizacao(false);
    assert_eq!(ids(&p.vista(Some(&detalhe), false)), ["older", "newest"]);
}

#[test]
fn atualizacao_que_chega_derruba_paginas_inclusive_a_em_curso_e_pausa_a_paginacao() {
    let detalhe = DetalheComentarios { comments: vec![comment("newest")], comments_cursor: Some("first-page".into()) };
    let pagina = || Ok((vec![comment("older"), comment("newest")], Some("second-page".to_string())));
    let mut cursores = vec![];
    let mut p = PaginadorComentarios::novo();
    let b = p.comeca_pagina(Some(&detalhe), false).unwrap();
    cursores.push(b.cursor.clone());
    p.termina_pagina(b, pagina());
    assert_eq!(ids(&p.vista(Some(&detalhe), false)), ["older", "newest"]);

    let em_curso = p.comeca_pagina(Some(&detalhe), false).unwrap();
    assert!(p.comeca_atualizacao());
    p.termina_pagina(em_curso, pagina());
    // Com a atualização em curso não se pagina.
    assert!(p.comeca_pagina(Some(&detalhe), false).is_none());
    assert!(!p.vista(Some(&detalhe), false).can_load_older);
    p.termina_atualizacao(true);
    assert_eq!(ids(&p.vista(Some(&detalhe), false)), ["newest"]);
    let b = p.comeca_pagina(Some(&detalhe), false).unwrap();
    cursores.push(b.cursor.clone());
    p.termina_pagina(b, pagina());
    assert_eq!(cursores, ["first-page", "first-page"]);
    assert_eq!(ids(&p.vista(Some(&detalhe), false)), ["older", "newest"]);
}

#[test]
fn descarta_paginas_carregadas_e_tardias_depois_de_atualizar_detalhe_igual() {
    let detalhe = DetalheComentarios { comments: vec![comment("newest")], comments_cursor: Some("first".into()) };
    let mut p = PaginadorComentarios::novo();
    let b = p.comeca_pagina(Some(&detalhe), false).unwrap();
    p.termina_pagina(b, Ok((vec![comment("older")], Some("second".into()))));
    let em_curso = p.comeca_pagina(Some(&detalhe), false).unwrap();
    assert_eq!(em_curso.cursor, "second");
    assert!(p.comeca_atualizacao());
    p.termina_atualizacao(true);
    let depois = p.vista(Some(&detalhe), false);
    p.termina_pagina(em_curso, Ok((vec![comment("oldest")], None)));
    assert_eq!(ids(&depois), ["newest"]);
    let assentado = p.vista(Some(&detalhe), false);
    assert_eq!(ids(&assentado), ["newest"]);
    assert_eq!(assentado.next_cursor.as_deref(), Some("first"));
    assert!(assentado.can_load_older);
}

#[test]
fn repete_so_escopos_que_falharam_e_nao_recarregam() {
    let estados: Vec<Leitura<Value>> = vec![
        Leitura::Falha { erro: "a".into(), anterior: None, waiting: false },
        Leitura::Falha { erro: "b".into(), anterior: None, waiting: true },
        Leitura::Sucesso { valor: json!({"labels": [], "assignees": [], "truncated": false}), waiting: false },
    ];
    let alvos = [0usize, 1, 2];
    let repetir = alvos_para_repetir(&alvos, |i| estados[*i].clone());
    assert_eq!(repetir, vec![&0]);
}

#[test]
fn candidatos_mesclados_nomeiam_cada_um_uma_vez_em_ordem() {
    let estados = [
        Leitura::Sucesso { valor: json!({"labels": [{"name": "bug"}, {"name": "UI"}], "assignees": [{"login": "zoe"}], "truncated": false}), waiting: false },
        Leitura::Sucesso { valor: json!({"labels": [{"name": "bug", "color": "x"}, {"name": "api"}], "assignees": [{"login": "ana"}], "truncated": true}), waiting: true },
        Leitura::Falha { erro: "rate limited".into(), anterior: None, waiting: false },
    ];
    let alvos = [0usize, 1, 2];
    let m = merged_issue_candidates(&alvos, |i| estados[*i].clone());
    let nomes: Vec<&str> = m.labels.iter().map(|l| l["name"].as_str().unwrap()).collect();
    assert_eq!(nomes, ["api", "bug", "UI"]);
    assert!(m.labels[1].get("color").is_none());
    let logins: Vec<&str> = m.assignees.iter().map(|l| l["login"].as_str().unwrap()).collect();
    assert_eq!(logins, ["ana", "zoe"]);
    assert!(m.truncated && m.is_pending);
    assert_eq!(m.error.as_deref(), Some("rate limited"));
}

#[test]
fn lista_mesclada_e_atualizacao_do_ambiente_escrito() {
    let alvos = vec![("env-1".to_string(), json!({"q": 1})), ("env-2".to_string(), json!({"q": 1}))];
    let m = merged_issue_list(&alvos, |env, _| {
        if env == "env-1" {
            Leitura::Falha { erro: "boom".into(), anterior: Some(1), waiting: false }
        } else {
            Leitura::Sucesso { valor: 2, waiting: true }
        }
    });
    assert_eq!(m.answers, vec![("env-1".to_string(), 1), ("env-2".to_string(), 2)]);
    assert_eq!(m.error.as_deref(), Some("boom"));
    assert!(m.is_pending);
    let abertas = vec![alvos.clone(), vec![("env-2".to_string(), json!({"q": 2}))]];
    let alvo = alvos_do_ambiente(&abertas, "env-2");
    assert_eq!(alvo.len(), 2);
    assert!(alvo.iter().all(|(e, _)| e == "env-2"));
}

// --- issueList ---

fn answer(extra: Value) -> Arc<Value> {
    let mut a = json!({"viewers": {}, "trackers": [], "entries": [], "errors": [], "nextCursors": {}});
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    Arc::new(a)
}

fn hold(first: Arc<Value>) -> PaginaMantida {
    hold_issue_pages(&[("env-1".into(), first)], &BTreeMap::new()).remove(0).1
}

fn api_entry(key: &str, extra: Value) -> Value {
    let mut e = entry(key, json!({"scope": "acme/api", "projectId": "api", "projectTitle": "api", "url": format!("https://github.com/acme/api/issues/{key}")}));
    for (k, v) in extra.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

fn mapa(v: Value) -> BTreeMap<String, String> {
    v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect()
}

fn mensagens(p: &PaginaMantida) -> Vec<String> {
    p.errors.iter().map(|e| e["message"].as_str().unwrap().to_string()).collect()
}

#[test]
fn erro_da_continuacao_some_quando_repetir_os_mesmos_cursores_funciona() {
    let failure = json!({"projectId": "api", "projectTitle": "api", "message": "rate limited"});
    let first_failure = json!({"projectId": "web", "projectTitle": "web", "message": "boom"});
    let cursors = json!({"github.com acme/api": "c1", "linear.app ENG": "l1"});
    let c = mapa(cursors.clone());
    let first = hold(answer(json!({"errors": [first_failure], "nextCursors": cursors})));
    let failed = continue_issue_page(&first, Ok(&answer(json!({"errors": [failure], "nextCursors": cursors}))), Some(&c));
    assert_eq!(mensagens(&failed), ["boom", "rate limited"]);
    let retried = continue_issue_page(&failed, Ok(&answer(json!({"entries": [api_entry("2", json!({}))]}))), Some(&c));
    // A falha da primeira página não tem cursor: nenhuma continuação a repetiu.
    assert_eq!(mensagens(&retried), ["boom"]);
}

#[test]
fn so_os_cursores_pedidos_andam_e_os_erros_dos_outros_ficam() {
    let failure = json!({"projectId": "api", "projectTitle": "api", "message": "rate limited"});
    let cursors = mapa(json!({"github.com acme/api": "c1", "linear.app ENG": "l1"}));
    let first = hold(answer(json!({"nextCursors": {"github.com acme/api": "c1", "linear.app ENG": "l1"}})));
    let linear = issue_cursors_for_host(&cursors, "linear.app");
    assert_eq!(linear, mapa(json!({"linear.app ENG": "l1"})));
    let linear_failed = continue_issue_page(&first, Ok(&answer(json!({"errors": [failure], "nextCursors": {"linear.app ENG": "l1"}}))), Some(&linear));
    let github = issue_cursors_for_host(&linear_failed.next_cursors, "github.com");
    let next = continue_issue_page(&linear_failed, Ok(&answer(json!({"entries": [api_entry("2", json!({}))], "nextCursors": {"github.com acme/api": "c2"}}))), Some(&github));
    assert_eq!(next.next_cursors, mapa(json!({"github.com acme/api": "c2", "linear.app ENG": "l1"})));
    assert_eq!(next.errors, vec![failure]);
    let done = continue_issue_page(&next, Ok(&answer(json!({}))), Some(&issue_cursors_for_host(&next.next_cursors, "github.com")));
    assert_eq!(done.next_cursors, mapa(json!({"linear.app ENG": "l1"})));
}

#[test]
fn falha_de_carregar_mais_mantem_linhas_e_diz_por_que() {
    let first = hold(answer(json!({"entries": [api_entry("1", json!({}))], "nextCursors": {"github.com acme/api": "c1"}})));
    let falhou = continue_issue_page(&first, Err("offline"), None);
    assert_eq!(falhou.more_failure.as_deref(), Some("offline"));
    assert_eq!(falhou.entries.len(), 1);
    // Uma primeira página nova (outra resposta) esquece as continuações; a mesma resposta as mantém.
    let mut pages = BTreeMap::new();
    pages.insert("env-1".to_string(), falhou.clone());
    let mesma = hold_issue_pages(&[("env-1".into(), falhou.answer.clone())], &pages);
    assert_eq!(mesma[0].1.more_failure.as_deref(), Some("offline"));
    let nova = hold_issue_pages(&[("env-1".into(), answer(json!({})))], &pages);
    assert_eq!(nova[0].1.more_failure, None);
}

fn tracker(extra: Value) -> Value {
    let mut t = json!({"tracker": "linear", "host": "linear.app", "projectCount": 1, "capabilities": {"labels": true, "assignees": true}, "configured": true, "detail": null});
    for (k, v) in extra.as_object().unwrap() {
        t[k] = v.clone();
    }
    t
}

fn linear_row(key: &str) -> Value {
    api_entry(key, json!({"tracker": "linear", "host": "linear.app", "scope": "ENG"}))
}

#[test]
fn oferece_escopo_de_rastreador_avulso_pelas_linhas_listadas() {
    let held = vec![("env-1".to_string(), hold(answer(json!({"trackers": [tracker(json!({}))], "entries": [linear_row("ENG-1"), linear_row("ENG-2")]}))))];
    assert_eq!(issue_filter_scopes(&held, &[]), vec![("env-1".to_string(), json!({"projectId": "api", "tracker": "linear", "host": "linear.app", "scope": "ENG"}))]);
}

#[test]
fn oferece_escopo_que_a_resposta_nomeia_quando_a_busca_nao_acha_nada() {
    let scope = json!({"projectId": "api", "tracker": "linear", "host": "linear.app", "scope": "ENG"});
    let held = vec![("env-1".to_string(), hold(answer(json!({"trackers": [tracker(json!({}))], "entries": [], "scopes": [scope.clone()]}))))];
    assert_eq!(issue_filter_scopes(&held, &[]), vec![("env-1".to_string(), scope)]);
}

#[test]
fn pula_rastreador_que_nao_pode_ser_lido() {
    let held = vec![("env-1".to_string(), hold(answer(json!({"trackers": [tracker(json!({"configured": false}))], "entries": [linear_row("ENG-1")]}))))];
    assert!(issue_filter_scopes(&held, &[]).is_empty());
}

#[test]
fn oferece_o_escopo_do_repositorio_do_projeto() {
    use crate::contratos::registro_controle::Identidade;
    let gh = tracker(json!({"tracker": "github", "host": "github.com"}));
    let held = vec![("env-1".to_string(), hold(answer(json!({"trackers": [gh]}))))];
    let projeto = ProjetoAmbiente {
        id: "api".into(),
        environment_id: "env-1".into(),
        repository_identity: Some(Identidade { canonical_key: Some("github.com/acme/api".into()), provider: Some("github".into()), display_name: Some("acme/api".into()), ..Default::default() }),
    };
    assert_eq!(issue_filter_scopes(&held, &[projeto]), vec![("env-1".to_string(), json!({"projectId": "api", "tracker": "github", "host": "github.com", "scope": "acme/api"}))]);
}

#[test]
fn issue_aparece_uma_vez_com_dois_ambientes_no_mesmo_repositorio() {
    let github = tracker(json!({"tracker": "github", "host": "github.com"}));
    let page = answer(json!({"trackers": [github.clone()], "entries": [api_entry("1", json!({})), api_entry("2", json!({}))]}));
    let outro = answer(json!({"trackers": [github], "entries": [api_entry("1", json!({"projectId": "other"})), api_entry("2", json!({"projectId": "other"}))]}));
    let held = hold_issue_pages(&[("env-1".into(), page), ("env-2".into(), outro)], &BTreeMap::new());
    let grupos = group_issues(&held, "", &[], "updated");
    let chaves: Vec<&str> = grupos[0].rows.iter().map(|r| r["displayKey"].as_str().unwrap()).collect();
    assert_eq!(chaves, ["#1", "#2"]);
    assert_eq!(grupos[0].rows[0]["environmentId"], "env-1");
}

#[test]
fn mesmas_chaves_de_dois_espacos_do_linear_ficam_separadas() {
    let linear = tracker(json!({}));
    let no_espaco = |w: &str| answer(json!({"trackers": [linear.clone()], "entries": [linear_row("ENG-1").as_object().map(|o| { let mut o = o.clone(); o.insert("url".into(), json!(format!("https://linear.app/{w}/issue/ENG-1"))); Value::Object(o) }).unwrap()]}));
    let held = hold_issue_pages(&[("env-1".into(), no_espaco("acme")), ("env-2".into(), no_espaco("globex"))], &BTreeMap::new());
    let grupos = group_issues(&held, "", &[], "updated");
    let urls: Vec<&str> = grupos[0].rows.iter().map(|r| r["url"].as_str().unwrap()).collect();
    assert_eq!(urls, ["https://linear.app/acme/issue/ENG-1", "https://linear.app/globex/issue/ENG-1"]);
}

#[test]
fn busca_local_quando_o_rastreador_nao_busca_e_mais_paginas_por_ambiente() {
    let gh = tracker(json!({"tracker": "github", "host": "github.com", "capabilities": {"labels": true, "assignees": true, "search": false}}));
    let page = answer(json!({
        "trackers": [gh],
        "entries": [api_entry("1", json!({"title": "Crash on start"})), api_entry("2", json!({"title": "Docs"}))],
        "nextCursors": {"github.com acme/api": "c1"}
    }));
    let held = hold_issue_pages(&[("env-1".into(), page)], &BTreeMap::new());
    let g = group_issues(&held, "crash", &[], "updated");
    assert_eq!(g[0].rows.len(), 1);
    assert_eq!(g[0].more, ["env-1"]);
    let por_criacao = issue_order_key("created");
    assert!(por_criacao(&api_entry("1", json!({"createdAt": "2026-10-02T00:00:00.000Z"}))) > por_criacao(&api_entry("2", json!({}))));
}
