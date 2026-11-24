// Paleta no modo `?`: a varredura de até 5000 arquivos rodava na thread da janela, a cada tecla (a janela congelava).
use super::super::Desktop;
use crate::desktop::carga_bg::paleta_conteudo;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn busca_de_conteudo_chega_de_outra_thread_e_mostra_procurando() {
    crate::desktop::carga_bg::modo_assincrono_neste_teste();
    let dir = std::env::temp_dir().join(format!("rz-paleta-bg-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("nota.txt"), "uma linha\nagulha-unica-aqui\n").unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let chave = (c2.clone(), "agulha-unica".to_owned());
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-p", "title": "Paleta", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-p");
        app.t3.palette = Some(crate::desktop::t3::Palette { query: "?agulha-unica".into(), index: 0, focus: false });
        app
    });
    h.run_steps(2);
    assert!(paleta_conteudo().pronto(&chave).is_none(), "o resultado não existe nos primeiros quadros (a digitação ainda não assentou)");
    let mut achou = false;
    for _ in 0..600 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
        if let Some(achados) = paleta_conteudo().pronto(&chave) {
            assert!(achados.iter().any(|a| a.path == "nota.txt" && a.line == 2), "achou a linha: {achados:?}");
            achou = true;
            break;
        }
    }
    assert!(achou, "a busca termina em segundo plano e o resultado aparece");
    let trabalho = paleta_conteudo().thread_do_trabalho().expect("a busca rodou");
    assert_ne!(trabalho, std::thread::current().id(), "a varredura não pode rodar na thread da janela");
    std::fs::remove_dir_all(&dir).ok();
}
