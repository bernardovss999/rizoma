// Rolar a conversa pela roda e abrir o painel lateral (a coluna estreita): o parágrafo lido continua no topo (T3 #41184).
use crate::desktop::*;
use eframe::egui::{self, Pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};

const PARAGRAFO: &str = "palavras que quebram em linhas diferentes conforme a largura da coluna da conversa muda quando o painel abre ou fecha";
const TURNOS: usize = 2;
const PARAGRAFOS: usize = 30;

fn conversa() -> crate::threads::Thread {
    let mut mensagens = Vec::new();
    for m in 0..TURNOS {
        mensagens.push(serde_json::json!({"role": "user", "text": format!("Pergunta {m}"), "ok": true}));
        let texto: Vec<String> = (0..PARAGRAFOS).map(|p| format!("Trecho{m}x{p} {PARAGRAFO} {PARAGRAFO}.")).collect();
        mensagens.push(serde_json::json!({"role": "agent", "text": texto.join("\n\n"), "ok": true}));
    }
    let raw = serde_json::json!({
        "id": "t1", "title": "Conversa longa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": mensagens,
    });
    serde_json::from_value(raw).unwrap()
}

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1180.0, 820.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa());
        app.open_thread("t1");
        app
    });
    h.run_steps(10);
    h
}

/// O trecho cujo parágrafo cobre a altura `y` (dentro da conversa).
fn trecho_em(h: &Harness<'static, Desktop>, y: f32) -> Option<String> {
    (0..TURNOS).flat_map(|m| (0..PARAGRAFOS).map(move |p| format!("Trecho{m}x{p}"))).find(|t| {
        h.query_by_label_contains(&format!("{t} ")).is_some_and(|n| n.rect().top() <= y && n.rect().bottom() >= y)
    })
}

fn topo_do(h: &Harness<'static, Desktop>, trecho: &str) -> f32 {
    h.query_by_label_contains(&format!("{trecho} ")).expect("trecho na tela").rect().top()
}

/// A roda do mouse sobre a conversa (negativo desce).
fn rodar(h: &mut Harness<'static, Desktop>, dy: f32) {
    h.input_mut().events.push(egui::Event::PointerMoved(Pos2::new(560.0, 400.0)));
    h.step();
    h.input_mut().events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, dy), modifiers: Default::default() });
    h.run_steps(8);
}

#[test]
fn abrir_e_fechar_o_painel_mantem_o_paragrafo_lido_no_topo() {
    let mut h = app();
    rodar(&mut h, 900.0);
    let y = 200.0;
    let lido = trecho_em(&h, y).expect("um parágrafo cobre o topo da leitura");
    assert_ne!(lido, "Trecho0x0", "a roda tirou a conversa do começo");
    let antes = topo_do(&h, &lido);
    h.state_mut().t3.diff_open = true;
    h.run_steps(12);
    assert_eq!(trecho_em(&h, y).as_deref(), Some(lido.as_str()), "com o painel aberto o parágrafo lido continua no lugar (topo antes {antes}, depois {})", topo_do(&h, &lido));
    h.state_mut().t3.diff_open = false;
    h.run_steps(12);
    assert_eq!(trecho_em(&h, y).as_deref(), Some(lido.as_str()), "ao fechar o painel também (topo {})", topo_do(&h, &lido));
    // A âncora é o ponto do texto no bloco (como a linha do T3): de volta à largura antiga, erra menos de uma linha.
    assert!((topo_do(&h, &lido) - antes).abs() < 27.0, "voltou ao mesmo ponto: {antes} → {}", topo_do(&h, &lido));
}

#[test]
fn rolar_depois_de_abrir_o_painel_continua_livre() {
    // A âncora não prende a leitura: com o painel aberto, a roda segue rolando normalmente.
    let mut h = app();
    rodar(&mut h, 900.0);
    h.state_mut().t3.diff_open = true;
    h.run_steps(12);
    let lido = trecho_em(&h, 200.0).expect("parágrafo no topo");
    rodar(&mut h, 300.0);
    assert_ne!(trecho_em(&h, 200.0), Some(lido), "a roda mudou o parágrafo do topo");
}

#[test]
fn no_fim_abrir_o_painel_continua_no_fim() {
    // Seguindo o fim (o `liveFollowEnabled` do T3), não há âncora: a conversa continua no fim.
    let mut h = app();
    assert!(h.query_by_label_contains("Rolar até o fim").is_none(), "abre no fim");
    h.state_mut().t3.diff_open = true;
    h.run_steps(12);
    assert!(h.query_by_label_contains("Rolar até o fim").is_none(), "com o painel aberto, ainda no fim");
}
