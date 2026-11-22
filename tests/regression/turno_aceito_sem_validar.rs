use super::*;
use std::time::Duration;
// O teto é de 60 s como nos outros testes que sobem o binário de teste como filho: com a suíte inteira em paralelo,
// o Windows demora a abrir o processo e 10 s estouravam sem haver travamento.

// Bug: uma resposta bem-sucedida do CLI permitia avançar mesmo com o teste falhando.
#[test]
fn falha_no_verificador_substitui_o_sucesso_do_provedor() {
    let mut plan = tests::plano_filho("eco", "tarefa", false);
    plan.verification = Some(crate::verify::Checks {
        command: vec!["git".into(), "rizoma-verificador-de-teste-inexistente".into()],
        ..Default::default()
    });
    plan.telemetry = true;
    let session = spawn_plan(plan, || {}).unwrap();
    let events = tests::espera_fim(&session, Duration::from_secs(60));
    assert!(matches!(events.iter().find(|e| matches!(e, Event::Verified(_))), Some(Event::Verified(r)) if r.failed()));
    assert!(matches!(events.last(), Some(Event::Done { ok: false, .. })));
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Done { .. })).count(), 1);
}

#[test]
fn primeiro_texto_ignora_delta_de_espaco() {
    let (tx, rx) = mpsc::channel();
    let mut stream = Stream::new(tx, Box::new(|| {}), false);
    stream.started_at = Some(Clock::now());
    stream.push(Event::Text(" ".into()));
    stream.push(Event::Text("conteúdo".into()));
    let events: Vec<_> = rx.try_iter().collect();
    assert_eq!(events[0], Event::Text(" ".into()));
    assert!(matches!(events[1], Event::FirstText(_)));
    assert_eq!(events[2], Event::Text("conteúdo".into()));
}


// Bug: o verificador de uma consulta não via o texto retornado pelo CLI.
#[test]
fn verificador_recebe_resposta_no_stdin() {
    let root = super::unique_temp_dir("verificador-resposta");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("expected.txt"), "tarefa").unwrap();
    let mut plan = tests::plano_filho("eco", "tarefa", false);
    plan.cwd = root.clone();
    plan.verification = Some(crate::verify::Checks {
        command: vec!["git".into(), "diff".into(), "--no-index".into(), "--".into(), "expected.txt".into(), "-".into()],
        ..Default::default()
    });
    let session = spawn_plan(plan, || {}).unwrap();
    let events = tests::espera_fim(&session, Duration::from_secs(60));
    assert!(matches!(events.last(), Some(Event::Done { ok: true, .. })), "{events:?}");
    std::fs::remove_dir_all(root).unwrap();
}
