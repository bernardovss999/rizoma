// Método e interação de login que o app não conhece saem do estado; URL javascript não vira página.
use crate::contratos::provedor::decode_provider_auth_state;
use serde_json::json;

#[test]
fn login_futuro_nao_derruba_o_estado() {
    let method = json!({"id": "browser", "name": "Browser", "description": null, "type": "agent"});
    let decoded = decode_provider_auth_state(&json!({
        "instanceId": "cursor",
        "phase": "waiting",
        "flowId": null,
        "authorizationUrl": null,
        "expiresAt": null,
        "message": null,
        "methods": [method, {"id": "passkey", "name": "Browser", "description": null, "type": "passkey"}],
        "interaction": {"type": "passkey", "id": "passkey"},
        "credentialOwner": "keychain",
    })).unwrap();
    assert_eq!(decoded.methods.unwrap().len(), 1);
    assert!(decoded.interaction.is_none());
    assert!(decoded.credential_owner.is_none());

    let script = "javascript:alert(document.domain)";
    let browser = decode_provider_auth_state(&json!({
        "instanceId": "cursor",
        "phase": "waiting",
        "flowId": "flow",
        "authorizationUrl": null,
        "expiresAt": null,
        "message": null,
        "interaction": {"type": "browser", "id": "b", "url": script, "requiresConsent": true},
    })).unwrap();
    assert!(browser.interaction.is_none());
    assert!(decode_provider_auth_state(&json!({
        "instanceId": "cursor",
        "phase": "waiting",
        "flowId": "flow",
        "authorizationUrl": script,
        "expiresAt": null,
        "message": null,
    })).is_err());
    let page = decode_provider_auth_state(&json!({
        "instanceId": "cursor",
        "phase": "waiting",
        "flowId": "flow",
        "authorizationUrl": "https://cursor.com/login",
        "expiresAt": null,
        "message": null,
    })).unwrap();
    assert_eq!(page.authorization_url.as_deref(), Some("https://cursor.com/login"));
}
