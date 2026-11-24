//! Testes E2E de regressão dos fluxos críticos da interface com `egui_kittest`.

use crate::desktop::*;
use egui_kittest::{Harness, kittest::Queryable};

fn app(setup: impl FnOnce(&mut Desktop)) -> Harness<'static, Desktop> {
    let mut harness = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste e2e sem pasta local".into()), None);
        app.motion_on = false;
        app.codex_at = f64::INFINITY;
        app.usage_force = false;
        app
    });
    setup(harness.state_mut());
    harness.run_steps(6);
    harness
}

fn thread_in(cwd: &str, title: &str) -> Thread {
    let raw = serde_json::json!({
        "id": "t-e2e",
        "title": title,
        "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"},
        "cwd": cwd,
        "messages": [{"role": "user", "text": "pedido e2e", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn press_key(h: &mut Harness<'static, Desktop>, key: egui::Key, modifiers: egui::Modifiers) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        });
        h.run_steps(2);
    }
    h.run_steps(2);
}

#[test]
fn e2e_paleta_de_comandos_abre_filtra_executa_e_fecha_por_teclado() {
    let mut h = app(|_| {});
    assert!(!h.state().test_palette_open());

    // Ctrl+K abre a paleta e Escape fecha.
    press_key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    assert!(h.state().test_palette_open(), "Ctrl+K deve abrir a paleta");
    press_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!h.state().test_palette_open(), "Escape deve fechar a paleta");

    // Ctrl+K, digita filtro e Enter executa a ação escolhida.
    press_key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    assert!(h.state().test_palette_open());
    h.input_mut().events.push(egui::Event::Text("Abrir Uso".into()));
    h.run_steps(3);
    press_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!h.state().test_palette_open(), "Enter deve fechar a paleta após executar");
    assert!(matches!(h.state().page, Page::Apps), "esperava Page::Apps após 'Abrir Uso'");
}

#[test]
fn e2e_configuracoes_abre_e_navega_entre_secoes_por_clique() {
    let mut h = app(|_| {});
    h.get_by_label("Configurações").click();
    h.run_steps(4);
    assert!(matches!(h.state().page, Page::Settings));
    assert!(h.query_by_label("Preferências").is_some());
    assert!(h.query_by_label("Seção Trabalhando").is_some(), "seção Geral deve renderizar controles");

    h.get_by_label("Aparência").click();
    h.run_steps(4);
    assert!(h.query_by_label("Reduzir movimento").is_some(), "seção Aparência deve renderizar controles");
    h.get_by_label("Claro").click();
    h.run_steps(3);
    h.get_by_label("Escuro").click();
    h.run_steps(3);

    h.get_by_label("Atalhos").click();
    h.run_steps(4);
    assert!(h.query_by_label("Mudar").is_some() || h.query_by_label_contains("Paleta").is_some(), "seção Atalhos deve renderizar");
}

#[test]
fn e2e_painel_direito_alterna_abas_arquivos_scripts_alteracoes_e_fecha() {
    let dir = std::env::temp_dir().join(format!("rizoma-e2e-painel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("README.md"), "# Projeto Demo\n").unwrap();
    std::fs::write(
        dir.join("t3.json"),
        r#"{"scripts":[{"name":"Rodar smoke","command":"echo ok"}]}"#,
    )
    .unwrap();
    let cwd = dir.to_string_lossy().into_owned();

    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa painel"));
        app.open_thread("t-e2e");
    });

    assert!(!h.state().t3.diff_open);
    h.get_by_label("Diff").click();
    h.run_steps(4);
    assert!(h.state().t3.diff_open, "clique em Diff abre o painel direito");

    h.get_by_label("Arquivos").click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("README.md").is_some(), "aba Arquivos deve listar README.md");

    h.get_by_label("Scripts").click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("Rodar smoke").is_some(), "aba Scripts deve listar scripts do t3.json");

    h.get_by_label("Alterações").click();
    h.run_steps(4);

    h.get_by_label("Diff").click();
    h.run_steps(4);
    assert!(!h.state().t3.diff_open, "segundo clique em Diff fecha o painel direito");

    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn e2e_terminal_embutido_abre_e_fecha_pelo_cabecalho_da_conversa() {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let mut h = app(|app| {
        app.threads.push(thread_in(&cwd, "Conversa terminal"));
        app.open_thread("t-e2e");
    });

    assert!(!h.state().t3.term_open);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Terminal").click();
    h.run_steps(4);
    assert!(h.state().t3.term_open, "clique em Terminal abre o painel de terminal");

    h.get_by_role_and_label(egui::accesskit::Role::Button, "Terminal").click();
    h.run_steps(4);
    assert!(!h.state().t3.term_open, "segundo clique em Terminal fecha o painel de terminal");
}
