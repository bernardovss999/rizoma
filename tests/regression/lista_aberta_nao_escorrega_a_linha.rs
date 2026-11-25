// Porte de useOrderWhileOpen.test.ts, useWorkspaceMutationRefresh e useResizableWidth do T3: a linha não escorrega com a lista aberta, a releitura é uma por mutação e o clique parado não grava largura.
use crate::contratos::ganchos::*;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn mantem_a_ordem_de_abertura_e_poe_os_novos_depois() {
    let key = |item: &String| item.clone();
    // "c" foi fixado e subiu; "d" chegou depois de abrir; "b" sumiu.
    assert_eq!(keep_order(&s(&["c", "d", "a"]), Some(&s(&["a", "b", "c"])), key), s(&["a", "c", "d"]));
    assert_eq!(keep_order(&s(&["c", "a"]), None, key), s(&["c", "a"]));
}

#[test]
fn linhas_que_chegam_depois_seguram_o_primeiro_lugar() {
    let order = with_arrived_keys(None, &s(&["b", "c"])).unwrap();
    assert_eq!(order, s(&["b", "c"]));
    assert_eq!(keep_order(&s(&["c", "b"]), Some(&order), |i: &String| i.clone()), s(&["b", "c"]));
    assert_eq!(with_arrived_keys(Some(&order), &s(&["b", "c"])), None, "nada novo devolve a mesma ordem");

    let mut ordem = OrdemAoAbrir::default();
    assert_eq!(ordem.aplicar(&s(&["a", "b"]), |i: &String| i.clone(), true), s(&["a", "b"]));
    assert_eq!(ordem.aplicar(&s(&["b", "a", "z"]), |i: &String| i.clone(), true), s(&["a", "b", "z"]));
    // Fechar esquece; ao reabrir vale a ordem nova.
    assert_eq!(ordem.aplicar(&s(&["b", "a"]), |i: &String| i.clone(), false), s(&["b", "a"]));
    assert_eq!(ordem.aplicar(&s(&["b", "a"]), |i: &String| i.clone(), true), s(&["b", "a"]));
}

// Porte de useRelativeTimeState/timestampFormat: o rótulo relativo só muda na virada da unidade.
#[test]
fn tempo_relativo_muda_so_na_virada_da_unidade() {
    let at = 1_000_000;
    assert_eq!(relative_time_elapsed_ms(at, at + 59_999), 0);
    assert_eq!(relative_time_elapsed_ms(at, at + 61_000), 60_000);
    assert_eq!(relative_time_elapsed_ms(at, at + 2 * 3_600_000 + 5 * 60_000), 2 * 3_600_000);
    assert_eq!(relative_time_elapsed_ms(at + 10, at), 0, "relógio atrasado não fica negativo");
    assert_eq!(ms_until_relative_time_change(at, at + 30_000), 30_000);
    assert_eq!(ms_until_relative_time_change(at, at + 3_600_000 + 1), 3_600_000 - 1);
    assert_eq!(ms_until_relative_time_change(at, at + 40 * 86_400_000 + 5), 86_400_000 - 5);
    assert_eq!(format_relative_elapsed(59_000).label, "agora mesmo");
    assert_eq!(format_relative_elapsed(5 * 60_000).label, "há 5 min");
    assert_eq!(format_relative_elapsed(3 * 3_600_000).value, "3 h");
    assert_eq!(format_relative_elapsed(49 * 3_600_000).label, "há 2 d");
    assert_eq!(relative_time_state(None, 0), EstadoTempoRelativo::Missing);
    assert_eq!(relative_time_state(Some(0), 0), EstadoTempoRelativo::Invalid);
    assert!(matches!(relative_time_state(Some(at), at + 120_000), EstadoTempoRelativo::Relative(t) if t.label == "há 2 min"));
}
