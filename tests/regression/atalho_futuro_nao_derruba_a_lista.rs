use crate::contratos::atalhos::decode_resolved;
use serde_json::json;

// Um comando de atalho que esta versão não conhece derrubava a lista inteira no T3 antigo.
#[test]
fn comando_desconhecido_sai_e_o_resto_fica() {
    let shortcut = json!({"key":"p","metaKey":false,"ctrlKey":false,"shiftKey":false,"altKey":false,"modKey":true});
    let parsed = decode_resolved(&json!([
        {"command":"terminal.toggle","shortcut": shortcut},
        {"command":"someFuture.toggle","shortcut": shortcut},
        "garbage",
        {"command":"composer.dictation","shortcut": {"key":" ","metaKey":true,"ctrlKey":false,"shiftKey":false,"altKey":false,"modKey":false}}
    ]));
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].command, "terminal.toggle");
    assert_eq!(parsed[1].shortcut.key, " ");
}
