// O campo vazio mostra a sugestão com o botão "⇥ Tab" (T3 #39488): o clique insere (#40841), Tab insere, Esc dispensa,
// e a dica quebrada empurra o rodapé em vez de cobri-lo (#40654).
use crate::desktop::*;
use crate::t3::paridade_b::sugestao_pedido as sp;
use eframe::egui::{self, accesskit::Role, vec2, Id};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const BOTAO: &str = sp::ROTULO_BOTAO;

fn app(id: &'static str, largura: f32, sugestao: &str) -> Harness<'static, Desktop> {
    sp::guardar(id, sugestao, 2);
    let mut h = Harness::builder().with_size(vec2(largura, 850.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": id, "title": "Conversa", "project": "rizoma", "session": "s-1",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": [{"role": "user", "text": "oi", "ok": true}, {"role": "agent", "text": "feito", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread(id);
        let mut p = crate::padroes::Padroes::default();
        p.extras.laboratorio_sugestao_pedido = true;
        app.t3.padroes = Some(p);
        app
    });
    h.run_steps(6);
    h.ctx.memory_mut(|m| m.request_focus(Id::new(crate::desktop::agentico::COMPOSER_ID)));
    h.run_steps(2);
    h
}

#[test]
fn clique_no_botao_tab_insere_a_sugestao_curta() {
    let mut h = app("sug-clique", 1280.0, "Rode os testes");
    assert_eq!(h.state().current.as_deref(), Some("sug-clique"));
    h.get_by_label(BOTAO).click();
    h.run_steps(3);
    assert_eq!(h.state().composer, "Rode os testes");
    assert!(h.query_by_label(BOTAO).is_none(), "com texto no campo o botão some");
}

#[test]
fn tab_no_campo_vazio_usa_a_sugestao() {
    let mut h = app("sug-tab", 1280.0, "Abra o PR");
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    assert_eq!(h.state().composer, "Abra o PR");
}

#[test]
fn esc_dispensa_e_o_tab_volta_a_ser_tab() {
    let mut h = app("sug-esc", 1280.0, "Abra o PR");
    assert!(h.query_by_label(BOTAO).is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label(BOTAO).is_none(), "Esc dispensou");
    h.ctx.memory_mut(|m| m.request_focus(Id::new(crate::desktop::agentico::COMPOSER_ID)));
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    assert_eq!(h.state().composer, "", "o Tab não insere a sugestão dispensada");
}

#[test]
fn sem_o_laboratorio_a_dica_e_a_padrao() {
    let mut h = app("sug-desligada", 1280.0, "Abra o PR");
    h.state_mut().t3.padroes.as_mut().unwrap().extras.laboratorio_sugestao_pedido = false;
    h.run_steps(3);
    assert!(h.query_by_label(BOTAO).is_none());
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    assert_eq!(h.state().composer, "");
}

#[test]
fn sugestao_quebrada_cabe_no_campo_sem_cobrir_o_rodape() {
    let longa = "Agora rode a suíte inteira de testes de regressão, confira cada falha de prazo isolada, \
anote o resultado no diário com a linha final e depois abra o pull request com o resumo das mudanças feitas hoje";
    let mut h = app("sug-longa", 1024.0, longa);
    h.run_steps(4);
    let botao = h.get_by_label(BOTAO).rect();
    let campos: Vec<egui::Rect> = h.get_all_by_role(Role::MultilineTextInput).map(|n| n.rect()).collect();
    assert!(
        campos.iter().any(|c| c.expand(1.0).contains_rect(botao)),
        "o botão depois da dica quebrada fica dentro do campo ({botao:?} fora de {campos:?})"
    );
}
