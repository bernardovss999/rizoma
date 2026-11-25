// Bug (v0.2.0): clicar em "Issues" na barra lateral abria a janela de Automações.
use crate::desktop::*;
use egui_kittest::{Harness, kittest::Queryable};

pub(super) fn app_no_inicio() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(6);
    h
}

#[test]
fn clicar_em_issues_abre_automacoes() {
    let mut h = app_no_inicio();
    // O quadro de issues grava na pasta de dados do app; sem ela a tela só avisa.
    h.state_mut().agenda.dir_override = Some(std::env::temp_dir().join(format!("rz-forja-tela-{}", std::process::id())));
    h.run_steps(2);
    assert_eq!(h.query_all_by_label("Issues").count(), 1, "só o item da barra lateral");
    h.get_by_label("Issues").click();
    h.run_steps(6);
    assert!(h.state().ag.overlay.is_none(), "nenhuma janela por cima (antes abria Automações)");
    assert!(h.state().page == Page::Home);
    assert_eq!(h.query_all_by_label("Issues").count(), 2, "o item da barra e o título da tela de issues");
    assert!(h.query_by_label("Nova issue").is_some(), "o conteúdo da tela de issues está na área principal");
    assert!(h.query_by_label("Tarefas agendadas").is_none());
}
