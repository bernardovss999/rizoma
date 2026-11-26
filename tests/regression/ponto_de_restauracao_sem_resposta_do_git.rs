// Bug: se o git não respondia à primeira pergunta no prazo, o turno seguia sem ponto de restauração e sem avisar.
use super::*;

#[test]
fn git_que_estoura_o_prazo_vira_erro_visivel() {
    let dir = std::env::temp_dir().join(format!("rizoma-ponto-prazo-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let resultado = capturar(&dir, &ref_name("prazo", 1), Some(Duration::ZERO));
    let _ = std::fs::remove_dir_all(&dir);
    let erro = resultado.expect_err("prazo estourado não é o mesmo que pasta sem git");
    assert!(erro.contains("demorou demais"), "{erro}");
}
