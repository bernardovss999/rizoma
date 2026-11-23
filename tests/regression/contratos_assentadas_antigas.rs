// Prateleira de assentadas antigas: chave de contagem, fronteira entre ambientes, empate por id, antigas não carregadas e próximas páginas (porte de olderSettledThreads.test.ts, parte de lógica).
use std::collections::{BTreeMap, HashMap};

use crate::contratos::assentadas_antigas::*;
use crate::contratos::formato_uso::instant_iso;

const DAY: i64 = 24 * 60 * 60 * 1000;

fn older() -> OlderSettled {
    OlderSettled { before: instant_iso(50 * DAY), before_ms: 50 * DAY, counts: BTreeMap::from([("project-a".to_string(), 3)]) }
}

fn row(id: &str, settled_day: Option<i64>, created_day: i64, subagent: bool) -> LinhaAssentada {
    LinhaAssentada {
        id: id.into(),
        project_id: "project-a".into(),
        lineage: Linhagem { relationship_to_parent: subagent.then(|| "subagent".to_string()), side_chat: false },
        settled_override: settled_day.map(|_| "settled".to_string()),
        settled_at: settled_day.map(|d| d * DAY),
        created_at: created_day * DAY,
    }
}

fn key(threads: &[LinhaAssentada], removed: &[(&str, u64)]) -> String {
    let m: HashMap<String, u64> = removed.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    older_settled_count_key(threads, 50 * DAY, &m)
}

#[test]
fn chave_muda_em_todo_evento_que_muda_a_contagem() {
    let base = vec![row("kept-old", Some(10), 1, false), row("open", None, 60, false)];
    let start = key(&base, &[]);
    assert_ne!(key(&base, &[("x", 4)]), start);
    assert_ne!(key(&base, &[("x", 9)]), key(&base, &[("x", 4)]));
    let mut b = base.clone();
    b.push(row("woken", None, 5, false));
    assert_ne!(key(&b, &[]), start);
    assert_ne!(key(&[base[0].clone(), row("open", Some(20), 60, false)], &[]), start);
    let mut moved = base[0].clone();
    moved.project_id = "project-b".into();
    assert_ne!(key(&[moved, base[1].clone()], &[]), start);
}

#[test]
fn chave_fica_para_conversas_novas_e_subagentes() {
    let base = vec![row("kept-old", Some(10), 1, false), row("open", None, 60, false)];
    let start = key(&base, &[]);
    for extra in [row("new", None, 70, false), row("new-settled", Some(71), 70, false), row("child", None, 5, true)] {
        let mut b = base.clone();
        b.push(extra);
        assert_eq!(key(&b, &[]), start);
    }
}

fn pages(frontier: Option<Cursor>) -> OlderSettledPages {
    OlderSettledPages { reads: 0, frontier, status: StatusPaginas::Ready }
}
fn at(day: i64) -> String {
    instant_iso(day * DAY)
}
fn cur(day: i64, id: Option<&str>) -> Cursor {
    Cursor { settled_at: at(day), thread_id: id.map(String::from) }
}
fn env(p: OlderSettledPages) -> ShelfEnvironment {
    ShelfEnvironment { older: Some(older()), pages: p }
}
fn listed(r: &LinhaAssentada, f: &Option<Cursor>) -> bool {
    is_listed_settled_thread(&r.id, r.settled_at, f.as_ref())
}

#[test]
fn lista_na_fronteira_mais_alta_ainda_carregando() {
    let one = settled_shelf_frontier(&[env(pages(Some(Cursor { settled_at: older().before, thread_id: None })))]);
    assert!(listed(&row("recent", Some(60), 1, false), &one));
    assert!(!listed(&row("old", Some(30), 1, false), &one));
    let loaded = settled_shelf_frontier(&[env(pages(Some(cur(20, None))))]);
    assert!(listed(&row("old", Some(30), 1, false), &loaded));
    assert!(!listed(&row("older", Some(10), 1, false), &loaded));
    assert_eq!(settled_shelf_frontier(&[env(pages(None))]), None);
    assert_eq!(settled_shelf_frontier(&[ShelfEnvironment { older: None, pages: pages(None) }]), None);
}

#[test]
fn ambiente_carregando_segura_os_outros_e_falha_nao_segura() {
    let f = settled_shelf_frontier(&[env(pages(Some(cur(40, None)))), env(pages(Some(cur(20, None))))]);
    assert_eq!(f, Some(cur(40, None)));
    assert!(!listed(&row("b-loaded", Some(30), 1, false), &f));
    let mut falhou = pages(Some(cur(40, None)));
    falhou.status = StatusPaginas::Failed;
    assert_eq!(settled_shelf_frontier(&[env(falhou), env(pages(Some(cur(20, None))))]), Some(cur(20, None)));
}

#[test]
fn empate_na_hora_para_no_cursor_que_admite_menos() {
    let strict = pages(Some(cur(30, None)));
    let after_m = pages(Some(cur(30, Some("m"))));
    let after_k = pages(Some(cur(30, Some("k"))));
    let f = |a: &OlderSettledPages, b: &OlderSettledPages| settled_shelf_frontier(&[env(a.clone()), env(b.clone())]);
    assert_eq!(f(&strict, &after_m), after_m.frontier);
    assert_eq!(f(&after_m, &strict), after_m.frontier);
    assert_eq!(f(&after_m, &after_k), after_k.frontier);
    let fr = Some(cur(30, Some("m")));
    assert!(listed(&row("a", Some(30), 1, false), &fr));
    assert!(!listed(&row("z", Some(30), 1, false), &fr));
}

#[test]
fn conta_antigas_que_o_cliente_nao_tem_uma_vez() {
    let e = "env-a".to_string();
    let local = vec![(e.clone(), row("snoozed-old", Some(10), 1, false)), (e.clone(), row("paged-old", Some(20), 1, false)), (e.clone(), row("recent", Some(60), 1, false))];
    let todos = [OlderSettledScope { environment_id: e.clone(), project_ids: None }];
    assert_eq!(unloaded_older_settled_count(|_| Some(older()), &todos, &local), 1);
    let outro = [OlderSettledScope { environment_id: e.clone(), project_ids: Some(vec!["other".into()]) }];
    assert_eq!(unloaded_older_settled_count(|_| Some(older()), &outro, &local), 0);
    let dois = || OlderSettled { counts: BTreeMap::from([("project-a".to_string(), 10), ("project-b".to_string(), 10)]), ..older() };
    let mut b = row("b-old", Some(10), 1, false);
    b.project_id = "project-b".into();
    let escopo = [OlderSettledScope { environment_id: e.clone(), project_ids: Some(vec!["project-a".into(), "project-b".into()]) }];
    assert_eq!(unloaded_older_settled_count(|_| Some(dois()), &escopo, &[(e.clone(), row("a-old", Some(10), 1, false)), (e, b)]), 18);
}

#[test]
fn le_a_proxima_pagina_de_quem_segura_a_prateleira() {
    let full = |s: &str| OlderSettledPages { reads: 0, frontier: Some(Cursor { settled_at: s.into(), thread_id: Some("t".into()) }), status: StatusPaginas::Ready };
    let envs = BTreeMap::from([("env-a".to_string(), env(full("2026-01-10T00:00:00.000Z"))), ("env-b".to_string(), env(full("2026-01-20T00:00:00.000Z")))]);
    assert_eq!(wanted_older_settled_pages(&BTreeMap::new(), &envs, 9, 10), Some(BTreeMap::from([("env-b".to_string(), 1)])));
    let req = BTreeMap::from([("env-a".to_string(), 1)]);
    assert_eq!(wanted_older_settled_pages(&req, &envs, 34, 35), Some(BTreeMap::from([("env-a".to_string(), 1), ("env-b".to_string(), 1)])));
}

#[test]
fn espera_paginas_pendentes_e_para_em_pagina_curta() {
    let before = older().before;
    let full = |s: &str| OlderSettledPages { reads: 0, frontier: Some(Cursor { settled_at: s.into(), thread_id: Some("t".into()) }), status: StatusPaginas::Ready };
    let one = |p: OlderSettledPages| BTreeMap::from([("env-a".to_string(), env(p))]);
    let req = BTreeMap::from([("env-a".to_string(), 1)]);
    let mut pending = full(&before);
    pending.status = StatusPaginas::Pending;
    assert_eq!(wanted_older_settled_pages(&req, &one(pending), 0, 10), None);
    let mut done = full(&before);
    done.frontier = None;
    assert_eq!(wanted_older_settled_pages(&req, &one(done), 3, 10), None);
    assert_eq!(wanted_older_settled_pages(&req, &one(full(&before)), 10, 10), None);
    assert_eq!(wanted_older_settled_pages(&req, &one(full(&before)), 0, 0), None);
}

#[test]
fn escopos_em_ordem_estavel() {
    let s = sort_older_settled_scopes(&[
        OlderSettledScope { environment_id: "b".into(), project_ids: Some(vec!["z".into(), "a".into()]) },
        OlderSettledScope { environment_id: "a".into(), project_ids: None },
    ]);
    assert_eq!(s[0].environment_id, "a");
    assert_eq!(s[1].project_ids, Some(vec!["a".to_string(), "z".to_string()]));
    assert_eq!(OLDER_SETTLED_PAGE_SIZE, 25);
}
