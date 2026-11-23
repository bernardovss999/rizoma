// O aviso de desfazer da barra diz "Arquivada: 1 conversa", o botão mostra o atalho e o desfazer confirma (showThreadUndoNotice do T3).
use crate::desktop::desfazer_aviso::{desfeito, expirou, resumo, rotulo_botao};
use crate::desktop::*;
use crate::t3::navegacao::{UndoKind, UndoNotice};
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn textos_e_prazo() {
    let um = UndoNotice::new(UndoKind::Archived, vec!["a".into()], 10.0);
    let dois = UndoNotice::new(UndoKind::Snoozed, vec!["a".into(), "b".into()], 10.0);
    assert_eq!(resumo(&um), "Arquivada: 1 conversa");
    assert_eq!(resumo(&dois), "Adiadas: 2 conversas");
    assert_eq!(desfeito(&um), "Desfeito: arquivamento de 1 conversa");
    assert_eq!(rotulo_botao("Ctrl+Z"), "Ctrl+Z para desfazer");
    assert_eq!(rotulo_botao(""), "Desfazer");
    assert!(!expirou(&um, 14.9));
    assert!(expirou(&um, 15.1), "some em 5 s, como o T3");
}

fn conversa(id: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": format!("Conversa {id}"), "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    }))
    .unwrap()
}

#[test]
fn arquivar_mostra_o_aviso_e_o_botao_desfaz() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa("a"));
        app.threads.push(conversa("b"));
        app
    });
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply_mark(&ctx, &["a".to_owned()], "arquivar");
    h.run_steps(3);
    assert_eq!(h.state().t3.side.undo.as_ref().map(resumo).as_deref(), Some("Arquivada: 1 conversa"), "o aviso apareceu");
    let rotulo = rotulo_botao(&h.state().t3.keys.label_for("thread.undo"));
    assert!(rotulo.ends_with("para desfazer"), "o botão diz o atalho: {rotulo}");
    h.get_by_label(&rotulo).click();
    h.run_steps(3);
    assert!(h.state().t3.side.undo.is_none(), "desfeito");
    assert!(!h.state().threads.iter().find(|t| t.id == "a").unwrap().archived, "a conversa voltou");
}
