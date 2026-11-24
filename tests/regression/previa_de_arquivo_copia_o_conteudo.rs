// A prévia de um arquivo de texto ganha "Copiar conteúdo"; arquivo cortado, mídia e vazio não (T3 #34769).
use crate::desktop::*;
use crate::t3::paineis::arquivos::conteudo_copiavel;
use eframe::egui::{self, vec2};
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn so_texto_inteiro_e_copiavel() {
    assert_eq!(conteudo_copiavel(false, Some("a\nb")), Some("a\nb"));
    assert_eq!(conteudo_copiavel(true, Some("a")), None, "mídia ou documento");
    assert_eq!(conteudo_copiavel(false, Some("")), None);
    assert_eq!(conteudo_copiavel(false, None), None);
    assert_eq!(conteudo_copiavel(false, Some("x\n… (arquivo cortado em 256 KiB)")), None);
}

#[test]
fn botao_copia_o_arquivo_aberto() {
    let dir = std::env::temp_dir().join(format!("rz-copiar-arquivo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("nota.txt"), "conteúdo da nota\n").unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-c", "title": "Copiar", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-c");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h.get_by_label("nota.txt").click();
    h.run_steps(3);
    h.get_by_label("Copiar conteúdo").click();
    h.run_steps(2);
    let copiado = h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if t == "conteúdo da nota\n"));
    assert!(copiado || h.query_by_label("Copiado").is_some(), "o conteúdo foi para a área de transferência");
    assert!(h.query_by_label("Copiado").is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
