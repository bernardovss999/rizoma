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
    // v0.2.7: as IAs dividem uma conversa só. A regra que segue valendo: nenhuma gravação leva a conversa sem a mensagem.
    let fotos = fotos_da_gravacao();
    assert!(!fotos.is_empty(), "não gravou a conversa");
    for foto in &fotos {
        assert!(foto.iter().all(|n| *n >= 1), "conversa gravada sem a mensagem: {fotos:?}");
    }
    let threads = &h.state().threads;
    assert_eq!(threads.len(), 1, "uma conversa com as duas IAs");
    assert_eq!(threads[0].participants.len(), 2);
    assert!(threads[0].messages.iter().any(|m| m.role == crate::threads::Role::User && m.text.contains("Explique o projeto")));
}
