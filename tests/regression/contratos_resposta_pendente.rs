// Respostas a perguntas do agente: opção por valor ou rótulo, texto livre, múltipla escolha e anexos (porte do pendingUserInput.test.ts).
use crate::contratos::resposta_pendente::*;
use std::collections::HashMap;

fn op(label: &str, value: Option<&str>) -> OpcaoPergunta {
    OpcaoPergunta { label: label.into(), value: value.map(Into::into) }
}
fn simples() -> PerguntaPendente {
    PerguntaPendente { id: "scope".into(), options: vec![op("Orchestration-first", None), op("Node.js", None)], ..Default::default() }
}
fn nativa() -> PerguntaPendente {
    PerguntaPendente { id: "result".into(), options: vec![op("Result", Some(" first\t")), op("Result", Some("second"))], allow_custom_answer: Some(false), ..Default::default() }
}
fn r(sel: &[&str], livre: Option<&str>) -> RascunhoResposta {
    RascunhoResposta {
        selected_option_values: (!sel.is_empty()).then(|| sel.iter().map(|s| s.to_string()).collect()),
        custom_answer: livre.map(Into::into),
        ..Default::default()
    }
}
fn t(s: &str) -> Option<RespostaPendente> {
    Some(RespostaPendente::Texto(s.into()))
}

#[test]
fn resposta_exata_livre_e_opcoes() {
    let q = PerguntaPendente { initial_answer: Some("  Proposed message\n".into()), ..simples() };
    for s in ["  Proposed message\n", "  Edited message\n\n", "", " \n"] {
        assert_eq!(resolve_pending_user_input_answer(&q, Some(&r(&[], Some(s)))), t(s));
    }
    assert_eq!(set_pending_user_input_custom_answer(&q, Some(&r(&["Orchestration-first"], None)), ""), r(&[], Some("")));
    assert_eq!(resolve_pending_user_input_answer(&simples(), Some(&r(&["Orchestration-first"], Some("Keep it")))), t("Keep it"));
    assert_eq!(resolve_pending_user_input_answer(&nativa(), Some(&r(&["second"], Some("Use another")))), t("second"));
    assert_eq!(resolve_pending_user_input_answer(&nativa(), Some(&r(&["Result", "unknown"], None))), None);
    assert_eq!(resolve_pending_user_input_answer(&simples(), Some(&r(&[" Node.js "], None))), t("Node.js"));
    let texto = PerguntaPendente { id: "notes".into(), ..Default::default() };
    let opcional = PerguntaPendente { required: Some(false), ..texto.clone() };
    assert_eq!(resolve_pending_user_input_answer(&opcional, None), t(""));
    assert_eq!(resolve_pending_user_input_answer(&opcional, Some(&r(&[], Some(" ")))), t(""));
    assert_eq!(resolve_pending_user_input_answer(&texto, Some(&r(&[], Some(" ")))), None);
    assert_eq!(resolve_pending_user_input_answer(&PerguntaPendente { required: Some(true), ..texto }, Some(&r(&[], Some("")))), None);
}

#[test]
fn anexos_respondem_sem_texto() {
    let anexo = |n: usize, bloq: bool, sel: &[&str]| RascunhoResposta { attachment_count: n, attachments_blocked: bloq, ..r(sel, None) };
    assert_eq!(resolve_pending_user_input_answer(&simples(), Some(&anexo(1, false, &[]))), t(""));
    assert_eq!(resolve_pending_user_input_answer(&simples(), Some(&anexo(1, false, &["Node.js"]))), t("Node.js"));
    assert_eq!(resolve_pending_user_input_answer(&simples(), Some(&anexo(1, true, &[]))), None);
    let sem_livre = PerguntaPendente { allow_custom_answer: Some(false), ..simples() };
    assert_eq!(resolve_pending_user_input_answer(&sem_livre, Some(&anexo(1, false, &[]))), None);
}

#[test]
fn alternar_opcoes_de_mesmo_rotulo_e_conjunto_de_respostas() {
    let multi = PerguntaPendente { multi_select: true, ..nativa() };
    let um = toggle_pending_user_input_option_selection(&multi, None, " first\t");
    let dois = toggle_pending_user_input_option_selection(&multi, Some(&um), "second");
    let mapa = |d: RascunhoResposta| HashMap::from([("result".to_owned(), d)]);
    assert_eq!(
        build_pending_user_input_answers(std::slice::from_ref(&multi), &mapa(dois.clone())),
        Some(HashMap::from([("result".to_owned(), RespostaPendente::Lista(vec![" first\t".into(), "second".into()]))]))
    );
    let so_segundo = toggle_pending_user_input_option_selection(&multi, Some(&dois), " first\t");
    assert_eq!(
        build_pending_user_input_answers(std::slice::from_ref(&multi), &mapa(so_segundo)),
        Some(HashMap::from([("result".to_owned(), RespostaPendente::Lista(vec!["second".into()]))]))
    );
    let q = nativa();
    let primeiro = toggle_pending_user_input_option_selection(&q, None, " first\t");
    assert!(is_pending_user_input_option_selected(&q, Some(&primeiro), " first\t"));
    assert!(!is_pending_user_input_option_selected(&q, Some(&primeiro), "second"));
    assert_eq!(build_pending_user_input_answers(std::slice::from_ref(&q), &mapa(primeiro.clone())), Some(HashMap::from([("result".to_owned(), RespostaPendente::Texto(" first\t".into()))])));
    assert_eq!(toggle_pending_user_input_option_selection(&q, Some(&primeiro), "Result"), primeiro);
    assert_eq!(set_pending_user_input_custom_answer(&q, None, "Other"), RascunhoResposta::default());
    assert_eq!(build_pending_user_input_answers(std::slice::from_ref(&q), &mapa(r(&[], Some("Other")))), None);
    assert_eq!(
        build_pending_user_input_answers(std::slice::from_ref(&q), &mapa(r(&["second"], Some("stale draft")))),
        Some(HashMap::from([("result".to_owned(), RespostaPendente::Texto("second".into()))]))
    );
}
