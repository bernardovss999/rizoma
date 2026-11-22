//! Bug (v0.1.5): cada mudança num arquivo vigiado (`live_at`; com um CLI rodando por fora, chega a cada 1,5 s) forçava
//! 1,6 s de quadros seguidos no app inteiro, mesmo sem nada animando na tela: na prática, 60 fps sem parar com o app
//! parado. O selo "ao vivo" pede os próprios quadros quando está na tela.

use super::inicio_parado_repinta_20_vezes_por_segundo::{app_com_movimento, pedido};
use std::time::Duration;

#[test]
fn mudanca_de_arquivo_vigiado_nao_forca_quadros_seguidos() {
    let mut h = app_com_movimento();
    for _ in 0..420 {
        h.step();
    }
    let agora = h.ctx.input(|i| i.time);
    h.state_mut().live_at = agora;
    h.state_mut().live_note = "config do Codex mudou".into();
    h.step();
    h.step();
    let pedido = pedido(&h);
    assert!(pedido >= Duration::from_millis(400), "um arquivo vigiado mudou e o Início parado passou a pedir quadro a cada {pedido:?}");
}
