// A lista lateral não separava threads adiadas/concluídas nem deixava fixar projeto ou filtrar por projeto (T3 sim).
use super::*;
use crate::t3::navegacao::Prefs;
use crate::threads::Thread;

fn thread(id: &str, project: &str, updated: &str) -> Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": id, "project": project, "created": updated, "updated": updated,
        "target": {"kind": "cli", "label": "Claude Code"}
    })).unwrap()
}

#[test]
fn adiadas_e_concluidas_descem_e_adiada_vencida_volta() {
    let now = 10_000_000_000u64;
    let mut a = thread("a", "p", "2026-11-22 10:00:00");
    let mut b = thread("b", "p", "2026-11-22 09:00:00");
    let mut c = thread("c", "p", "2026-11-22 08:00:00");
    let d = thread("d", "p", "2026-11-22 07:00:00");
    a.settled = true;
    b.snoozed_until = now + 1;
    c.snoozed_until = now - 1; // já acordou
    let list = vec![a, b, c, d];
    let g = groups_with(&list, Sort::Updated, "", &Prefs::default(), now);
    let ids: Vec<&str> = g[0].1.iter().map(|i| list[*i].id.as_str()).collect();
    assert_eq!(ids, ["c", "d", "b", "a"], "ativas, depois adiadas, depois concluídas");
}

#[test]
fn projeto_fixado_sobe_e_escopo_mostra_so_um() {
    let list = vec![thread("a", "x", "2026-11-22 10:00:00"), thread("b", "y", "2026-11-22 09:00:00")];
    let mut prefs = Prefs::default();
    assert_eq!(groups_with(&list, Sort::Updated, "", &prefs, 0)[0].0, "x");
    prefs.toggle_pin("y");
    assert_eq!(groups_with(&list, Sort::Updated, "", &prefs, 0)[0].0, "y");
    prefs.scope = "x".into();
    let g = groups_with(&list, Sort::Updated, "", &prefs, 0);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].0, "x");
}
