// A saída aberta de uma ferramenta fica fora do botão que a abre: o leitor de tela consegue lê-la (T3 #34646).
use crate::desktop::Desktop;
use eframe::egui::vec2;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

#[test]
fn saida_aberta_nao_fica_dentro_do_botao_do_passo() {
    let raw = serde_json::json!({
        "id": "t-saida", "title": "Saída", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Teste.", "ok": true},
            {"role": "agent", "text": "Pronto.", "ok": true, "tools": ["Bash · npm test"],
             "atividade": [{"name": "Bash", "detail": "npm test", "output": "TOOL_OUTPUT_MARKER"}]}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1200.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-saida");
    h.state_mut().t3.open_groups.insert("t-saida#1".into());
    h.run_steps(6);
    let botao = h.query_all_by_label_contains("Rodou npm").find(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Button).expect("o passo é um botão");
    botao.click();
    h.run_steps(6);
    let saida = h.get_by_label_contains("TOOL_OUTPUT_MARKER");
    let mut pai = saida.parent();
    while let Some(n) = pai {
        assert_ne!(n.accesskit_node().role(), eframe::egui::accesskit::Role::Button, "a saída ficou dentro de um botão");
        pai = n.parent();
    }
}
