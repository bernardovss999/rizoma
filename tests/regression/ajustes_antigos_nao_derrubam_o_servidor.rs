// Ajustes gravados por uma versão mais nova não derrubam o snapshot deste app.
use serde_json::json;

use crate::contratos::ajustes::{
    decode_claude_settings, decode_client_server_settings_patch, decode_client_settings,
    decode_client_settings_patch, decode_server_settings, decode_server_settings_patch,
    default_server_settings, encode_server_settings, global_idle_compaction, idle_compaction_patch,
    older_device_hosts, required_scopes_for_project_mutation, resolve_idle_compaction,
    resolve_project_provider_instance_enabled, resolve_provider_instance_enabled, with_idle_compaction,
    PROJECT_SCOPED_SERVER_SETTING_KEYS,
};
use crate::contratos::segredo::{environment_string_only, environment_to_memory, environment_to_wire};

#[test]
fn patch_do_cliente_deixa_o_tema_de_fora() {
    let patch = decode_client_server_settings_patch(&json!({
        "newWorktreesStartFromOrigin": false,
        "defaultTheme": "grove",
        "defaultThemeSetAt": "2026-11-13T00:00:00.000Z",
        "defaultAppearance": "dark",
        "defaultAppearanceSetAt": "2026-11-13T00:00:00.000Z"
    }))
    .unwrap();
    assert_eq!(patch, json!({ "newWorktreesStartFromOrigin": false }));
}

#[test]
fn limpeza_antiga_continua_desligada_e_regra_incompleta_nao_entra_no_projeto() {
    let fresh = decode_server_settings(&json!({})).unwrap();
    assert!(fresh["worktreeCleanup"].is_null());
    assert_eq!(
        fresh["storageCleanup"],
        json!({
            "worktreeAfterDays": null,
            "worktreeSettledAfterDays": null,
            "worktreeOnMerge": false,
            "worktreeOnDelete": false,
            "worktreeUnchanged": false,
            "worktreeKeepWhen": "uncommitted-changes",
            "browserArtifactsAfterDays": null,
            "logsAfterDays": null
        })
    );
    assert_eq!(
        decode_server_settings_patch(&json!({
            "worktreeCleanup": { "mode": "custom", "rules": { "worktreeAfterDays": 8 } }
        }))
        .unwrap(),
        json!({ "worktreeCleanup": { "mode": "custom", "rules": { "worktreeAfterDays": 8 } } })
    );
    assert!(decode_server_settings(&json!({
        "projectSettingsOverrides": {
            "project": { "worktreeCleanup": { "mode": "custom", "rules": { "worktreeAfterDays": 8 } } }
        }
    }))
    .is_err());
    let stored = decode_server_settings(&json!({
        "projectSettingsOverrides": {
            "project": {
                "worktreeCleanup": {
                    "mode": "custom",
                    "rules": {
                        "worktreeAfterDays": null,
                        "worktreeOnMerge": false,
                        "worktreeOnDelete": false,
                        "worktreeUnchanged": false
                    }
                }
            }
        }
    }))
    .unwrap();
    assert_eq!(stored["projectSettingsOverrides"]["project"]["worktreeCleanup"]["rules"]["worktreeSettledAfterDays"], json!(null));
    assert_eq!(
        stored["projectSettingsOverrides"]["project"]["worktreeCleanup"]["rules"]["worktreeKeepWhen"],
        "uncommitted-changes"
    );
    let older = decode_server_settings(&json!({
        "worktreeCleanup": {
            "mode": "custom",
            "rules": {
                "worktreeAfterDays": 8,
                "worktreeOnMerge": false,
                "worktreeOnDelete": false,
                "worktreeUnchanged": false
            }
        }
    }))
    .unwrap();
    assert_eq!(older["worktreeCleanup"]["rules"]["worktreeKeepWhen"], "uncommitted-changes");
    assert_eq!(
        decode_server_settings_patch(&json!({ "storageCleanup": { "worktreeKeepWhen": "tracked-changes" } })).unwrap(),
        json!({ "storageCleanup": { "worktreeKeepWhen": "tracked-changes" } })
    );
    assert!(decode_server_settings_patch(&json!({ "storageCleanup": { "worktreeKeepWhen": "unknown" } })).is_err());
}

#[test]
fn cliente_confirma_terminal_e_nao_liga_aviso_sozinho() {
    let client = decode_client_settings(&json!({})).unwrap();
    assert_eq!(client["confirmTerminalClose"], true);
    assert_eq!(client["notificationMode"], "off");
    assert_eq!(client["inAppNotificationsEnabled"], false);
    let patch = decode_client_settings_patch(&json!({})).unwrap();
    assert!(patch.get("inAppNotificationsEnabled").is_none());
    assert!(patch.get("notificationMode").is_none());
    let hold = decode_client_settings(&json!({ "confirmQuit": true })).unwrap();
    assert_eq!(hold["confirmQuit"], "hold");
    let direct = decode_client_settings(&json!({ "confirmQuit": false })).unwrap();
    assert_eq!(direct["confirmQuit"], "direct");
}

#[test]
fn preco_incompleto_falha_e_filtro_invalido_sai_sozinho() {
    let prices = json!({ "inputCostPerMillionTokens": 2, "outputCostPerMillionTokens": 8 });
    for usage in [
        json!({ " ": prices }),
        json!({ "example-model": { "inputCostPerMillionTokens": 2 } }),
        json!({ "example-model": { "outputCostPerMillionTokens": 8 } }),
    ] {
        assert!(decode_server_settings_patch(&json!({ "usagePriceOverrides": usage })).is_err());
    }
    let valid = json!({ "include": [{ "provider": "newer-provider", "model": "orbit-1" }] });
    assert_eq!(decode_server_settings(&json!({ "usageModelFilter": valid })).unwrap()["usageModelFilter"], valid);
    let settings = decode_server_settings(&json!({
        "usageModelFilter": { "exclude": [{ "model": "" }] },
        "usageModelAliases": { "drift-9": "orbit-1" }
    }))
    .unwrap();
    assert!(settings.get("usageModelFilter").is_none());
    assert_eq!(settings["usageModelAliases"], json!({ "drift-9": "orbit-1" }));
}

#[test]
fn etiqueta_ruim_e_cofre_desconhecido_nao_apagam_o_resto() {
    let settings = decode_server_settings(&json!({
        "hiddenThreadTags": ["private", 123],
        "hideTaggedThreads": true
    }))
    .unwrap();
    assert_eq!(settings["hiddenThreadTags"], json!(["private"]));
    assert_eq!(settings["hideTaggedThreads"], true);

    let openbao = json!({ "kind": "openbao", "label": "V".repeat(65), "config": { "address": "https://x" } });
    let personal = json!({ "kind": "one_password", "label": "Personal", "config": { "account": "my.1password.com" } });
    let decoded = decode_server_settings(&json!({
        "worktreesDirectory": "/work",
        "secretProviders": { "vault": openbao, "personal": personal }
    }))
    .unwrap();
    assert_eq!(decoded["worktreesDirectory"], "/work");
    let encoded = encode_server_settings(&decoded).unwrap();
    assert_eq!(encoded["secretProviders"]["vault"], openbao);
    assert_eq!(encoded["secretProviders"]["personal"], personal);

    let patch = decode_server_settings_patch(&json!({
        "secretProviders": {
            "1password": personal,
            "work": null
        }
    }))
    .unwrap();
    assert_eq!(patch["secretProviders"]["1password"], personal);
    assert!(patch["secretProviders"]["work"].is_null());
    for id in ["", "My Vault", "a/b", "-vault"] {
        let mut body = serde_json::Map::new();
        body.insert(id.into(), personal.clone());
        assert!(decode_server_settings_patch(&json!({ "secretProviders": body })).is_err());
    }
    let mut long = personal.clone();
    long["label"] = json!("V".repeat(65));
    assert!(decode_server_settings_patch(&json!({ "secretProviders": { "work": long } })).is_err());
}

#[test]
fn referencia_de_ambiente_ainda_abre_em_leitor_antigo() {
    let secret = json!({ "provider": "personal", "reference": "op://Private/OpenAI/credential" });
    let instances = json!({
        "codex": {
            "driver": "codex",
            "environment": [
                { "name": "OPENAI_API_KEY", "sensitive": true, "value": "", "secret": secret },
                { "name": "BASE_URL", "value": "https://example.test" }
            ]
        }
    });
    let decoded = decode_server_settings(&json!({ "providerInstances": instances })).unwrap();
    let environment = decoded["providerInstances"]["codex"]["environment"].as_array().unwrap();
    assert_eq!(
        environment,
        &vec![
            json!({ "name": "OPENAI_API_KEY", "value": secret, "sensitive": true }),
            json!({ "name": "BASE_URL", "value": "https://example.test", "sensitive": false })
        ]
    );
    let wire = environment_to_wire(environment).unwrap();
    assert_eq!(wire[0]["secret"], secret);
    assert_eq!(wire[0]["value"], "");
    assert_eq!(environment_to_memory(&wire).unwrap(), environment.to_vec());
    assert_eq!(
        environment_string_only(&wire).unwrap(),
        vec![
            json!({ "name": "OPENAI_API_KEY", "value": "", "sensitive": true }),
            json!({ "name": "BASE_URL", "value": "https://example.test", "sensitive": false })
        ]
    );
    for invalid in [
        json!({ "provider": "My Vault", "reference": "op://a/b/c" }),
        json!({ "provider": "personal", "reference": " " }),
        json!({ "provider": "personal", "reference": "op://Private/OpenAI\n/credential" }),
        json!({ "provider": "personal", "reference": "x".repeat(1025) }),
    ] {
        let broken = json!({
            "providerInstances": {
                "codex": {
                    "driver": "codex",
                    "environment": [{ "name": "OPENAI_API_KEY", "sensitive": true, "value": "", "secret": invalid }]
                }
            }
        });
        assert!(decode_server_settings(&broken).is_err());
    }
}

#[test]
fn modelo_legado_e_compactacao_ociosa() {
    let decoded = decode_claude_settings(&json!({
        "customModels": [
            "bare-slug",
            { "slug": "named", "name": "Named", "capabilities": { "optionDescriptors": [{ "id": "effort", "label": "Reasoning", "type": "select", "options": [{ "id": "high", "label": "High", "isDefault": true }] }] } }
        ]
    }))
    .unwrap();
    assert_eq!(decoded["customModels"][0], "bare-slug");
    assert_eq!(decoded["customModels"][1]["slug"], "named");

    let settings = decode_server_settings(&json!({
        "idleCompaction": "off",
        "providerInstances": {
            "claude_work": { "driver": "claudeAgent", "config": { "idleCompaction": "onReturn" } },
            "claude_personal": { "driver": "claudeAgent" }
        }
    }))
    .unwrap();
    assert_eq!(resolve_idle_compaction(&settings, "claude_work"), "onReturn");
    assert_eq!(resolve_idle_compaction(&settings, "claude_personal"), "off");
    assert_eq!(resolve_idle_compaction(&settings, "claudeAgent"), "off");
    assert_eq!(global_idle_compaction(&decode_server_settings(&json!({ "compactIdleThreads": true })).unwrap()), "beforeCacheExpires");
    assert_eq!(global_idle_compaction(&decode_server_settings(&json!({ "compactIdleThreads": "off" })).unwrap()), "off");
    assert_eq!(global_idle_compaction(&decode_server_settings(&json!({})).unwrap()), "onReturn");

    let defaults = default_server_settings().unwrap();
    for mode in ["onReturn", "beforeCacheExpires", "off"] {
        let encoded = encode_server_settings(&with_idle_compaction(&defaults, mode)).unwrap();
        assert_eq!(encoded["compactIdleThreads"], mode == "beforeCacheExpires");
        assert_eq!(encoded["idleCompaction"], mode);
    }
    assert_eq!(
        idle_compaction_patch(&json!({ "compactIdleThreads": false, "idleCompaction": "onReturn" }), "off"),
        json!({ "idleCompaction": "off" })
    );
    assert_eq!(
        idle_compaction_patch(&json!({ "compactIdleThreads": "onReturn" }), "off"),
        json!({ "compactIdleThreads": "off" })
    );
    assert_eq!(
        idle_compaction_patch(&json!({ "compactIdleThreads": false }), "beforeCacheExpires"),
        json!({ "compactIdleThreads": true })
    );
}

#[test]
fn provedor_projeto_voz_e_host_expo_fora_da_lista_ssh() {
    assert!(!resolve_provider_instance_enabled(&json!({ "driver": "grok", "config": {} })));
    assert!(resolve_provider_instance_enabled(&json!({ "driver": "codex", "config": {} })));
    assert!(resolve_provider_instance_enabled(&json!({ "driver": "ollama", "config": {} })));
    assert!(resolve_provider_instance_enabled(&json!({ "driver": "grok", "enabled": true, "config": {} })));
    assert!(!resolve_provider_instance_enabled(&json!({ "driver": "codex", "enabled": false, "config": {} })));
    assert!(resolve_provider_instance_enabled(&json!({ "driver": "grok", "config": { "enabled": true } })));
    assert!(!resolve_provider_instance_enabled(&json!({ "driver": "grok", "enabled": true, "config": { "enabled": false } })));
    assert!(!resolve_provider_instance_enabled(&json!({ "driver": "codex", "enabled": false, "config": { "enabled": true } })));

    let fresh = decode_server_settings(&json!({})).unwrap();
    assert!(fresh["defaultThreadEnvMode"].is_null());
    assert_eq!(decode_server_settings(&json!({ "defaultThreadEnvMode": "worktree" })).unwrap()["defaultThreadEnvMode"], "worktree");
    assert!(decode_server_settings(&json!({ "defaultThreadEnvMode": "remote" })).unwrap()["defaultThreadEnvMode"].is_null());
    assert!(decode_server_settings_patch(&json!({ "defaultThreadEnvMode": null })).unwrap()["defaultThreadEnvMode"].is_null());
    assert!(encode_server_settings(&fresh).unwrap().get("defaultThreadEnvMode").is_none());
    let worktree = decode_server_settings(&json!({ "defaultThreadEnvMode": "worktree" })).unwrap();
    assert_eq!(encode_server_settings(&worktree).unwrap()["defaultThreadEnvMode"], "worktree");

    for legacy in ["", " \t\n ", "  Prefer concise wording.\nKeep issue references.  "] {
        let trimmed = legacy.trim();
        let expected = if trimmed.is_empty() {
            json!({ "mode": "repo_conventions", "customInstructions": "", "followChangeRequestTemplates": true })
        } else {
            json!({ "mode": "custom", "customInstructions": trimmed, "followChangeRequestTemplates": true })
        };
        let settings = decode_server_settings(&json!({ "sourceControlWritingStyle": legacy })).unwrap();
        assert_eq!(settings["sourceControlWritingStyle"], expected);
        assert_eq!(encode_server_settings(&settings).unwrap()["sourceControlWritingStyle"], expected);
        let project = decode_server_settings(&json!({
            "projectSettingsOverrides": { "project": { "sourceControlWritingStyle": legacy } }
        }))
        .unwrap();
        assert_eq!(project["projectSettingsOverrides"]["project"]["sourceControlWritingStyle"], expected);
        assert!(decode_server_settings_patch(&json!({ "sourceControlWritingStyle": legacy })).is_err());
    }

    assert!(decode_server_settings(&json!({ "environmentIcon": "toaster" })).unwrap()["environmentIcon"].is_null());

    let hosts = decode_server_settings(&json!({
        "deviceHosts": [{ "id": "mini", "label": "Mac mini", "target": "user@mini" }],
        "easDeviceHosts": [{ "kind": "eas", "id": "eas", "label": "Expo Simulators" }]
    }))
    .unwrap();
    assert_eq!(older_device_hosts(&encode_server_settings(&hosts).unwrap())["deviceHosts"], json!([{ "id": "mini", "target": "user@mini" }]));
    assert_eq!(hosts["easDeviceHosts"][0]["id"], "eas");
    let host = json!({ "id": "mini", "label": "Mac mini", "target": "user@mini", "port": 2222 });
    let decoded = decode_server_settings(&json!({ "deviceHosts": [host] })).unwrap();
    assert_eq!(decoded["deviceHosts"][0]["kind"], "ssh");
    assert_eq!(decoded["deviceHosts"][0]["port"], 2222);
    assert!(decode_server_settings(&json!({ "deviceHosts": [host, host] })).is_err());
    assert!(decode_server_settings(&json!({ "deviceHosts": [{ "id": "local", "label": "Mac mini", "target": "user@mini", "port": 2222 }] })).is_err());
    assert!(decode_server_settings(&json!({ "deviceHosts": [{ "id": "mini", "label": "Mac mini", "target": "-oProxyCommand=bad", "port": 2222 }] })).is_err());
    assert!(decode_server_settings(&json!({ "deviceHosts": [{ "id": "mini", "label": "Mac mini", "target": "user@mini", "port": 0 }] })).is_err());

    let entry = decode_server_settings(&json!({
        "projectSettingsOverrides": {
            "project-a": { "defaultAutoPull": true, "addedByNewerServer": { "mode": "kept" } }
        }
    }))
    .unwrap()["projectSettingsOverrides"]["project-a"]
        .clone();
    let mut edited = entry;
    edited["defaultAutoPull"] = json!(false);
    let sent = decode_server_settings_patch(&json!({
        "projectSettingsOverrides": { "project-a": edited }
    }))
    .unwrap();
    assert_eq!(sent["projectSettingsOverrides"]["project-a"]["defaultAutoPull"], false);
    assert_eq!(sent["projectSettingsOverrides"]["project-a"]["addedByNewerServer"], json!({ "mode": "kept" }));

    let project = json!({
        "providerInstances": { "codex_work": { "driver": "codex", "enabled": true } },
        "projectSettingsOverrides": { "project-a": { "providerInstances": { "codex_work": { "enabled": false } } } }
    });
    assert!(!resolve_project_provider_instance_enabled(&project, "project-a", "codex_work"));
    assert_eq!(
        required_scopes_for_project_mutation(&json!({ "type": "project.update", "commandId": "command-1", "projectId": "project-1" })),
        vec!["orchestration:operate"]
    );
    assert_eq!(
        required_scopes_for_project_mutation(&json!({ "type": "project.update", "commandId": "command-1", "projectId": "project-1", "scripts": [] })),
        vec!["orchestration:operate", "settings:write"]
    );

    let imported = json!({
        "voiceTranscriptionEnvironmentId": "env-1",
        "voiceTranscriptionDestination": { "kind": "environment", "environmentId": "env-1" },
        "speechPostProcessingEnabled": true
    });
    let voice = decode_client_settings(&json!({})).unwrap();
    assert_eq!(voice["speechSilenceFiltering"], true);
    assert_eq!(voice["speechStreaming"], true);
    assert_eq!(decode_client_settings(&json!({ "speechStreaming": false })).unwrap()["speechStreaming"], false);
    assert_eq!(decode_client_settings_patch(&json!({ "speechStreaming": false })).unwrap(), json!({ "speechStreaming": false }));
    assert_eq!(decode_client_settings_patch(&json!({ "speechSilenceFiltering": false })).unwrap(), json!({ "speechSilenceFiltering": false }));
    let decoded_import = decode_client_settings(&imported).unwrap();
    let patched_import = decode_client_settings_patch(&imported).unwrap();
    for key in ["voiceTranscriptionEnvironmentId", "voiceTranscriptionDestination", "speechPostProcessingEnabled"] {
        assert!(decoded_import.get(key).is_none());
        assert!(patched_import.get(key).is_none());
    }
    assert_eq!(voice["speechCorrectionWord"], "");
    assert!(decode_client_settings_patch(&json!({ "speechCorrectionWord": "x".repeat(51) })).is_err());
    assert_eq!(default_server_settings().unwrap()["speechProjectCustomWords"], json!([]));
    assert!(PROJECT_SCOPED_SERVER_SETTING_KEYS.contains(&"speechProjectCustomWords"));

    let prefs = decode_server_settings(&json!({})).unwrap();
    assert!(prefs["favorites"].is_null());
    assert!(prefs["providerModelPreferences"].is_null());
    let input = json!({ "favorites": [], "providerModelPreferences": {} });
    let stored = decode_server_settings(&input).unwrap();
    assert_eq!(stored["favorites"], json!([]));
    assert_eq!(stored["providerModelPreferences"], json!({}));
    assert_eq!(decode_server_settings_patch(&input).unwrap(), input);
}
