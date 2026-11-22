use crate::agenda::{self, Agendado};

// A automação não guardava o projeto e não tinha o modo de sessão nova do T3.
#[test]
fn filtra_por_projeto_e_por_conversa_e_guarda_sessao_nova() {
    let a = Agendado { id: "a".into(), thread: "t1".into(), project: "site".into(), prompt: "um".into(), fresh_session: true, ..Agendado::default() };
    let b = Agendado { id: "b".into(), thread: "t2".into(), project: "api".into(), prompt: "dois".into(), ..Agendado::default() };
    let list = [a.clone(), b.clone()];
    assert_eq!(agenda::of_project(&list, "site").len(), 1);
    assert_eq!(agenda::of_project(&list, "").len(), 2);
    assert_eq!(agenda::of_thread(&list, "t2")[0].id, "b");
    let raw = serde_json::to_string(&a).unwrap();
    let back: Agendado = serde_json::from_str(&raw).unwrap();
    assert!(back.fresh_session);
    assert_eq!(back.project, "site");
    let legacy: Agendado = serde_json::from_str(r#"{"id":"v","thread":"t","prompt":"p","hour":8,"minute":0}"#).unwrap();
    assert!(!legacy.fresh_session && legacy.project.is_empty() && legacy.cron.is_empty());
}
