// `t3_chat` e `t3_timeline` copiavam a conversa inteira (textos, diffs, ferramentas) a cada quadro, e o `mark_seen`
// ainda alocava `vec![Message::default(); n]` só para contar.
use super::super::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn cabecalho_da_thread_nao_copia_as_mensagens_e_mark_seen_so_conta() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let mensagens: Vec<_> = (0..50).map(|i| serde_json::json!({"role": "user", "text": format!("mensagem {i}"), "ok": true})).collect();
        let raw = serde_json::json!({
            "id": "t-c", "title": "Longa", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": mensagens,
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app
    });
    let app = h.state_mut();
    let cabecalho = app.cabecalho_da_thread(0);
    assert_eq!(cabecalho.id, "t-c");
    assert_eq!(cabecalho.title, "Longa");
    assert!(cabecalho.messages.is_empty(), "o cabeçalho não leva a conversa junto");
    assert_eq!(app.threads[0].messages.len(), 50, "a conversa continua inteira onde estava");
    app.mark_seen("t-c", 50);
    assert_eq!(app.ag.seen.keys().filter(|k| k.starts_with("t-c#")).count(), 50);
}
