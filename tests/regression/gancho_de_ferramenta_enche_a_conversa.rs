// Bug: cada gancho de ferramenta do Codex (antes e depois de cada comando) virava um passo na conversa.
use super::*;
use std::{path::PathBuf, sync::mpsc};

fn gancho(method: &str, evento: &str, status: &str) -> String {
    format!(r#"{{"method":"{method}","params":{{"threadId":"s","turnId":"t","run":{{"id":"h","eventName":"{evento}","status":"{status}","entries":[]}}}}}}"#)
}

#[test]
fn gancho_de_ferramenta_em_andamento_nao_vira_passo_mas_a_falha_aparece() {
    let req = Request::new(Provider::Codex, PathBuf::new(), "oi", PathBuf::new());
    let (tx, _rx) = mpsc::channel();
    let live = Live::new(Provider::Codex, tx);
    let mut driver = Driver::new(req);
    driver.line(&live, r#"{"id":"rizoma-thread","result":{"thread":{"id":"s"}}}"#);
    driver.line(&live, r#"{"id":"rizoma-turn","result":{"turn":{"id":"t"}}}"#);
    for evento in ["preToolUse", "postToolUse", "stop"] {
        let passos = driver.line(&live, &gancho("hook/started", evento, "running"));
        assert!(passos.is_empty(), "{evento} virou passo: {passos:?}");
    }
    for evento in ["userPromptSubmit", "sessionStart"] {
        assert!(!driver.line(&live, &gancho("hook/started", evento, "running")).is_empty(), "{evento} segura o turno e precisa aparecer");
    }
    let falha = driver.line(&live, &gancho("hook/completed", "preToolUse", "failed"));
    assert!(format!("{falha:?}").contains("preToolUse"), "a falha sumiu: {falha:?}");
}
