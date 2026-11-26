// Bug: digitar "$" lia as pastas de habilidades (no Drive) na thread da janela, que travava até o disco responder.
use super::*;

#[test]
fn habilidades_sao_lidas_fora_da_janela_e_chegam_depois() {
    let pasta = std::env::temp_dir().join(format!("rizoma-habilidades-{}-{}", std::process::id(), crate::threads::now_ms()));
    let habilidade = pasta.join(".claude").join("skills").join("habilidade-de-teste");
    std::fs::create_dir_all(&habilidade).unwrap();
    std::fs::write(habilidade.join("SKILL.md"), "teste").unwrap();
    let mut h = app(|app| app.cwd = pasta.to_string_lossy().into_owned());
    let ctx = h.ctx.clone();
    let na_hora = h.state_mut().listar_habilidades(&ctx);
    assert!(!na_hora.iter().any(|n| n == "habilidade-de-teste"), "a pasta foi lida na thread da janela");
    until(&mut h, "a lista de habilidades", |h| h.state_mut().listar_habilidades(&ctx).iter().any(|n| n == "habilidade-de-teste"));
    drop(h);
    let _ = std::fs::remove_dir_all(pasta);
}
