// Foco entre áreas do workspace: F6/Shift+F6 em ciclo, área de conteúdo, memória por área, bloqueio por modal, pedido com prazo e gatilhos (lógica de workspaceFocus do T3).
use crate::contratos::foco_workspace::*;

fn areas() -> Vec<AreaFoco> {
    let mut v = vec![AreaFoco::nova("sidebar", 0), AreaFoco::nova("conversation", 1), AreaFoco::nova("composer", 2), AreaFoco::nova("panel", 3)];
    v[0].controles = vec!["nova".into(), "linha-1".into()];
    v[1].controles = vec!["copiar".into()];
    v[2].controles = vec!["entrada".into()];
    v[3].controles = vec!["aba".into(), "fechar".into()];
    v
}

fn area_de(f: &Option<Foco>) -> &str {
    &f.as_ref().unwrap().area
}

#[test]
fn f6_cicla_pelas_areas_visiveis_na_ordem() {
    let mut c = FocoWorkspace::default();
    let a = areas();
    assert_eq!(area_de(&c.mover(&a, 1, None, Some("composer"), Bloqueio::default())), "panel");
    assert_eq!(area_de(&c.mover(&a, 1, None, Some("panel"), Bloqueio::default())), "sidebar");
    assert_eq!(area_de(&c.mover(&a, -1, None, Some("sidebar"), Bloqueio::default())), "panel");
    assert_eq!(area_de(&c.mover(&a, 1, None, None, Bloqueio::default())), "sidebar", "sem área: a primeira");
    assert_eq!(area_de(&c.mover(&a, -1, None, None, Bloqueio::default())), "panel", "sem área: a última");
    let mut escondido = a.clone();
    escondido[3].visible = false;
    assert_eq!(area_de(&c.mover(&escondido, 1, None, Some("composer"), Bloqueio::default())), "sidebar");
    assert_eq!(area_de(&c.mover(&a, 1, Some("sidebar"), Some("panel"), Bloqueio::default())), "conversation", "de_area vence o foco");
    assert_eq!(c.mover(&[], 1, None, None, Bloqueio::default()), None);
}

#[test]
fn modal_ou_popup_com_foco_seguram_o_f6_mas_a_paleta_fechando_nao() {
    let mut c = FocoWorkspace::default();
    let a = areas();
    assert_eq!(c.mover(&a, 1, None, None, Bloqueio { modal_aberto: true, ..Default::default() }), None);
    assert_eq!(c.mover(&a, 1, None, None, Bloqueio { popup_com_foco: true, ..Default::default() }), None);
    assert!(c.mover(&a, 1, None, None, Bloqueio { popup_com_foco: true, so_a_paleta: true, ..Default::default() }).is_some());
    c.enfileirar_da_paleta(-1);
    assert_eq!(c.restaurar_da_paleta(), Some(-1));
    assert_eq!(c.restaurar_da_paleta(), None);
}

#[test]
fn conteudo_prefere_compositor_depois_prs_conversa_e_painel() {
    let c = FocoWorkspace::default();
    let mut a = areas();
    assert_eq!(area_de(&c.focar(&a, "content", true)), "composer");
    a[2].visible = false;
    assert_eq!(area_de(&c.focar(&a, "content", true)), "conversation");
    let mut prs = AreaFoco::nova("pull-requests", 5);
    prs.controles = vec!["filtro".into()];
    a.push(prs);
    assert_eq!(area_de(&c.focar(&a, "content", true)), "pull-requests");
    let so_painel = vec![areas()[3].clone()];
    assert_eq!(area_de(&c.focar(&so_painel, "content", true)), "panel");
    assert_eq!(c.focar(&a, "inexistente", true), None);
}

#[test]
fn volta_ao_controle_lembrado_por_area_mas_nao_na_conversa() {
    let mut c = FocoWorkspace::default();
    let a = areas();
    c.lembrar(&a[0], "linha-1");
    assert_eq!(c.focar(&a, "sidebar", true).unwrap().controle.as_deref(), Some("linha-1"));
    assert_eq!(c.focar(&a, "sidebar", false).unwrap().controle.as_deref(), Some("nova"));
    let mut sumiu = a.clone();
    sumiu[0].controles = vec!["nova".into()];
    assert_eq!(c.focar(&sumiu, "sidebar", true).unwrap().controle.as_deref(), Some("nova"));
    c.lembrar(&a[1], "antigo");
    assert_eq!(c.focar(&a, "conversation", true).unwrap().controle.as_deref(), Some("copiar"));
    // F6 a partir da última área lembrada.
    assert_eq!(area_de(&c.mover(&a, 1, None, None, Bloqueio::default())), "composer");
}

#[test]
fn memoria_separa_abas_e_guarda_no_maximo_64() {
    let mut c = FocoWorkspace::default();
    let mut aba1 = AreaFoco::nova("panel", 3);
    aba1.focus_key = Some("diff".into());
    aba1.controles = vec!["a".into(), "b".into()];
    let mut aba2 = aba1.clone();
    aba2.focus_key = Some("preview".into());
    c.lembrar(&aba1, "b");
    assert_eq!(c.lembrado(&aba2), None);
    for i in 0..64 {
        let mut x = AreaFoco::nova(&format!("x{i}"), i);
        x.controles = vec!["c".into()];
        c.lembrar(&x, "c");
    }
    assert_eq!(c.lembrado(&aba1), None, "a mais antiga saiu");
}

#[test]
fn pedido_espera_a_area_e_desiste_no_prazo_ou_com_entrada() {
    let mut c = FocoWorkspace::default();
    let mut a = areas();
    a[3].visible = false;
    c.pedir(PedidoFoco { area: "panel".into(), selector: None, restore: true }, 0);
    assert_eq!(c.versao_pedido, 1);
    assert_eq!(c.quadro(&a, 10), None);
    c.entrada_do_usuario();
    assert!(c.pedido_pendente().is_some(), "a entrada que fez o pedido não cancela");
    a[3].visible = true;
    assert_eq!(area_de(&c.quadro(&a, 50)), "panel");
    assert!(c.pedido_pendente().is_none());

    a[3].visible = false;
    c.pedir(PedidoFoco { area: "panel".into(), selector: None, restore: true }, 100);
    assert_eq!(c.quadro(&a, 100 + PRAZO_PEDIDO_MS), None);
    assert!(c.pedido_pendente().is_none(), "desistiu no prazo");

    c.pedir(PedidoFoco { area: "panel".into(), selector: None, restore: true }, 0);
    c.fim_da_entrada_atual();
    c.entrada_do_usuario();
    assert!(c.pedido_pendente().is_none(), "nova entrada cancela");

    a[3].visible = true;
    c.pedir(PedidoFoco { area: "panel".into(), selector: Some("fechar".into()), restore: true }, 0);
    assert_eq!(c.quadro(&a, 1), Some(Foco { area: "panel".into(), controle: Some("fechar".into()) }));
    c.pedir_conteudo(0);
    assert_eq!(area_de(&c.quadro(&a, 1)), "composer");
    c.pedir(PedidoFoco { area: "panel".into(), selector: None, restore: true }, 0);
    c.mover(&a, 1, None, None, Bloqueio::default());
    assert!(c.pedido_pendente().is_none(), "F6 cancela o pedido");
}

#[test]
fn gatilhos_do_painel_e_da_rota() {
    assert!(painel_aberto_pede_foco(true, false, true, None, Some("diff")));
    assert!(painel_aberto_pede_foco(true, true, true, Some("diff"), Some("preview")));
    assert!(!painel_aberto_pede_foco(true, true, true, Some("diff"), Some("diff")));
    assert!(!painel_aberto_pede_foco(false, false, true, None, Some("diff")));
    assert!(!painel_aberto_pede_foco(true, true, false, Some("diff"), None));
    assert!(rota_pede_foco_em_prs(Some("/"), "/pull-requests"));
    assert!(rota_pede_foco_em_prs(None, "/pull-requests"));
    assert!(!rota_pede_foco_em_prs(Some("/pull-requests"), "/pull-requests"));
}
