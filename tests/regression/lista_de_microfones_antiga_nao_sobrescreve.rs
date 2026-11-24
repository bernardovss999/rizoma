// Uma leitura antiga da lista de microfones que termina depois da nova não sobrescreve a lista (T3 #39552).
use crate::desktop::ditado::{novo_pedido_de_microfones, pedido_de_microfones_vale};
use eframe::egui;

#[test]
fn so_a_leitura_mais_nova_vale() {
    let ctx = egui::Context::default();
    let antiga = novo_pedido_de_microfones(&ctx);
    assert!(pedido_de_microfones_vale(&ctx, antiga));
    let nova = novo_pedido_de_microfones(&ctx);
    assert!(!pedido_de_microfones_vale(&ctx, antiga), "a antiga foi superada");
    assert!(pedido_de_microfones_vale(&ctx, nova));
}
