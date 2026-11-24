// O seletor de modelo oferece "Modo rápido" para Opus e Fable 5.2, e o turno do Claude leva `fastMode` (T3 #33588).
use crate::contratos::modo_rapido::{claude_oferece, vale, CLAUDE_ARGUMENTO};
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn perfis_do_manifesto_do_t3() {
    for m in ["opus", "claude-opus-5-5", "claude-opus-5.5", "claude-fable-5-2", "fable", "fable-5.2", "claude-opus-4-6-20251117", "claude-opus-4-5", "opus[1m]", "Claude-Opus-5"] {
        assert!(claude_oferece(m), "{m}");
    }
    for m in ["claude-fable-5", "claude-fable-5-1", "fable-5.1", "sonnet", "claude-sonnet-5-5", "haiku", "claude-haiku-4-5", "gpt-5.5", ""] {
        assert!(!claude_oferece(m), "{m}");
    }
    assert!(!vale(false, "opus"));
    assert!(!vale(true, "sonnet"));
    assert!(vale(true, "claude-fable-5-2"));
}

#[test]
fn argumento_do_cli_so_com_o_modo_ligado() {
    use crate::sessions::{build_args, Provider, Request};
    let mut req = Request::new(Provider::ClaudeCode, "claude".into(), "oi", ".".into());
    let tem = |args: &[std::ffi::OsString]| args.windows(2).any(|w| w[0] == "--settings" && w[1] == CLAUDE_ARGUMENTO);
    assert!(!tem(&build_args(&req)));
    req.fast_mode = true;
    assert!(tem(&build_args(&req)));
    assert_eq!(serde_json::from_str::<serde_json::Value>(CLAUDE_ARGUMENTO).unwrap()["fastMode"], true);
    // Pedido gravado antes do campo continua válido.
    let mut json = serde_json::to_value(Request::new(Provider::ClaudeCode, "claude".into(), "oi", ".".into())).unwrap();
    json.as_object_mut().unwrap().remove("fast_mode");
    assert!(!serde_json::from_value::<Request>(json).unwrap().fast_mode);
}

fn catalogo(ids: &[&str]) -> crate::t3::models::Catalog {
    crate::t3::models::Catalog {
        provider: crate::sessions::Provider::ClaudeCode,
        models: ids.iter().map(|i| crate::t3::models::ModelOption { id: (*i).into(), label: (*i).into(), efforts: vec![], default_effort: None, model_provider: None }).collect(),
        default_model: None,
        default_effort: None,
        efforts: vec![],
        source: "teste".into(),
    }
}

fn tecla(h: &mut Harness<'static, Desktop>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn app_com_modelo(modelo: &str) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(4);
    tecla(&mut h, Key::N, Modifiers::COMMAND);
    let cli = crate::harness::Harness { label: "Claude Code".into(), delivery: crate::harness::Delivery::Cli { exe: "claude".into(), style: crate::harness::Style::Claude } };
    h.state_mut().harnesses = vec![cli];
    h.state_mut().target = Some(Target::Cli { label: "Claude Code".into() });
    h.state_mut().t3.inserir_catalogo("Claude Code", catalogo(&["opus", "sonnet", "claude-fable-5-2"]));
    h.state_mut().t3.model = modelo.into();
    h.run_steps(3);
    tecla(&mut h, Key::M, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(egui::Popup::is_any_open(&h.ctx), "seletor de modelo aberto");
    h
}

fn conversa() -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": "t1", "title": "Teste", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [],
    }))
    .unwrap()
}

#[test]
fn chave_no_seletor_liga_o_modo_e_o_turno_leva_o_argumento() {
    let mut h = app_com_modelo("opus");
    let antes = h.state().cli_request(&conversa(), "Claude Code", "oi".into(), "opus".into(), String::new(), String::new()).unwrap();
    assert!(!antes.fast_mode);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Modo rápido").click();
    h.run_steps(3);
    assert!(h.state_mut().padroes().extras.modo_rapido, "gravado nos padrões");
    let depois = h.state().cli_request(&conversa(), "Claude Code", "oi".into(), "opus".into(), String::new(), String::new()).unwrap();
    assert!(depois.fast_mode, "o turno do Opus leva o Modo rápido");
    let sonnet = h.state().cli_request(&conversa(), "Claude Code", "oi".into(), "sonnet".into(), String::new(), String::new()).unwrap();
    assert!(!sonnet.fast_mode, "o Sonnet não oferece: o argumento não vai");
}

#[test]
fn sonnet_nao_mostra_a_chave() {
    let h = app_com_modelo("sonnet");
    assert!(h.query_by_label("Modo rápido").is_none());
}
