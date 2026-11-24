// "Editar daqui": a conversa era truncada e salva ANTES de validar a restauração dos arquivos, e o envio seguia mesmo assim.
use super::super::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;

fn conversa(id: &str, cwd: &str, com_worktree: bool) -> crate::threads::Thread {
    let mut raw = serde_json::json!({
        "id": id, "title": id, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [
            {"role": "user", "text": "primeiro pedido", "ok": true},
            {"role": "agent", "text": "feito", "ok": true, "checkpoint": "abc123"},
            {"role": "user", "text": "segundo pedido", "ok": true},
            {"role": "agent", "text": "feito de novo", "ok": true}
        ],
    });
    if com_worktree {
        raw["worktree_from"] = serde_json::json!("C:/origem");
    }
    serde_json::from_value(raw).unwrap()
}

#[test]
fn pasta_compartilhada_nao_trunca_a_conversa_nem_deixa_enviar() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        // Duas conversas na mesma pasta de trabalho: restaurar os arquivos de uma bagunçaria a outra.
        app.threads.push(conversa("t-e1", "C:/trabalho/comum", true));
        app.threads.push(conversa("t-e2", "C:/trabalho/comum", false));
        app.open_thread("t-e1");
        app
    });
    h.run_steps(3);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.t3.editing = Some(("t-e1".into(), 0));
    let pode_enviar = app.apply_edit(&ctx);
    assert!(!pode_enviar, "a edição não pôde ser feita: o envio não segue");
    assert_eq!(app.threads[0].messages.len(), 4, "a conversa não foi truncada");
    assert!(app.t3.editing.is_some(), "a faixa de edição continua, para a pessoa tentar de novo ou cancelar");
}

#[test]
fn edicao_valida_trunca_e_deixa_enviar() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let mut t = conversa("t-e3", "", false);
        t.messages[1].checkpoint.clear();
        app.threads.push(t);
        app.open_thread("t-e3");
        app
    });
    h.run_steps(3);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.t3.editing = Some(("t-e3".into(), 2));
    assert!(app.apply_edit(&ctx));
    assert_eq!(app.threads[0].messages.len(), 3, "dois turnos ficam e a nota de edição entra no lugar do resto");
    assert!(app.t3.editing.is_none());
}
