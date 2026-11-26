// Bug: no modo Criar o Codex fica mudo (ok vazio) enquanto o gancho userPromptSubmit roda, e a falha não aparece.
use super::*;
use std::{path::PathBuf, sync::mpsc};

fn gancho(method: &str, turn_id: &str, status: &str, message: &str, erro: &str) -> String {
    let entries = if erro.is_empty() {
        "[]".to_string()
    } else {
        format!(r#"[{{"kind":"error","text":{}}}]"#, serde_json::to_string(erro).unwrap())
    };
    format!(
        r#"{{"method":"{method}","params":{{"threadId":"s","turnId":{turn_id},"run":{{"id":"h1","eventName":"userPromptSubmit","status":"{status}","statusMessage":{message},"executionMode":"sync","handlerType":"command","scope":"turn","sourcePath":"gancho.py","displayOrder":0,"startedAt":1,"entries":{entries}}}}}}}"#,
        message = serde_json::to_string(message).unwrap(),
    )
}

fn driver_com_thread() -> (Live, Driver) {
    let req = Request::new(Provider::Codex, PathBuf::new(), "responda apenas OK", PathBuf::new());
    let (tx, _rx) = mpsc::channel();
    let live = Live::new(Provider::Codex, tx);
    let mut driver = Driver::new(req);
    driver.line(&live, r#"{"id":"rizoma-thread","result":{"thread":{"id":"s"}}}"#);
    (live, driver)
}

#[test]
fn gancho_do_codex_aparece_antes_do_turno_e_a_falha_entra_na_conversa() {
    let (live, mut driver) = driver_com_thread();
    // O gancho dispara com turnId nulo, antes de existir id de turno: o filtro `belongs` jogava fora.
    let eventos = driver.line(&live, &gancho("hook/started", "null", "running", "Consultar Obsidian", ""));
    let texto = format!("{eventos:?}");
    assert!(texto.contains("Consultar Obsidian"), "o começo do gancho sumiu: {eventos:?}");

    driver.line(&live, r#"{"id":"rizoma-turn","result":{"turn":{"id":"t"}}}"#);
    let falha = driver.line(&live, &gancho("hook/completed", "\"t\"", "failed", "Consultar Obsidian", "o script não respondeu"));
    let texto = format!("{falha:?}");
    assert!(texto.contains("o script não respondeu"), "a falha do gancho sumiu: {falha:?}");

    let (_, titulo) = crate::t3::timeline::step_title("gancho", "Consultar Obsidian — o script não respondeu", true);
    assert!(titulo.contains("o script não respondeu"), "a conversa não mostra o motivo: {titulo}");
}
