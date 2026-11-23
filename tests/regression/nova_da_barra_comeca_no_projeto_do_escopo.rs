// Com a barra lateral filtrada a um projeto, "Nova thread" começa a conversa nele; Shift+clique segue a conversa aberta (T3 #35185).
use crate::contratos::grupo_projetos::projeto_do_escopo_para_nova;
use crate::desktop::*;
use eframe::egui::{vec2, Modifiers};
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn regra_do_t3() {
    assert_eq!(projeto_do_escopo_para_nova(false, &["beta"]).as_deref(), Some("beta"));
    assert_eq!(projeto_do_escopo_para_nova(true, &["beta"]), None, "Shift: a regra de sempre");
    assert_eq!(projeto_do_escopo_para_nova(false, &[""]), None, "sem escopo");
    assert_eq!(projeto_do_escopo_para_nova(false, &[]), None);
    assert_eq!(projeto_do_escopo_para_nova(false, &["alfa", "beta"]), None, "mais de um projeto no escopo");
}

fn conversa(id: &str, projeto: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": format!("Conversa {id}"), "project": projeto,
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    }))
    .unwrap()
}

fn app(escopo: &str) -> Harness<'static, Desktop> {
    let escopo = escopo.to_owned();
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa("a1", "alfa"));
        app.threads.push(conversa("b1", "beta"));
        app.t3.side.prefs.scope = escopo.clone();
        app.open_thread("a1");
        app
    });
    h.run_steps(6);
    h
}

#[test]
fn nova_com_escopo_comeca_no_projeto_filtrado() {
    let mut h = app("beta");
    assert_eq!(h.state().project, "alfa");
    h.get_by_label("Nova thread").click();
    h.run_steps(4);
    assert!(h.state().current.is_none(), "conversa nova");
    assert_eq!(h.state().project, "beta", "no projeto do escopo, sem perguntar");
}

#[test]
fn shift_clique_ignora_o_escopo_e_segue_a_conversa_aberta() {
    let mut h = app("beta");
    h.state_mut().project = "beta".into();
    h.input_mut().modifiers = Modifiers::SHIFT;
    h.get_by_label("Nova thread").click();
    h.run_steps(2);
    h.input_mut().modifiers = Modifiers::NONE;
    h.run_steps(2);
    assert!(h.state().current.is_none());
    assert_eq!(h.state().project, "alfa", "Shift: projeto da conversa aberta");
}

#[test]
fn sem_escopo_nada_muda() {
    let mut h = app("");
    h.get_by_label("Nova thread").click();
    h.run_steps(4);
    assert!(h.state().current.is_none());
    assert_eq!(h.state().project, "alfa", "fica no projeto de antes");
}
