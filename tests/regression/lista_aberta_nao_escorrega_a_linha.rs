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

#[test]
fn rele_uma_vez_por_mutacao_nova_da_pasta() {
    let mut r = RefreshPorMutacao::default();
    assert!(!r.deve_reler(true, "diff", None));
    assert!(r.deve_reler(true, "diff", Some("m1")));
    assert!(!r.deve_reler(true, "diff", Some("m1")));
    assert!(r.deve_reler(true, "arquivos", Some("m1")), "outro recurso é outro token");
    assert!(!r.deve_reler(false, "diff", Some("m2")));
    assert!(r.deve_reler(true, "diff", Some("m2")));
    assert_eq!(workspace_mutation_refresh_token("a", Some("b")).as_deref(), Some("a\u{0}b"));
}

#[test]
fn largura_segue_a_padrao_ate_um_arrasto_de_verdade() {
    let mut painel = LarguraRedimensionavel { default_width: 320.0, min: 240.0, max: 560.0, salva: None };
    assert_eq!(painel.width(), 320.0);
    painel.default_width = 360.0;
    assert_eq!(painel.width(), 360.0, "sem largura escolhida, a padrão responde");

    // Clique parado (até 2 px): não grava.
    let mut clique = painel.begin(100.0, Borda::Direita);
    clique.mover(101.5);
    assert!(!painel.concluir(clique.finish(true, Some(101.5))));
    assert_eq!(painel.salva, None);

    // Borda esquerda: arrastar para a esquerda alarga; os limites seguram.
    let mut arraste = painel.begin(500.0, Borda::Esquerda);
    arraste.mover(400.0);
    assert_eq!(arraste.width, 460.0);
    arraste.mover(0.0);
    assert_eq!(arraste.width, 560.0);
    arraste.refresh(Some(Limites { min: 240.0, max: 500.0 }));
    assert_eq!(arraste.width, 500.0);
    assert!(painel.concluir(arraste.finish(true, None)));
    assert_eq!(painel.width(), 500.0);

    // Cancelar não grava; largura inválida volta à padrão.
    let arraste = painel.begin(0.0, Borda::Direita);
    assert!(!painel.concluir(arraste.finish(false, Some(90.0))));
    assert_eq!(painel.clamp(f32::NAN), 360.0);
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
