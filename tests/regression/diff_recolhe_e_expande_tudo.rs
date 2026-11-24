// O painel de diff recolhe e expande todas as pastas listadas de uma vez; as escondidas pelo filtro mantêm a dobra (diffCollapse do T3).
use crate::desktop::dobrar_diff::rotulo;
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};
use std::collections::HashSet;

fn pasta(path: &str) -> crate::t3::diff::TreeRow {
    crate::t3::diff::TreeRow { is_dir: true, name: path.into(), path: path.into(), depth: 0, stat: None }
}

#[test]
fn rotulo_segue_as_pastas_listadas() {
    let rows = vec![pasta("src"), pasta("docs")];
    assert_eq!(rotulo(&rows, &HashSet::new()), Some("Recolher todas as pastas"));
    let algumas: HashSet<String> = ["src".to_owned()].into();
    assert_eq!(rotulo(&rows, &algumas), Some("Recolher todas as pastas"), "só algumas recolhidas: ainda recolhe");
    let todas: HashSet<String> = ["src".to_owned(), "docs".to_owned(), "oculta".to_owned()].into();
    assert_eq!(rotulo(&rows, &todas), Some("Expandir todas as pastas"));
    assert_eq!(rotulo(&[], &todas), None, "sem pastas, sem botão");
}

const DIFF: &str = "diff --git a/src/app/main.rs b/src/app/main.rs\n--- a/src/app/main.rs\n+++ b/src/app/main.rs\n@@ -1,1 +1,1 @@\n-a\n+b\ndiff --git a/docs/guia.md b/docs/guia.md\n--- a/docs/guia.md\n+++ b/docs/guia.md\n@@ -1,1 +1,1 @@\n-x\n+y\n";

#[test]
fn botao_do_painel_recolhe_e_expande_sem_tocar_na_pasta_oculta() {
    let raw = serde_json::json!({
        "id": "t-diff", "title": "Diff", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Mude.", "ok": true},
            {"role": "agent", "text": "Mudei.", "ok": true, "diff": DIFF}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-diff");
    h.state_mut().t3.diff_open = true;
    // Uma pasta que o filtro esconde agora, recolhida antes: fica como está.
    h.state_mut().t3.dobras_do_diff().0.insert("tests".into());
    for _ in 0..40 {
        h.run_steps(2);
        if h.query_by_label("Recolher todas as pastas").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.get_by_label("Recolher todas as pastas").click();
    h.run_steps(3);
    let recolhidas = h.state_mut().t3.dobras_do_diff().0.clone();
    let pastas: Vec<String> = h.state_mut().t3.dobras_do_diff().1.iter().filter(|r| r.is_dir).map(|r| r.path.clone()).collect();
    assert!(!pastas.is_empty());
    assert!(pastas.iter().all(|p| recolhidas.contains(p)), "todas as pastas listadas recolhidas: {recolhidas:?}");
    assert!(recolhidas.contains("tests"));
    h.get_by_label("Expandir todas as pastas").click();
    h.run_steps(3);
    let recolhidas = h.state_mut().t3.dobras_do_diff().0.clone();
    assert!(pastas.iter().all(|p| !recolhidas.contains(p)), "todas expandidas");
    assert!(recolhidas.contains("tests"), "a pasta fora da lista mantém a dobra");
}
