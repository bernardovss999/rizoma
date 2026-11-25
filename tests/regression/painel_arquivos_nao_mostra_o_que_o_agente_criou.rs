// Painel Arquivos: o cache de pastas nunca invalidava (arquivo criado pelo agente não aparecia) e a pasta era lida no quadro.
use super::super::Desktop;
use crate::desktop::carga_bg::leituras_registradas;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn pasta_e_lida_uma_vez_e_o_fim_do_turno_mostra_o_arquivo_novo() {
    let dir = std::env::temp_dir().join(format!("rz-arq-pasta-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("antigo.txt"), "a").unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let marca = dir.file_name().unwrap().to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({"id": "t-a", "title": "Arquivos", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2, "messages": [{"role": "user", "text": "oi", "ok": true}]});
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-a");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(6);
    h.get_by_label("antigo.txt");
    for _ in 0..40 {
        h.run_steps(1);
    }
    assert_eq!(leituras_registradas("pasta", &marca), 1, "40 quadros, uma leitura da pasta");
    std::fs::write(dir.join("novo-do-agente.txt"), "b").unwrap();
    h.state_mut().ao_fim_do_turno("t-a");
    h.run_steps(4);
    h.get_by_label("novo-do-agente.txt");
    std::fs::remove_dir_all(&dir).ok();
}
