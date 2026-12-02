//! Bug (v0.1.8): dava para entrar no app sem ver a abertura (clique, tecla, chave nas Configurações, sem animação).

use super::*;
use egui_kittest::kittest::Queryable;

fn app(ajuste: impl FnOnce(&mut Desktop) + 'static) -> egui_kittest::Harness<'static, Desktop> {
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        ajuste(&mut app);
        app.abrir_entrada(&cc.egui_ctx);
        app
    });
    h.run_steps(2);
    h
}

#[test]
fn estado_inicial_e_a_abertura_mesmo_sem_animacao() {
    for animacoes in [true, false] {
        let mut h = app(move |a| a.motion_on = animacoes);
        assert!(h.state_mut().entrada.is_some(), "a abertura abre (animações: {animacoes})");
    }
}

#[test]
fn nenhum_clique_tecla_ou_atalho_pula_a_abertura() {
    let mut h = app(|a| a.motion_on = true);
    h.get_by_label(textos::ROTULO).click();
    h.run_steps(2);
    for tecla in [egui::Key::Escape, egui::Key::Enter, egui::Key::Space, egui::Key::Tab] {
        h.key_press(tecla);
        h.run_steps(1);
    }
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    h.run_steps(2);
    assert!(h.state_mut().entrada.is_some(), "a abertura continua na tela");
    assert!(h.state_mut().page != Page::Settings, "o atalho de Configurações não chegou ao app");
}

#[test]
fn app_so_fica_acessivel_depois_do_fim() {
    let mut h = app(|a| a.motion_on = true);
    let inicio = h.state_mut().entrada.as_ref().map(|e| e.criada).unwrap();
    // Antes do fim, nada do app está na árvore (o Início nem é desenhado).
    assert!(h.query_by_label("Configurações").is_none() && h.query_by_label("Nova conversa").is_none());
    for _ in 0..400 {
        if h.state_mut().entrada.is_none() {
            break;
        }
        assert!(h.query_by_label("Nova conversa").is_none(), "o Início apareceu antes do fim da abertura");
        h.step();
    }
    let fim = h.ctx.input(|i| i.time);
    assert!(h.state_mut().entrada.is_none(), "terminou sozinha");
    assert!(fim - inicio >= linha::DURACAO as f64, "só depois de ~10,5 s");
    assert!(h.state_mut().page == Page::Home);
}

#[test]
fn nao_existe_chave_que_desligue_a_abertura() {
    let paginas = [
        include_str!("../../src/desktop/ajustes/paginas.rs"),
        include_str!("../../src/desktop/ajustes/paginas/provedores_modelos.rs"),
        include_str!("../../src/desktop/ajustes/paginas/secoes_menores.rs"),
    ]
    .concat();
    assert!(!paginas.contains("p.abertura"), "a chave da abertura voltou às Configurações");
    let entrada = include_str!("../../src/desktop/entrada.rs");
    let abrir = &entrada[entrada.find("fn abrir_entrada").unwrap()..entrada.find("fn quadro_entrada").unwrap()];
    for proibido in ["abertura", "motion_on", "reduzir_movimento", "menos_movimento", "SEM_ANIMACAO"] {
        assert!(!abrir.replace("abrir_entrada", "").replace("desliga a abertura", "").contains(proibido), "abrir_entrada voltou a depender de {proibido}");
    }
}
