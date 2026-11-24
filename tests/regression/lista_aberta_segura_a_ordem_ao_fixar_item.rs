// Linha fixada no menu aberto escorregava de sob o ponteiro; a ordem de abertura tem de valer.
use crate::contratos::ganchos::keep_order;
use crate::contratos::ganchos::with_arrived_keys;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn mantem_a_ordem_de_abertura_e_poe_novos_depois() {
    let key = |i: &String| i.clone();
    let order = s(&["a", "b", "c"]);
    assert_eq!(keep_order(&s(&["c", "d", "a"]), Some(&order), key), s(&["a", "c", "d"]));
    assert_eq!(keep_order(&s(&["c", "a"]), None, key), s(&["c", "a"]));
}

#[test]
fn linhas_que_chegam_depois_seguram_o_primeiro_lugar() {
    let order = with_arrived_keys(None, &s(&["b", "c"])).unwrap();
    assert_eq!(order, s(&["b", "c"]));
    assert_eq!(keep_order(&s(&["c", "b"]), Some(&order), |i: &String| i.clone()), s(&["b", "c"]));
    assert_eq!(with_arrived_keys(Some(&order), &s(&["b", "c"])), Some(order));
}

