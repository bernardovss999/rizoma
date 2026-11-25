// Bug original (v0.2.0): a aba Bots e automações era uma pilha confusa (números, tarefas, issues, rotinas do OpenBot, esteiras); agora é lista + detalhe, como a página Workflows do T3.
use super::*;
use crate::rotinas::{Gatilho, Rotina};

fn rotina(id: &str, nome: &str, ativa: bool) -> Rotina {
    Rotina { id: id.into(), nome: nome.into(), ativa, gatilho: Gatilho::Manual, ..Default::default() }
}

#[test]
fn filtro_separa_ativas_e_pausadas_e_ordena_pela_que_roda_e_pela_proxima() {
    let rs = vec![rotina("a", "Zeta", true), rotina("b", "Alfa", true), rotina("c", "Pausada", false), rotina("d", "Beta", true)];
    let proxima = |id: &str| match id {
        "a" => Some(100),
        "b" => Some(50),
        _ => None,
    };
    let ativas = filtrar(&rs, Filtro::Ativas, &["d".to_string()], &proxima);
    assert_eq!(ativas.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["d", "b", "a"], "rodando primeiro, depois a próxima a vencer");
    let pausadas = filtrar(&rs, Filtro::Pausadas, &[], &proxima);
    assert_eq!(pausadas.len(), 1);
    assert_eq!(filtrar(&rs, Filtro::Todas, &[], &proxima).len(), 4);
}

#[test]
fn lista_nao_abre_vazia_quando_todas_estao_pausadas() {
    assert_eq!(filtro_inicial(&[rotina("a", "x", false)]), Filtro::Todas);
    assert_eq!(filtro_inicial(&[rotina("a", "x", false), rotina("b", "y", true)]), Filtro::Ativas);
}

#[test]
fn aba_sem_rotinas_mostra_o_vazio_e_os_modelos_sem_a_pilha_antiga() {
    use egui_kittest::{Harness, kittest::Queryable};
    let dir = std::env::temp_dir().join(format!("rizoma-bots-ui-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.entrada = None;
        app.agenda.dir_override = Some(dir.clone());
        app.page = Page::Auto;
        app
    });
    h.run_steps(6);
    assert!(h.query_all_by_label("Nova rotina").count() >= 1, "a ação principal da aba");
    assert!(h.query_by_label(crate::agenda::MODELOS[0].name).is_some(), "os modelos para começar");
    for antigo in ["Tarefas agendadas", "Esteiras, números e workflows", "Agentes do Rizoma"] {
        assert!(h.query_by_label_contains(antigo).is_none(), "\"{antigo}\" ainda na aba de rotinas");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
