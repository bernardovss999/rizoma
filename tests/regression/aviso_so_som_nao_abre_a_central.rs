//! Bug: o modo "só som" caía no retorno antecipado e não tocava, e o aviso dentro do app não tinha canal.
#[test]
fn so_som_nao_abre_a_central_e_o_aviso_interno_fica_ligado() {
    let (sistema, som, no_app) = crate::desktop::ajustes::nucleo::canais_do_aviso("sound", true);
    assert!(!sistema);
    assert!(som);
    assert!(no_app);
    let (sistema, som, no_app) = crate::desktop::ajustes::nucleo::canais_do_aviso("notifications", false);
    assert!(sistema);
    assert!(!som);
    assert!(!no_app);
}
