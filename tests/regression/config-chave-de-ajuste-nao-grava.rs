//! Bug: as chaves das Configurações eram caixas de marcar do egui; a chave nova (`Switch` do T3) tem de ligar, desligar e manter o rótulo.

use super::*;
use egui_kittest::kittest::Queryable;

// v0.1.9: a chave da abertura saiu das Configurações (a abertura não se desliga); o teste da chave passou para
// "Reduzir movimento", a outra chave da mesma página, com o mesmo clique pelo rótulo.
#[test]
fn chave_de_ajuste_liga_e_desliga_com_o_rotulo_de_sempre() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 4000.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app.page = Page::Settings;
        app
    });
    h.run_steps(6);
    h.get_by_label("Aparência").click();
    h.run_steps(4);
    let rotulo = "Reduzir movimento";
    let antes = h.state_mut().padroes().reduzir_movimento;
    h.get_by_label(rotulo).click();
    h.run_steps(4);
    assert_eq!(h.state_mut().padroes().reduzir_movimento, !antes, "a chave troca o valor");
    h.get_by_label(rotulo).click();
    h.run_steps(4);
    assert_eq!(h.state_mut().padroes().reduzir_movimento, antes);
}
