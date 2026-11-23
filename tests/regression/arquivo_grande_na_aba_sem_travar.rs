// T3 #40631: arquivo de texto grande abre na hora com a prévia cortada e, sem clique, o arquivo inteiro entra no lugar
// dela; a janela continua rápida porque só as linhas à vista são desenhadas. Pasta e arquivo reais.
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn previa_cortada_vira_o_arquivo_inteiro_sem_travar() {
    let dir = std::env::temp_dir().join(format!("rz-arq-inteiro-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    // 150 mil linhas (~2 MiB): passa do corte de 256 KiB.
    let linhas: String = (0..150_000).map(|i| format!("linha-{i:06}\n")).collect();
    std::fs::write(dir.join("enorme.log"), &linhas).unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-g", "title": "Arquivos", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-g");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h.get_by_label("enorme.log").click();
    h.run_steps(3);
    assert!(h.query_by_label("Carregar mais").is_some(), "abre já, com a prévia cortada");
    h.get_by_label_contains("linha-000000");
    let mut inteiro = false;
    for _ in 0..400 {
        h.run_steps(1);
        if h.query_by_label("Carregar mais").is_none() {
            inteiro = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(inteiro, "o arquivo inteiro entrou sozinho no lugar da prévia");
    // Com as 150 mil linhas na tela, um quadro continua rápido e só as linhas à vista viram rótulo.
    let antes = std::time::Instant::now();
    h.run_steps(1);
    assert!(antes.elapsed() < std::time::Duration::from_secs(3), "quadro lento: {:?}", antes.elapsed());
    h.get_by_label_contains("linha-000000");
    assert!(h.query_by_label_contains("linha-149999").is_none(), "a última linha não é desenhada fora da vista");
    let _ = std::fs::remove_dir_all(&dir);
}
