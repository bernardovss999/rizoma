// useT3ProjectFileScripts: a aba Scripts mostra os scripts do t3.json (antes dos do package.json) e o clique em Executar roda o comando no terminal.
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn thread(id: &str, cwd: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": "Conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn pasta(nome: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rz18-pb-scripts-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn app_na_aba_scripts(cwd: &std::path::Path) -> Harness<'static, Desktop> {
    let cwd = cwd.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1", &cwd));
        app.open_thread("t1");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Scripts));
    h.run_steps(6);
    h
}

#[test]
fn scripts_do_t3_json_aparecem_primeiro_e_executam_no_terminal() {
    let dir = pasta("valido");
    std::fs::write(
        dir.join("t3.json"),
        r#"{ // comentário aceito
  "scripts": [ { "name": "Subir dev", "command": "echo dev-do-t3", "icon": "play" }, ],
}"#,
    )
    .unwrap();
    std::fs::write(dir.join("package.json"), r#"{"scripts":{"lint":"eslint ."}}"#).unwrap();
    let mut h = app_na_aba_scripts(&dir);
    h.get_by_label("Subir dev");
    h.get_by_label("lint");
    let executar = h.get_all_by_label("Executar").next().expect("botão Executar");
    executar.click();
    h.run_steps(4);
    assert!(h.state().t3.term_open, "o terminal abriu");
    assert!(h.state().t3.abas.tabs.iter().any(|t| t.title == "Subir dev"), "a aba do terminal leva o nome do script do t3.json");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn t3_json_invalido_mostra_aviso_e_nao_lista_scripts() {
    let dir = pasta("invalido");
    std::fs::write(dir.join("t3.json"), r#"{"scripts": "não é lista"}"#).unwrap();
    let h = app_na_aba_scripts(&dir);
    h.get_by_label(crate::desktop::paineis::AVISO_T3_INVALIDO);
    h.get_by_label("Nenhum script em t3.json, package.json ou Cargo.toml.");
    let _ = std::fs::remove_dir_all(&dir);
}
