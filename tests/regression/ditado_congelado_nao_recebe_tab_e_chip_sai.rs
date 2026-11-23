// Durante o ditado o campo congelado não recebe Tab (T3 #40253), e a ficha de contexto focada sai com Backspace (T3 #40252).
use super::*;
use egui_kittest::kittest::Queryable;

fn app() -> egui_kittest::Harness<'static, Desktop> {
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app.page = Page::Home;
        app
    });
    h.run_steps(8);
    h
}

fn gravando(d: &mut Desktop, texto: &str) {
    d.ag.ditado.alvo = Some(Alvo { dono: DONO_COMPOSITOR.into(), rotulo: "Conversa nova".into() });
    let c = &mut d.ag.ditado.controle;
    c.comecar(Some(Rascunho::no_fim(DONO_COMPOSITOR, texto)));
    let op = c.op();
    c.preparado(op, Ok("pt".into()));
    c.microfone_aberto(op, Ok(None), Some(Rascunho::no_fim(DONO_COMPOSITOR, texto)));
    d.ag.ditado.gravando_desde = Some(Instant::now());
}

#[test]
fn tab_no_campo_congelado_nao_recua_a_lista() {
    let mut h = app();
    h.state_mut().composer = "- item".into();
    h.ctx.memory_mut(|m| m.request_focus(Id::new(super::super::agentico::COMPOSER_ID)));
    h.run_steps(2);
    gravando(h.state_mut(), "- item");
    h.run_steps(1);
    assert!(h.state_mut().ditado_congela_editor());
    h.ctx.memory_mut(|m| m.request_focus(Id::new(super::super::agentico::COMPOSER_ID)));
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    assert_eq!(h.state_mut().composer, "- item", "o texto congelado não muda");
}

#[test]
fn ficha_focada_sai_com_backspace_durante_o_ditado() {
    let mut h = app();
    h.state_mut().contexts.push(crate::threads::Context { title: "nota.md".into(), source: "arquivo:nota.md".into(), text: "x".into() });
    gravando(h.state_mut(), "");
    h.run_steps(3);
    h.get_by_label("nota.md").focus();
    h.run_steps(2);
    h.get_by_label("nota.md").key_down(egui::Key::Backspace);
    h.run_steps(2);
    assert!(h.state_mut().contexts.is_empty(), "a ficha saiu pelo teclado");
}
