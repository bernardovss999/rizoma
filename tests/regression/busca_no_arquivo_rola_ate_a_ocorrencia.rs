// O visualizador de arquivo busca no texto (Ctrl+F/campo) e rola até a ocorrência, mesmo bem abaixo (T3 #39616).
use crate::desktop::*;
use crate::t3::paineis::arquivos::linhas_que_casam;
use eframe::egui::{self, vec2, Key};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

#[test]
fn linhas_que_casam_sem_diferenciar_maiusculas() {
    assert_eq!(linhas_que_casam("a\nAlvo\nb\nalvo", "ALVO"), vec![2, 4]);
    assert!(linhas_que_casam("a", " ").is_empty());
}

#[test]
fn digitar_e_enter_rolam_ate_a_linha_achada() {
    let dir = std::env::temp_dir().join(format!("rz-busca-arquivo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut texto: String = (1..=400).map(|i| format!("linha comum {i}\n")).collect();
    texto.push_str("AGULHA no fim\n");
    std::fs::write(dir.join("longo.txt"), &texto).unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-b", "title": "Busca", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-b");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h.get_by_label("longo.txt").click();
    h.run_steps(3);
    let campo = h.query_all_by_role(egui::accesskit::Role::TextInput).find(|n| n.accesskit_node().placeholder() == Some("Buscar no arquivo")).expect("campo de busca");
    campo.click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("agulha".into()));
    h.run_steps(20);
    assert!(h.query_by_label("1 de 1").is_some());
    let linha = h.get_by_label_contains("AGULHA no fim").rect();
    assert!(linha.top() > 0.0 && linha.bottom() < 900.0, "a ocorrência ficou à vista: {linha:?}");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(h.query_by_label("1 de 1").is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
