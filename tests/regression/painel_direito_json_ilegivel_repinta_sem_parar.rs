// `painel-direito.json` estragado: o painel direito esperava para sempre a leitura e pedia um quadro novo sem parar (CPU alta).
use crate::desktop::paineis::ajuda_ajustes::{bombear, terminou_de_ler, usar_arquivo};
use eframe::egui;

#[test]
fn arquivo_estragado_conta_como_lido_e_a_espera_nao_repinta_em_laco() {
    let dir = std::env::temp_dir().join(format!("rz-pd-ruim-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let caminho = dir.join("painel-direito.json");
    std::fs::write(&caminho, "{ truncado").unwrap();
    let ctx = egui::Context::default();
    usar_arquivo(&ctx, caminho.clone());
    assert!(!terminou_de_ler(&ctx), "antes de a thread responder, ainda não terminou");
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !terminou_de_ler(&ctx) {
        bombear(&ctx, None);
        assert!(std::time::Instant::now() < fim, "a leitura falha mas nunca conta como terminada");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(std::fs::read_to_string(&caminho).unwrap(), "{ truncado", "o salvo estragado não é sobrescrito");
    std::fs::remove_dir_all(&dir).ok();
}
