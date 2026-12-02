// Bug: com "Sem projeto" escolhido, a conversa nova era gravada (e mostrada) no projeto anterior, o Rizoma.
use crate::desktop::*;
use crate::desktop::t3::Action;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.project = "rizoma".into();
        app.cwd = String::new();
        app.target = Some(crate::threads::Target::Cli { label: "Agente falso".into() });
        app
    });
    h.run_steps(3);
    h
}

fn enviar(h: &mut Harness<'static, Desktop>) -> String {
    h.state_mut().composer = "oi".into();
    h.state_mut().send(&egui::Context::default());
    h.state().threads.last().expect("conversa criada").project.clone()
}

#[test]
fn escolher_sem_projeto_nao_grava_o_projeto_anterior() {
    let mut h = app();
    h.state_mut().escolher_sem_projeto();
    assert_eq!(enviar(&mut h), "");
}

#[test]
fn nova_thread_sem_projeto_da_paleta_vale_e_um_projeto_escolhido_depois_tambem() {
    let mut h = app();
    h.state_mut().run_action(&egui::Context::default(), Action::Project(String::new()));
    assert!(h.state().sem_projeto_ativo(), "\"Nova thread sem projeto\" precisa usar pasta própria");
    assert_eq!(enviar(&mut h), "");
    h.state_mut().run_action(&egui::Context::default(), Action::Project("sett".into()));
    assert!(!h.state().sem_projeto_ativo(), "escolher um projeto desliga o \"Sem projeto\"");
    assert_eq!(enviar(&mut h), "sett");
}

#[test]
fn a_barra_lateral_chama_o_grupo_de_sem_projeto() {
    let mut h = app();
    h.state_mut().escolher_sem_projeto();
    enviar(&mut h);
    h.run_steps(4);
    assert!(h.query_all_by_label("Sem projeto").next().is_some(), "o grupo aparece com nome");
}
