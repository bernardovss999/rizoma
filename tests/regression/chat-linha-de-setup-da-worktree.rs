// A linha de setup da worktree na conversa: fases, etapas e o snapshot gravado.
use super::{EstadoEtapa, EtapaId, FaseSetup, linha_do_setup, setup_da_conversa, titulo_do_setup};

#[test]
fn worktree_pronta_mostra_a_linha_e_o_ramo() {
    let setup = setup_da_conversa("feature", r"C:\repo\nome-rizoma-worktrees\abc", None).unwrap();
    assert_eq!(setup.fase, FaseSetup::Pronta);
    assert_eq!(titulo_do_setup(&setup), "Worktree pronta");
    assert!(linha_do_setup(&setup).detalhe.contains("feature"));
    assert!(setup.etapas.iter().any(|e| e.id == EtapaId::Script && e.estado == EstadoEtapa::Pulada));
    assert!(setup_da_conversa("", r"C:\repo\src", None).is_none());
}

#[test]
fn snapshot_em_andamento_e_script_que_falhou() {
    let cru = serde_json::json!({
        "phase": "running",
        "branch": "feat",
        "stages": [
            {"id": "fetch", "status": "done"},
            {"id": "setup-script", "status": "failed", "detail": "npm falhou"}
        ]
    });
    let setup = setup_da_conversa("", "", Some(&serde_json::json!({"worktree_setup": cru}))).unwrap();
    assert_eq!(setup.fase, FaseSetup::Rodando);
    assert_eq!(titulo_do_setup(&setup), "Preparando a worktree…");
    assert_eq!(setup.etapas[1].estado, EstadoEtapa::Falhou);
    let mut pronta = setup;
    pronta.fase = FaseSetup::Pronta;
    assert_eq!(titulo_do_setup(&pronta), "Worktree pronta, o script de setup falhou");
    pronta.fase = FaseSetup::Cancelada;
    assert_eq!(titulo_do_setup(&pronta), "Setup da worktree cancelado");
    pronta.fase = FaseSetup::Falhou;
    assert_eq!(titulo_do_setup(&pronta), "O setup da worktree falhou");
    assert_eq!(super::rotulo_etapa(EtapaId::Fetch), "Buscar o ramo base");
}
