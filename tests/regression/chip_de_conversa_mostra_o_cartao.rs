// O chip de conversa (`t3-thread://`) mostra no hover o mesmo cartão da barra lateral (T3 #38895).
use crate::desktop::cartao_thread::{atender, cartao_de, guardado, no_chip};
use crate::desktop::Desktop;
use eframe::egui::{self, vec2};
use egui_kittest::{kittest::Queryable, Harness};

fn conversa(id: &str, titulo: &str, texto: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "Oi.", "ok": true}, {"role": "agent", "text": texto, "ok": true}],
    }))
    .unwrap()
}

#[test]
fn cartao_tem_titulo_origem_e_ultima_mensagem() {
    let t = conversa("b", "Conversa B", "Resposta   de B\nem duas linhas");
    let c = cartao_de(&t);
    assert_eq!(c.titulo, "Conversa B");
    assert_eq!(c.origem, "rizoma  ·  Claude Code");
    assert_eq!(c.previa, "Resposta de B em duas linhas");
}

#[test]
fn chip_pede_e_a_linha_do_tempo_responde() {
    let ctx = egui::Context::default();
    let threads = vec![conversa("b", "Conversa B", "Feito.")];
    assert!(guardado(&ctx, "b").is_none());
    // Sem pedido, nada muda.
    atender(&ctx, &threads);
    assert!(guardado(&ctx, "b").is_none());
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let r = ui.allocate_response(vec2(40.0, 20.0), egui::Sense::click());
            let _ = no_chip(r, "b", "Abrir a conversa b");
        });
    });
    // O chip não está em hover: não pede.
    atender(&ctx, &threads);
    assert!(guardado(&ctx, "b").is_none());
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("cartao-thread-pedido"), "b".to_owned()));
    atender(&ctx, &threads);
    assert_eq!(guardado(&ctx, "b").unwrap().titulo, "Conversa B");
}

#[test]
fn hover_no_chip_da_conversa_mostra_o_cartao_dela() {
    let a = conversa("a", "Conversa A", "Veja [a outra](t3-thread://v1/b).");
    let b = conversa("b", "Conversa B", "Resposta única da conversa B");
    let mut h = Harness::builder().with_size(vec2(1200.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(a);
    h.state_mut().threads.push(b);
    h.state_mut().open_thread("a");
    h.run_steps(6);
    h.get_by_label("a outra").hover();
    h.run_steps(30);
    assert!(h.query_by_label("Resposta única da conversa B").is_some(), "o cartão da conversa B aparece no hover do chip");
}
