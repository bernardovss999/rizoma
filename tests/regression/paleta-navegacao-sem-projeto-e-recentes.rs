// A paleta não tinha "sem projeto", voltar/avançar, Ajustes nem limite de 12 threads recentes (T3 tem).
use super::*;

fn thread(n: usize) -> crate::threads::Thread {
    let stamp = format!("2026-11-22 10:{:02}:00", n);
    serde_json::from_value(serde_json::json!({
        "id": format!("t{n}"), "title": format!("Conversa {n}"), "project": "p", "created": stamp, "updated": stamp,
        "target": {"kind": "cli", "label": "Claude Code"},
        "messages": [{"role": "user", "text": if n == 3 { "falamos do zebrafish" } else { "oi" }, "at": stamp}]
    })).unwrap()
}

fn app() -> egui_kittest::Harness<'static, Desktop> {
    egui_kittest::Harness::builder().build_eframe(|cc| Desktop::new(cc, Err("teste".into()), None))
}

#[test]
fn paleta_tem_acoes_de_navegacao_e_limita_recentes() {
    let mut harness = app();
    let desktop = harness.state_mut();
    desktop.threads = (0..30).map(thread).collect();
    let items = desktop.palette_items("");
    for wanted in ["Nova thread sem projeto", "Voltar", "Avançar", "Reabrir a visão fechada", "Abrir Ajustes"] {
        assert!(items.iter().any(|i| i.1 == wanted), "falta {wanted}");
    }
    assert_eq!(items.iter().filter(|i| i.0 == "Threads recentes").count(), 12);
}

#[test]
fn paleta_acha_thread_pelo_conteudo_da_mensagem() {
    let mut harness = app();
    let desktop = harness.state_mut();
    desktop.threads = (0..30).map(thread).collect();
    let items = desktop.palette_items("zebrafish");
    assert!(items.iter().any(|i| i.0 == "Threads" && i.1 == "Conversa 3"));
}
