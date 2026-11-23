// Contrato do ambiente: plataforma compatível adiante, capacidades com padrão, descritor e agrupamento do repositório pela origem (environment.ts).
use crate::contratos::ambiente_contrato::*;
use serde_json::json;

#[test]
fn plataforma_capacidades_e_descritor() {
    let p = decode_platform(&json!({"os": "windows", "arch": "x64", "machine": "spaceship"})).unwrap();
    assert_eq!((p.os.as_str(), p.machine), ("windows", None));
    assert_eq!(decode_platform(&json!({"os": "darwin", "arch": "arm64", "machine": "laptop"})).unwrap().machine.as_deref(), Some("laptop"));
    assert!(decode_platform(&json!({"os": "beos", "arch": "x64"})).is_err());
    let c = decode_capabilities(&json!({"sideChats": true, "issues": false, "fileAttachments": {"maxUploadBytes": 1024}})).unwrap();
    assert!(!c.repository_identity && c.tem("sideChats") && !c.tem("issues"));
    assert_eq!(c.file_attachments_max_upload_bytes, Some(1024));
    assert!(decode_capabilities(&json!({"fileAttachments": {"maxUploadBytes": 0}})).is_err());
    let d = decode_environment_descriptor(&json!({"environmentId": "local", "label": "Este PC", "platform": {"os": "windows", "arch": "x64"}, "serverVersion": "0.1.8", "capabilities": {"repositoryIdentity": true}})).unwrap();
    assert!(d.capabilities.repository_identity);
    assert_eq!(d.orchestration_protocol_version, None);
    assert!(is_environment_machine_kind("mac-mini") && !is_environment_machine_kind("tablet"));
    assert_eq!(decode_scoped_ref(&json!({"environmentId": "e", "threadId": "t"}), "threadId").unwrap(), ("e".into(), "t".into()));
}

#[test]
fn identidade_do_repositorio_agrupa_pela_origem() {
    let fork = decode_repository_identity(&json!({"canonicalKey": "github.com/eu/t3code", "locator": {"source": "git-remote", "remoteName": "origin", "remoteUrl": "git@github.com:eu/t3code.git"},
        "displayName": "eu/t3code", "origin": {"canonicalKey": "github.com/pingdotgg/t3code", "displayName": "pingdotgg/t3code"}})).unwrap();
    assert_eq!(repository_grouping_key_of(&fork), "github.com/pingdotgg/t3code");
    assert_eq!(repository_grouping_display_name_of(&fork), Some("pingdotgg/t3code"));
    let sem_nome = decode_repository_identity(&json!({"canonicalKey": "k", "locator": {"source": "git-remote", "remoteName": "o", "remoteUrl": "u"}, "origin": {"canonicalKey": "up"}})).unwrap();
    assert_eq!(repository_grouping_display_name_of(&sem_nome), Some("up"));
    let proprio = decode_repository_identity(&json!({"canonicalKey": "k", "locator": {"source": "git-remote", "remoteName": "o", "remoteUrl": "u"}, "displayName": "eu/x"})).unwrap();
    assert_eq!((repository_grouping_key_of(&proprio), repository_grouping_display_name_of(&proprio)), ("k", Some("eu/x")));
    assert!(decode_repository_identity(&json!({"canonicalKey": "k", "locator": {"source": "svn", "remoteName": "o", "remoteUrl": "u"}})).is_err());
}
