// Bug: "Perguntar a várias IAs" gravava a segunda conversa no título, ainda sem a mensagem, e o git do ponto
// segurava o envio antes da gravação seguinte — a conversa B ficava vazia.
use super::{app, Target};
use super::super::inicio::{fotos_da_gravacao, limpar_fotos_da_gravacao};
use egui_kittest::kittest::Queryable;

#[test]
fn segunda_conversa_nao_e_gravada_sem_a_mensagem() {
    let fake = |label: &str| crate::harness::Harness {
        label: label.into(),
        delivery: crate::harness::Delivery::Cli { exe: std::env::temp_dir().join("rizoma-nao-existe.exe"), style: crate::harness::Style::Claude },
    };
    let mut h = app(|app| {
        app.harnesses = vec![fake("Agente A"), fake("Agente B")];
        app.target = Some(Target::Cli { label: "Agente A".into() });
        app.t3.varias = vec!["Agente A".into(), "Agente B".into()];
        app.t3.mode = "create".into();
        app.access = "full".into();
        app.composer = "Explique o projeto".into();
    });
    h.run_steps(2);
    limpar_fotos_da_gravacao();
    h.get_by_label("Enviar").click();
    h.run_steps(4);
    let fotos = fotos_da_gravacao();
    let mut viu_duas = false;
    for foto in &fotos {
        if foto.len() >= 2 {
            assert!(foto.iter().all(|n| *n >= 1), "conversa gravada sem a mensagem: {fotos:?}");
            viu_duas = true;
            break;
        }
    }
    assert!(viu_duas, "não gravou as duas conversas: {fotos:?}");
    let threads = &h.state().threads;
    assert_eq!(threads.len(), 2);
    assert!(threads.iter().all(|t| t.messages.iter().any(|m| m.role == crate::threads::Role::User && m.text.contains("Explique o projeto"))));
}
