// Editor de script do projeto: um clique fora do editor não descarta o rascunho; só Salvar o consome (T3 #40776).
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn campo<'a>(h: &'a Harness<'static, Desktop>, dica: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(egui::accesskit::Role::TextInput).find(|n| n.accesskit_node().placeholder() == Some(dica)).expect("campo do script")
}

#[test]
fn clique_fora_mantem_o_rascunho_do_script() {
    let dir = std::env::temp_dir().join(format!("rz19-pb-script-rascunho-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cwd = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t1", "title": "Conversa", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t1");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Scripts));
    h.run_steps(6);
    // Passos fixos: o painel de diff ao lado repinta enquanto carrega e o `run()` estoura o limite sob carga.
    campo(&h, "nome").click();
    h.run_steps(3);
    campo(&h, "nome").type_text("testes");
    h.run_steps(3);
    // Clique num canto vazio da janela, longe do editor.
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(5.0, 890.0)));
    h.input_mut().events.push(egui::Event::PointerButton { pos: egui::pos2(5.0, 890.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.input_mut().events.push(egui::Event::PointerButton { pos: egui::pos2(5.0, 890.0), button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(3);
    assert_eq!(campo(&h, "nome").value().as_deref(), Some("testes"), "o rascunho continua no editor");
    let _ = std::fs::remove_dir_all(&dir);
}
