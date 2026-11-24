// O diff do turno que terminou abre sozinho com 3 arquivos ou 50 linhas; a escolha da pessoa e o ajuste desligado vencem (useProactivePanels do T3).
use crate::desktop::diff_proativo::diff_merece_abrir;
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::Harness;

fn arquivo(nome: &str, linhas: usize) -> String {
    let mais: String = (0..linhas).map(|i| format!("+linha {i}\n")).collect();
    format!("diff --git a/{nome} b/{nome}\n--- a/{nome}\n+++ b/{nome}\n@@ -0,0 +1,{linhas} @@\n{mais}")
}

fn tres_arquivos() -> String {
    format!("{}{}{}", arquivo("a.rs", 1), arquivo("b.rs", 1), arquivo("c.rs", 1))
}

#[test]
fn limiar_de_tres_arquivos_ou_cinquenta_linhas() {
    assert!(diff_merece_abrir(&tres_arquivos()));
    assert!(diff_merece_abrir(&arquivo("grande.rs", 50)));
    assert!(!diff_merece_abrir(&format!("{}{}", arquivo("a.rs", 10), arquivo("b.rs", 10))));
    assert!(!diff_merece_abrir(""), "sem diff, nada abre");
}

fn conversa() -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": "t1", "title": "Alfa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "Mude tudo.", "ok": true}, {"role": "agent", "text": ""}],
    }))
    .unwrap()
}

fn app(ligado: bool) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa());
        app.open_thread("t1");
        app
    });
    let mut p = h.state_mut().padroes();
    p.extras.paineis_proativos = ligado;
    h.state_mut().save_padroes(p);
    h.run_steps(3);
    h
}

/// O turno roda alguns quadros e termina concluído com o diff dado.
fn turno(h: &mut Harness<'static, Desktop>, diff: &str, durante: impl FnOnce(&mut Harness<'static, Desktop>)) {
    let (_tx, rx) = std::sync::mpsc::channel();
    h.state_mut().runs.insert("t1".into(), crate::desktop::Run { events: rx, session: None, started: 0.0, restart_queue: false, pause_queue: false, verifying: false });
    h.run_steps(2);
    durante(h);
    h.run_steps(1);
    h.state_mut().runs.remove("t1");
    let ultima = h.state_mut().threads[0].messages.last_mut().unwrap();
    ultima.text = "Feito.".into();
    ultima.ok = Some(true);
    ultima.diff = diff.into();
    h.run_steps(3);
}

#[test]
fn turno_que_mexe_em_tres_arquivos_abre_alteracoes() {
    let mut h = app(true);
    assert!(!h.state().t3.diff_open);
    turno(&mut h, &tres_arquivos(), |_| {});
    assert!(h.state().t3.diff_open, "o painel abriu sozinho no diff do turno");
}

#[test]
fn turno_pequeno_nao_abre() {
    let mut h = app(true);
    turno(&mut h, &arquivo("a.rs", 3), |_| {});
    assert!(!h.state().t3.diff_open);
}

#[test]
fn escolha_da_pessoa_durante_o_turno_vence() {
    let mut h = app(true);
    // Abriu e fechou? Fechou por último: o painel estava fechado no começo e aberto no meio.
    turno(&mut h, &tres_arquivos(), |h| h.state_mut().t3.diff_open = true);
    assert!(h.state().t3.diff_open, "continua como a pessoa deixou");
    let mut h = app(true);
    h.state_mut().t3.diff_open = true;
    h.run_steps(1);
    turno(&mut h, &tres_arquivos(), |h| h.state_mut().t3.diff_open = false);
    assert!(!h.state().t3.diff_open, "a pessoa fechou durante o turno: não reabre");
}

#[test]
fn ajuste_desligado_nao_abre() {
    let mut h = app(false);
    turno(&mut h, &tres_arquivos(), |_| {});
    assert!(!h.state().t3.diff_open);
}
