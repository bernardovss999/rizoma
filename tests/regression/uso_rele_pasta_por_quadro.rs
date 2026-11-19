// A tela de Uso chamava `share_dir` a cada quadro e isso relia `uso-pasta.txt`. A pasta fica em memória até a pessoa trocar.
#[test]
fn pasta_de_uso_nao_relee_o_arquivo_a_cada_chamada() {
    let data = std::env::temp_dir().join(format!("rizoma-uso-pasta-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("uso-pasta.txt"), "D:\\uma").unwrap();
    assert_eq!(crate::ledger::share_dir(&data), std::path::PathBuf::from("D:\\uma"));
    std::fs::write(data.join("uso-pasta.txt"), "D:\\outra").unwrap();
    assert_eq!(crate::ledger::share_dir(&data), std::path::PathBuf::from("D:\\uma"));
    crate::ledger::set_share_dir(&data, "D:\\trocada").unwrap();
    assert_eq!(crate::ledger::share_dir(&data), std::path::PathBuf::from("D:\\trocada"));
    let _ = std::fs::remove_dir_all(&data);
}
