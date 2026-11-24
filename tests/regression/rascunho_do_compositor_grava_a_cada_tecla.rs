// Compositor: o rascunho inteiro (até 40) era gravado em disco, na thread da janela, a cada tecla.
use super::super::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;
use std::sync::atomic::Ordering;

#[test]
fn trinta_teclas_gravam_uma_vez_depois_da_pausa_e_fora_do_quadro() {
    crate::desktop::carga_bg::modo_assincrono_neste_teste();
    let destino = std::env::temp_dir().join(format!("rz-rascunho-{}-{}.json", std::process::id(), crate::threads::now_ms()));
    let d2 = destino.clone();
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.comp.destino_de_teste = Some(d2);
        let raw = serde_json::json!({"id": "t-r", "title": "Rascunho", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "", "messages": [{"role": "user", "text": "oi", "ok": true}]});
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-r");
        app
    });
    h.run_steps(4);
    let gravacoes = h.state().comp.gravacoes.clone();
    for i in 0..30 {
        h.state_mut().composer = format!("texto digitado até aqui {i}");
        h.run_steps(1);
    }
    assert_eq!(gravacoes.load(Ordering::SeqCst), 0, "digitando, nada vai para o disco");
    assert!(!destino.exists());
    std::thread::sleep(std::time::Duration::from_millis(650));
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while gravacoes.load(Ordering::SeqCst) == 0 && std::time::Instant::now() < fim {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(gravacoes.load(Ordering::SeqCst), 1, "uma gravação depois da pausa");
    let salvo = std::fs::read_to_string(&destino).unwrap();
    assert!(salvo.contains("texto digitado até aqui 29"), "o último texto foi o gravado: {salvo}");
    // Fechar o app antes da pausa não perde o que foi digitado.
    h.state_mut().composer = "última frase antes de fechar".into();
    h.run_steps(1);
    h.state_mut().compositor_gravar_agora();
    assert!(std::fs::read_to_string(&destino).unwrap().contains("última frase antes de fechar"));
    std::fs::remove_file(&destino).ok();
}
