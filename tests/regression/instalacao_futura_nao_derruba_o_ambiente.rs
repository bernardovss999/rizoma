// Instalação que esta versão não conhece, ou ficha incompleta, sai do descritor em vez de falhar o ambiente.
use crate::contratos::ambiente::{decode_server_installation, installation_json};
use serde_json::json;

#[test]
fn instalacao_futura_nao_derruba_o_ambiente() {
    assert!(decode_server_installation(&json!({"kind": "future-manager"})).is_none());
    assert!(decode_server_installation(&json!({"kind": "npm-global"})).is_none());
    assert!(decode_server_installation(&json!({"kind": "t3-launcher", "launcher": "t3"})).is_none());

    let global = decode_server_installation(&json!({"kind": "npm-global", "prefix": "/opt/node"})).unwrap();
    assert_eq!(installation_json(&global), json!({"kind": "npm-global", "prefix": "/opt/node"}));

    let spaced = decode_server_installation(&json!({"kind": "t3-launcher", "launcher": "/opt/bin/t3 ", "baseDir": " /data/t3 "})).unwrap();
    assert_eq!(installation_json(&spaced)["launcher"], "/opt/bin/t3 ");
    assert_eq!(installation_json(&spaced)["baseDir"], " /data/t3 ");
}
