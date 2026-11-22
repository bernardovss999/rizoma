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

// A busca da barra lateral não mostrava o trecho da mensagem que casou (T3: ThreadSearchMatch).
#[test]
fn busca_mostra_trecho_da_mensagem_com_reticencias() {
    let mut t = thread("a", "p", "2026-11-22 10:00:00");
    t.title = "Outro assunto".into();
    t.messages = serde_json::from_value(serde_json::json!([{"role": "user", "text": "Vamos conversar sobre o Orçamento do segundo trimestre com calma e atenção total", "at": "x"}])).unwrap();
    let snip = snippet(&t, "orcamento").unwrap();
    assert!(snip.contains("Orçamento") && snip.starts_with('…') && snip.ends_with('…'), "{snip}");
    t.title = "Orçamento".into();
    assert!(snippet(&t, "orcamento").is_none());
    assert!(snippet(&t, "").is_none());
}

// O menu da thread não tinha "Copiar a conversa": o texto leva título e papéis e pula mensagens vazias.
#[test]
fn copiar_a_conversa_leva_titulo_e_papeis() {
    use crate::threads::{Message, Role};
    let msg = |role, text: &str| Message { role, text: text.into(), ..Default::default() };
    let mut t = thread("x", "p", "2026-11-22 10:00:00");
    t.title = "Casa".into();
    t.messages = vec![msg(Role::User, " oi "), msg(Role::Agent, ""), msg(Role::Agent, "olá")];
    assert_eq!(super::conversation_text(&t), "# Casa\n\n## Você\noi\n\n## Rizoma\nolá\n");
}

// Apagar a thread aberta fechava tudo; o T3 abre a seguinte (ou a anterior) que sobrou.
#[test]
fn apagar_a_aberta_cai_na_seguinte_ou_na_anterior() {
    let order: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
    let del = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(super::fallback_after_delete(&order, &del(&["b"]), "b").as_deref(), Some("c"));
    assert_eq!(super::fallback_after_delete(&order, &del(&["d"]), "d").as_deref(), Some("c"));
    assert_eq!(super::fallback_after_delete(&order, &del(&["b", "c", "d"]), "c").as_deref(), Some("a"));
    assert_eq!(super::fallback_after_delete(&order, &del(&["a", "b", "c", "d"]), "b"), None);
    assert_eq!(super::fallback_after_delete(&order, &del(&["x"]), "x"), None);
}

// O menu da thread não tinha "Gerar o título de novo": sai do primeiro pedido do usuário.
#[test]
fn titulo_novo_vem_do_primeiro_pedido_do_usuario() {
    use crate::threads::{Message, Role};
    let msg = |role, text: &str| Message { role, text: text.into(), ..Default::default() };
    let mut t = thread("x", "p", "2026-11-22 10:00:00");
    t.messages = vec![msg(Role::Agent, "oi"), msg(Role::User, "   "), msg(Role::User, "Monte o orçamento da reforma da cozinha com três opções de piso")];
    let title = super::regenerated_title(&t).expect("título");
    assert!(title.to_lowercase().contains("orçamento") || title.to_lowercase().contains("orcamento"), "{title}");
    t.messages.clear();
    assert_eq!(super::regenerated_title(&t), None);
}
