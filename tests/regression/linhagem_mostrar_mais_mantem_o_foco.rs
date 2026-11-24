// Linhagem: as filhas aparecem em páginas; o "Mostrar mais" final mostra a última linha e leva o foco à lista (T3 #31295).
use crate::desktop::*;
use crate::t3::paridade_b::linhagem::{esgota, janela, rotulo_mais, titulo};
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[test]
fn janela_e_rotulos() {
    assert_eq!(janela(10, 6), (6, 4));
    assert_eq!(janela(3, 6), (3, 0));
    assert_eq!(rotulo_mais(20), "Mostrar mais 12");
    assert_eq!(rotulo_mais(4), "Mostrar mais 4");
    assert!(esgota(4) && esgota(12) && !esgota(13));
    assert_eq!(titulo(0), "Linhagem");
    assert_eq!(titulo(2), "Linhagem · 2 rodando");
}

fn conversa(id: &str, titulo: &str, pai: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "forked_from": pai, "messages": [{"role": "user", "text": "oi", "ok": true}],
    }))
    .unwrap()
}

#[test]
fn ultima_pagina_mostra_tudo_e_foca_a_lista() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 1400.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa("pai", "Conversa pai", ""));
        for i in 1..=10 {
            app.threads.push(conversa(&format!("f{i}"), &format!("Filha {i:02}"), "pai"));
        }
        app.open_thread("pai");
        app
    });
    h.run_steps(6);
    h.get_by_label_contains("Linhagem");
    // A barra lateral também lista as conversas: a linhagem soma uma ocorrência a cada filha visível.
    let vezes = |h: &Harness<'static, Desktop>, t: &str| h.query_all_by_label(t).count();
    let (base07, base10) = (vezes(&h, "Filha 07"), vezes(&h, "Filha 10"));
    assert_eq!(vezes(&h, "Filha 06"), vezes(&h, "Filha 05"), "as seis primeiras aparecem do mesmo jeito");
    assert!(vezes(&h, "Filha 06") > base07, "a sexta está na linhagem e a sétima ainda não");
    h.get_by_label("Mostrar mais 4").click();
    h.run_steps(3);
    assert_eq!(vezes(&h, "Filha 07"), base07 + 1, "a página seguinte entrou");
    assert_eq!(vezes(&h, "Filha 10"), base10 + 1, "a última linha aparece");
    assert!(h.query_by_label("Mostrar mais 4").is_none(), "o botão some na última página");
    assert!(h.get_by_label("Conversas relacionadas").is_focused(), "o foco foi para a lista");
}
