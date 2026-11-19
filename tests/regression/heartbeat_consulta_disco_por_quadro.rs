// O heartbeat do turno chamava `metadata` em `app` a cada quadro. Dentro de 2 s a segunda chamada não relê nem regrava.
#[test]
fn heartbeat_nao_consulta_o_disco_de_novo_antes_de_dois_segundos() {
    let dir = std::env::temp_dir().join(format!("rizoma-batida-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let remote = crate::runner::Remote::for_test(dir.clone());
    remote.heartbeat();
    assert!(dir.join("app").is_file());
    std::fs::remove_file(dir.join("app")).unwrap();
    remote.heartbeat();
    assert!(!dir.join("app").exists(), "a segunda chamada, ainda dentro de 2 s, não pode ir ao disco");
    let _ = remote;
    let _ = std::fs::remove_dir_all(&dir);
}
