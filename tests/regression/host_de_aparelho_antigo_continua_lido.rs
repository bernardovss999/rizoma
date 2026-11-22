// Porte de device.test.ts do T3: host SSH gravado sem kind continua lido, Expo tem limites, cliente antigo não vê host Expo/Simlock e o erro de boot dá um próximo passo.
use crate::contratos::aparelho::*;
use serde_json::json;

#[test]
fn ssh_antigo_ganha_kind_e_expo_tem_limites() {
    assert_eq!(
        ler_hosts_ssh(&json!([{ "id": "mac", "label": "Mac mini", "target": "julius@mac" }])).unwrap(),
        vec![json!({ "kind": "ssh", "id": "mac", "label": "Mac mini", "target": "julius@mac" })]
    );
    assert_eq!(
        ler_hosts_eas(&json!([{ "kind": "eas", "id": "eas", "label": "Expo Simulators" }])).unwrap(),
        vec![json!({ "kind": "eas", "id": "eas", "label": "Expo Simulators", "accessToken": "", "maxSessionMinutes": 30, "idleMinutes": 10, "maxConcurrentSessions": 2 })]
    );
    assert!(ler_hosts_eas(&json!([{ "kind": "eas", "id": "eas", "label": "Expo", "maxSessionMinutes": 600 }])).is_err());
    // O ocioso padrão de 10 não é menor que uma sessão de 10.
    assert!(ler_hosts_eas(&json!([{ "kind": "eas", "id": "eas", "label": "Expo", "maxSessionMinutes": 10 }])).is_err());
}

#[test]
fn id_reservado_destino_com_hifen_e_id_repetido_falham() {
    assert!(ler_hosts_ssh(&json!([{ "id": "local", "label": "L", "target": "a@b" }])).is_err());
    assert!(ler_hosts_ssh(&json!([{ "id": "m", "label": "L", "target": "-oProxyCommand=x" }])).is_err());
    assert!(ler_hosts_ssh(&json!([{ "id": "m", "label": "A", "target": "a@b" }, { "id": "m", "label": "B", "target": "c@d" }])).is_err());
}

#[test]
fn token_do_expo_e_do_simlock_sao_segredos() {
    assert_eq!(campos_secretos("eas"), ["accessToken"]);
    assert_eq!(campos_secretos("simlock"), ["agentToken"]);
}

#[test]
fn cliente_antigo_so_ve_hosts_local_e_ssh_e_o_novo_le_todos() {
    let resumo = |id: &str, kind: &str| json!({ "label": "Host", "platforms": [], "hubInstalled": true, "agentDeviceInstalled": true, "id": id, "kind": kind });
    let estado = json!({ "hosts": [resumo("local", "local"), resumo("eas", "eas"), resumo("pool", "simlock")], "hostStatus": "ready", "revision": 1 });
    let fio = estado_para_fio(&estado);
    let antigos: Vec<&str> = fio["hosts"].as_array().unwrap().iter().map(|h| h["id"].as_str().unwrap()).collect();
    assert_eq!(antigos, ["local"]);
    assert_eq!(estado_do_fio(&fio)["hosts"], estado["hosts"]);
}

#[test]
fn erro_de_boot_da_proximo_passo_ou_mostra_o_diagnostico() {
    let sem = erro_de_boot("Pixel_10", "launch_failed", None);
    assert!(!sem.contains("servidor do ambiente"));
    assert!(sem.contains("Tente de novo ou abra outro aparelho"));
    let com = erro_de_boot("Pixel_10", "launch_failed", Some("emulator: PANIC: Missing emulator engine program for 'x86_64' CPU."));
    assert!(com.contains("PANIC: Missing emulator engine program"));
    assert!(!com.contains("Tente de novo"));
}
