// useSettings (fila): o painel direito abre com a aba e a largura salvas em arquivo real; clicar noutra aba grava por cima sem apagar a largura.
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn thread(id: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": "Conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn passos_ate(h: &mut Harness<'static, Desktop>, ate: impl Fn(&Harness<'static, Desktop>) -> bool) {
    for _ in 0..200 {
        h.run_steps(1);
        if ate(h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("tempo esgotado");
}

fn aba(h: &Harness<'static, Desktop>) -> Option<crate::desktop::paineis::AbaDireita> {
    h.ctx.data(|d| d.get_temp(egui::Id::new("t3-aba-direita")))
}

#[test]
fn painel_abre_com_os_ajustes_salvos_e_grava_a_aba_nova_sem_perder_a_largura() {
    let dir = std::env::temp_dir().join(format!("rz18-pb-fila-tela-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let arquivo = dir.join("painel-direito.json");
    std::fs::write(&arquivo, r#"{"aba":"Git","largura":520}"#).unwrap();
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1"));
        app.open_thread("t1");
        app
    });
    crate::desktop::paineis::usar_arquivo_de_ajustes_do_painel(&h.ctx, arquivo.clone());
    h.run_steps(2);
    h.state_mut().t3.diff_open = true;
    passos_ate(&mut h, |h| aba(h) == Some(crate::desktop::paineis::AbaDireita::Git));
    passos_ate(&mut h, |h| egui::containers::panel::PanelState::load(&h.ctx, egui::Id::new("t3-diff")).is_some_and(|s| (s.rect.width() - 520.0).abs() < 1.0));
    h.get_by_label("Arquivos").click();
    passos_ate(&mut h, |_| std::fs::read_to_string(&arquivo).unwrap_or_default().contains("Arquivos"));
    let salvo: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&arquivo).unwrap()).unwrap();
    assert_eq!(salvo["aba"], "Arquivos");
    assert_eq!(salvo["largura"], 520, "a largura salva continua");
    let _ = std::fs::remove_dir_all(&dir);
}
