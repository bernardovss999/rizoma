// O painel de diff mostra o turno escolhido (lista "Turno N" com a hora, do mais novo ao mais velho), não só o último.
use crate::desktop::diff_turno::{self, Turno, hora_curta, rotulo, turnos};
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};

fn diff(arquivos: &[&str]) -> String {
    arquivos.iter().map(|a| format!("diff --git a/{a} b/{a}\n--- a/{a}\n+++ b/{a}\n@@ -1,1 +1,1 @@\n-x\n+y\n")).collect()
}

fn conversa() -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": "t-turnos", "title": "Três turnos", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Um.", "ok": true},
            {"role": "agent", "text": "Feito um.", "ok": true, "at": "2026-11-23 09:05:00", "diff": diff(&["a.rs", "b.rs", "c.rs"])},
            {"role": "user", "text": "Dois.", "ok": true},
            {"role": "agent", "text": "Feito dois.", "ok": true, "at": "2026-11-23 10:15:00", "diff": diff(&["d.rs", "e.rs"])},
            {"role": "user", "text": "Três.", "ok": true},
            {"role": "agent", "text": "Feito três.", "ok": true, "at": "2026-11-23 11:30:00", "diff": diff(&["f.rs"])},
        ],
    });
    serde_json::from_value(raw).unwrap()
}

#[test]
fn turnos_do_mais_novo_ao_mais_velho_com_hora() {
    let t = conversa();
    let lista = turnos(&t.messages);
    assert_eq!(
        lista,
        vec![
            Turno { indice: 5, numero: 3, hora: "11:30".into() },
            Turno { indice: 3, numero: 2, hora: "10:15".into() },
            Turno { indice: 1, numero: 1, hora: "09:05".into() },
        ]
    );
    assert_eq!(rotulo(&lista, None), "Última resposta");
    assert_eq!(rotulo(&lista, Some(5)), "Última resposta", "o último escolhido à mão ainda é a última resposta");
    assert_eq!(rotulo(&lista, Some(3)), "Turno 2");
    assert_eq!(rotulo(&lista, Some(0)), "Última resposta", "mensagem sem diff não é turno");
    assert_eq!(hora_curta("2026-11-23 09:05:00"), "09:05");
    assert_eq!(hora_curta(""), "");
}

fn espera(h: &mut Harness<'static, Desktop>, rotulo: &str) -> bool {
    for _ in 0..80 {
        h.run_steps(2);
        if h.query_by_label_contains(rotulo).is_some() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

#[test]
fn escolher_o_turno_troca_o_diff_e_abrir_diff_do_cartao_vai_ao_turno_dele() {
    let mut h = Harness::builder().with_size(vec2(1400.0, 1800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(conversa());
    h.state_mut().open_thread("t-turnos");
    h.state_mut().t3.diff_open = true;
    assert!(espera(&mut h, "0 de 1 arquivos vistos"), "abre no último turno (1 arquivo)");
    let horas = |h: &Harness<'static, Desktop>| h.query_all_by_label("10:15").count();
    let antes = horas(&h);
    h.get_by_label("Escolher o turno do diff").click();
    h.run_steps(3);
    assert_eq!(horas(&h), antes + 1, "cada turno mostra a hora na lista");
    h.get_by_label("Turno 2").click();
    assert!(espera(&mut h, "0 de 2 arquivos vistos"), "o turno 2 mexeu em 2 arquivos");
    assert_eq!(horas(&h), antes, "a lista fecha depois da escolha");
    assert!(h.query_by_label("Turno 2").is_some(), "o chip diz qual turno está aberto");
    // O "Abrir diff" do cartão de um turno abre o diff dele (os cartões na tela são os dos turnos 2 e 3).
    h.query_all_by_label("Abrir diff").last().expect("cartão do turno 3").click();
    assert!(espera(&mut h, "0 de 1 arquivos vistos"), "o cartão do último turno abre o diff dele");
    assert_eq!(diff_turno::escolhido(&h.ctx, "t-turnos"), Some(5));
    h.query_all_by_label("Abrir diff").next().expect("cartão do turno 2").click();
    assert!(espera(&mut h, "0 de 2 arquivos vistos"), "o cartão do turno 2 abre o diff dele");
    assert_eq!(diff_turno::escolhido(&h.ctx, "t-turnos"), Some(3));
    h.get_by_label("Escolher o turno do diff").click();
    h.run_steps(3);
    h.get_by_label("Turno 1").click();
    assert!(espera(&mut h, "0 de 3 arquivos vistos"), "o primeiro turno mexeu em 3 arquivos");
    // Voltar ao último pela lista segue os turnos novos.
    h.get_by_label("Escolher o turno do diff").click();
    h.run_steps(3);
    h.get_by_label("Turno 3").click();
    assert!(espera(&mut h, "0 de 1 arquivos vistos"));
    assert_eq!(diff_turno::escolhido(&h.ctx, "t-turnos"), None);
}
