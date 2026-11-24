// O anexo da mensagem mostra "extensão · tamanho" com o formatBytes do T3 (troca de unidade depois de arredondar).
use crate::desktop::tamanho_anexo::rotulo;
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn rotulo_como_o_user_file_card() {
    assert_eq!(rotulo("relatorio.pdf", 512), "PDF · 512 B");
    assert_eq!(rotulo("dados.CSV", 12_600), "CSV · 12.3 KB");
    assert_eq!(rotulo("sem-extensao", 1023 * 1024 + 700), "Arquivo · 1.00 MB");
    assert_eq!(rotulo("nome.extensaolonga", 2048), "Arquivo · 2.00 KB");
}

#[test]
fn bolha_mostra_o_tamanho_do_arquivo_guardado() {
    let dir = std::env::temp_dir().join(format!("rizoma-anexo-tamanho-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let arquivo = dir.join("notas.txt");
    std::fs::write(&arquivo, vec![b'a'; 2_500]).unwrap();
    let caminho = arquivo.to_string_lossy().replace('\\', "/");
    let raw = serde_json::json!({
        "id": "t-anexo", "title": "Anexo", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": format!("Leia isto.\n\n[Imagem: {caminho}]"), "ok": true},
            {"role": "agent", "text": "Lido.", "ok": true}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1100.0, 1200.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-anexo");
    h.run_steps(8);
    assert!(h.query_by_label("TXT · 2.44 KB").is_some(), "extensão e tamanho embaixo do nome");
    let _ = std::fs::remove_dir_all(&dir);
}
