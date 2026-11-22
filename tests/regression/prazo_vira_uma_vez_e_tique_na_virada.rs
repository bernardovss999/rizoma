// Porte de clock.test.ts do T3: o prazo vira uma vez com um temporizador só (também além de 32 bits e pelo refresh), o tique cai na virada do segundo e o relógio do ambiente desconta só a latência.
use crate::contratos::relogio::*;

#[test]
fn prazo_vira_uma_vez_e_avisa_todos_com_um_temporizador() {
    let mut p = Prazos::default();
    assert!(!p.inscrever(Some(10_500), 10_000));
    assert!(!p.inscrever(Some(10_500), 10_000));
    assert_eq!(p.temporizadores(), 1);
    assert!(p.avancar(10_499).is_empty());
    assert!(!p.passou(Some(10_500), 10_499));
    assert_eq!(p.avancar(10_500), vec![10_500]);
    assert!(p.passou(Some(10_500), 10_500));
    assert_eq!(p.temporizadores(), 0);
}

#[test]
fn refresh_alcanca_o_temporizador_atrasado_e_avisa_todos() {
    let mut p = Prazos::default();
    p.inscrever(Some(2_000), 0);
    p.inscrever(Some(2_000), 0);
    assert_eq!(p.temporizadores(), 1);
    assert!(!p.conferir(Some(2_000), 0));
    // O relógio de parede pulou o prazo sem o temporizador disparar.
    assert!(!p.passou(Some(2_000), 5_000));
    assert!(p.conferir(Some(2_000), 5_000));
    assert!(p.passou(Some(2_000), 5_000));
    assert_eq!(p.temporizadores(), 0);
    assert!(!p.conferir(Some(2_000), 6_000), "vira uma vez só");
}

#[test]
fn prazo_alem_de_32_bits_e_reagendado_em_vez_de_disparar_cedo() {
    let mut p = Prazos::default();
    let prazo = MAX_ESPERA_MS + 1_000;
    p.inscrever(Some(prazo), 0);
    assert!(p.avancar(MAX_ESPERA_MS).is_empty());
    assert!(!p.passou(Some(prazo), MAX_ESPERA_MS));
    assert_eq!(p.avancar(MAX_ESPERA_MS + 1_000), vec![prazo]);
}

#[test]
fn ultimo_inscrito_saindo_para_o_temporizador_e_prazo_ausente_nunca_passa() {
    let mut p = Prazos::default();
    p.inscrever(Some(1_000), 0);
    p.sair(Some(1_000));
    assert_eq!(p.temporizadores(), 0);
    assert!(p.passou(Some(1_000), 1_000));
    assert!(!p.passou(None, i64::MAX));
    assert!(!p.inscrever(None, 0));
    assert_eq!(p.temporizadores(), 0);
}

#[test]
fn tique_do_segundo_vira_na_borda_do_relogio() {
    let mut t = Tique::segundos();
    t.inscrever(5_250);
    assert_eq!(t.valor(5_250), 5_000);
    assert_eq!(t.avancar(5_999, |_, _| {}), 0);
    assert_eq!(t.avancar(6_000, |_, _| {}), 1);
    assert_eq!(t.valor(6_000), 6_000);
    t.sair();
    assert_eq!(t.dispara_em, None);
}

#[test]
fn tique_para_se_o_inscrito_sai_no_aviso_e_mantem_um_se_ele_se_troca() {
    let mut t = Tique::segundos();
    t.inscrever(0);
    t.avancar(1_000, |t, _| t.sair());
    assert_eq!(t.dispara_em, None);

    let mut t = Tique::segundos();
    t.inscrever(0);
    t.avancar(1_000, |t, quando| {
        t.sair();
        t.inscrever(quando);
    });
    assert_eq!((t.inscritos, t.dispara_em), (1, Some(2_000)));
    t.sair();
    assert_eq!(t.dispara_em, None);
}

#[test]
fn minuto_iso_em_utc() {
    assert_eq!(minuto_iso(0), "1970-01-01T00:00");
    assert_eq!(minuto_iso(1_795_346_700_000), "2026-11-22T11:25");
    assert_eq!(espera_ate_a_virada(61_500, 60_000), 58_500);
}

#[test]
fn relogio_do_ambiente_desconta_so_a_latencia() {
    const HORA: i64 = 3_600_000;
    let mut r = RelogiosDosAmbientes::default();
    r.registrar("ahead", Some((HORA + 1_000) as f64), 900, 1_050);
    assert_eq!(r.no_servidor("ahead", 2_050), HORA + 2_000);
    r.registrar("behind", Some(1_000.0), HORA + 900, HORA + 1_050);
    assert_eq!(r.no_servidor("behind", HORA + 1_900), 2_000);
    r.registrar("synced", Some(5_000.0), 1_000, 9_000);
    assert_eq!(r.no_servidor("synced", 12_345), 12_345);
    r.registrar("ahead", None, 0, 0);
    assert_eq!(r.no_servidor("ahead", 7), 7);
}
