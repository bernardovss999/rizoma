// Contrato de controle de código-fonte: espécie de host desconhecido aceita com padrão, pedido de mudança, clonar/publicar, descoberta com contas, entrar e mensagens de erro (sourceControl.ts).
use crate::contratos::controle_fonte_contrato::*;
use serde_json::json;

#[test]
fn especie_aceita_host_desconhecido_com_padrao() {
    assert_eq!(decode_source_control_provider_kind(" gitea-self "), Some("gitea-self".into()));
    for ruim in ["", "GitHub", "1host", "a_b", &"a".repeat(65)] {
        assert_eq!(decode_source_control_provider_kind(ruim), None, "{ruim}");
    }
    assert!(decode_source_control_provider_info(&json!({"kind": "forgejo", "name": " Codeberg ", "baseUrl": ""})).is_ok());
}

#[test]
fn pedido_de_mudanca_valida_e_apara() {
    let pr = json!({
        "provider": "github", "number": 42, "title": "  Fix  ", "url": "https://x", "baseRefName": "main",
        "headRefName": "feat", "state": "merged", "updatedAt": {"_tag": "Some", "value": "2026-01-01T00:00:00Z"},
        "closedAt": null, "headRepositoryOwnerLogin": null
    });
    let v = decode_change_request(&pr).unwrap();
    assert_eq!(v["title"], "Fix");
    assert_eq!(v["updatedAt"], "2026-01-01T00:00:00Z");
    assert!(v.get("isDraft").is_none());
    let sem_data = json!({"provider": "github", "number": 1, "title": "t", "url": "u", "baseRefName": "a", "headRefName": "b", "state": "open"});
    assert_eq!(decode_change_request(&sem_data).unwrap()["updatedAt"], serde_json::Value::Null);
    let mut ruim = pr.clone();
    ruim["number"] = json!(0);
    assert_eq!(decode_change_request(&ruim).unwrap_err(), "number inválido");
    let mut ruim = pr.clone();
    ruim["state"] = json!("draft");
    assert!(decode_change_request(&ruim).is_err());
    let mut ruim = pr;
    ruim["baseRefName"] = json!("  ");
    assert!(decode_change_request(&ruim).is_err());
}

#[test]
fn clonar_e_publicar() {
    assert!(decode_source_control_clone_repository_input(&json!({"destinationPath": "C:/r", "protocol": "ssh"})).is_ok());
    assert!(decode_source_control_clone_repository_input(&json!({"destinationPath": "C:/r", "protocol": "git"})).is_err());
    assert!(decode_source_control_clone_repository_result(&json!({"cwd": "c", "remoteUrl": "r", "repository": null})).is_ok());
    let repo = json!({"provider": "gitlab", "nameWithOwner": "a/b", "url": "u", "sshUrl": "s"});
    assert!(decode_source_control_publish_repository_result(&json!({"repository": repo, "remoteName": "origin", "remoteUrl": "r", "branch": "main", "status": "remote_added"})).is_ok());
    assert!(decode_source_control_publish_repository_input(&json!({"cwd": "c", "provider": "github", "repository": "a/b", "visibility": "internal"})).is_err());
}

#[test]
fn descoberta_com_autenticacao_e_contas() {
    let r = json!({
        "versionControlSystems": [{"kind": "git", "implemented": true, "label": "Git", "status": "available", "version": {"_tag": "Some", "value": "2.45"}, "installHint": "x", "detail": {"_tag": "None"}}],
        "sourceControlProviders": [{"kind": "github", "label": "GitHub", "status": "missing", "version": {"_tag": "None"}, "installHint": "gh", "detail": {"_tag": "None"},
            "auth": {"status": "authenticated", "account": "me", "host": "github.com", "detail": null,
                     "accounts": [{"host": "github.com", "account": "me", "active": true, "authenticated": true, "environmentVariable": "GH_TOKEN"}]},
            "appSignIn": true}]
    });
    let v = decode_source_control_discovery_result(&r).unwrap();
    assert_eq!(v["versionControlSystems"][0]["version"], "2.45");
    assert_eq!(v["sourceControlProviders"][0]["auth"]["accounts"][0]["environmentVariable"], "GH_TOKEN");
    let mut ruim = r;
    ruim["versionControlSystems"][0]["kind"] = json!("svn");
    assert!(decode_source_control_discovery_result(&ruim).unwrap_err().contains("versionControlSystems[0].kind"));
}

#[test]
fn entrar_acesso_e_erros() {
    assert!(decode_source_control_sign_in_prompt(&json!({"userCode": "ABCD-1234", "verificationUri": "https://github.com/login/device", "expiresAt": 1700000000000u64})).is_ok());
    assert!(decode_source_control_app_access(&json!({"status": "not-covered"})).is_ok());
    assert!(decode_source_control_app_access(&json!({"status": "maybe"})).is_err());
    assert!(decode_source_control_starred_input(&json!({"provider": "github", "host": "github.com", "repository": "a/b"})).is_ok());
    assert_eq!(source_control_provider_error_message("github", "listChangeRequests", "boom"), "Source control provider github failed in listChangeRequests: boom");
    assert_eq!(source_control_repository_error_message("gitlab", "clone", "denied"), "Source control repository operation clone failed for gitlab: denied");
    assert_eq!(source_control_sign_in_error_message("expirou"), "expirou");
    assert!(SOURCE_CONTROL_SIGN_IN_FAILURE.contains(&"not-started"));
}
