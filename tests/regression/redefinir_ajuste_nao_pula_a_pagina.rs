// O ajuste fora do padrão ganha o botão de redefinir; o clique volta ao padrão, deixa o foco na chave e nada pula (T3 #30925).
use crate::desktop::ajustes::redefinir::rotulo_redefinir;
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};

fn configuracoes() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 4000.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app.page = Page::Settings;
        app
    });
    h.run_steps(6);
    h
}

#[test]
fn botao_aparece_fora_do_padrao_e_redefine_sem_pular() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = configuracoes();
    let botao = rotulo_redefinir("Confirmar ao arquivar");
    assert!(h.state_mut().padroes().extras.confirmar_arquivar, "o padrão é ligado");
    assert!(h.query_by_label(&botao).is_none(), "no padrão, sem botão");
    let abaixo_antes = h.get_by_label("Confirmar ao apagar").rect();

    h.get_by_label("Confirmar ao arquivar").click();
    h.run_steps(4);
    assert!(!h.state_mut().padroes().extras.confirmar_arquivar);
    assert!(h.query_by_label(&botao).is_some(), "fora do padrão, o botão aparece");
    assert_eq!(h.get_by_label("Confirmar ao apagar").rect(), abaixo_antes, "o botão não empurra a linha de baixo");

    h.get_by_label(&botao).click();
    h.run_steps(4);
    assert!(h.state_mut().padroes().extras.confirmar_arquivar, "voltou ao padrão");
    assert!(h.query_by_label(&botao).is_none(), "o botão some");
    assert!(h.get_by_label("Confirmar ao arquivar").is_focused(), "o foco fica na chave do mesmo ajuste");
    assert_eq!(h.get_by_label("Confirmar ao apagar").rect(), abaixo_antes, "a página não pula");
}

#[test]
fn padrao_desligado_tambem_tem_botao() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = configuracoes();
    h.get_by_label("Diffs").click();
    h.run_steps(4);
    let botao = rotulo_redefinir("Lado a lado");
    assert!(h.query_by_label(&botao).is_none());
    h.get_by_label("Diff lado a lado").click();
    h.run_steps(4);
    assert!(h.state_mut().padroes().extras.diff_lado_a_lado);
    h.get_by_label(&botao).click();
    h.run_steps(4);
    assert!(!h.state_mut().padroes().extras.diff_lado_a_lado);
}
