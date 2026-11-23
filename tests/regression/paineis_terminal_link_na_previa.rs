// Link de servidor local clicado no terminal abre na aba Prévia (e deixa a aba selecionada); link externo continua no navegador.
use crate::desktop::paineis::{abrir_link_na_previa, link_local};
use crate::desktop::paineis::AbaDireita;

#[test]
fn so_servidor_da_propria_maquina_vai_para_a_previa() {
    assert!(link_local("http://localhost:3000/x"));
    assert!(link_local("http://127.0.0.1:5173"));
    assert!(link_local("http://[::1]:8080/"));
    assert!(!link_local("https://github.com/a/b"));
    assert!(!link_local("src/main.rs:10"));
}

#[test]
fn clique_no_link_seleciona_a_aba_previa() {
    let ctx = eframe::egui::Context::default();
    abrir_link_na_previa(&ctx, "C:/nao/existe", "http://localhost:1");
    let aba: Option<AbaDireita> = ctx.data(|d| d.get_temp(eframe::egui::Id::new("t3-aba-direita")));
    assert_eq!(aba, Some(AbaDireita::Previa));
}
