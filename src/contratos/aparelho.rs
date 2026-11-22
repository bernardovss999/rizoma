//! Contratos dos hosts de aparelho do T3 no recorte que os testes leem: host SSH gravado antes de existir `kind`,
//! limites do Expo Simulators (sessão até 115 min, ocioso menor que a sessão), campos secretos, o estado que
//! esconde hosts Expo/Simlock de clientes antigos (vão em `easHosts`/`simlockHosts`) e a mensagem do erro de boot.
//! O painel de aparelho em si é mobile e fica fora do escopo.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/contracts/src/device.ts`.

use serde_json::{Map, Value, json};

fn id_configurado(v: Option<&Value>) -> Result<String, String> {
    let id = v.and_then(Value::as_str).map(str::trim).unwrap_or("");
    let mut chars = id.chars();
    let ok = id.chars().count() <= 128
        && chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !ok {
        return Err(format!("Id de host inválido: {id:?}."));
    }
    if id == "local" {
        return Err("O id de host \"local\" é reservado.".into());
    }
    Ok(id.to_owned())
}

fn texto(obj: &Map<String, Value>, chave: &str) -> Result<String, String> {
    match obj.get(chave).and_then(Value::as_str).map(str::trim) {
        Some(t) if !t.is_empty() => Ok(t.to_owned()),
        _ => Err(format!("O campo {chave} é obrigatório.")),
    }
}

fn inteiro(obj: &Map<String, Value>, chave: &str, padrao: i64, min: i64, max: i64) -> Result<i64, String> {
    match obj.get(chave) {
        None => Ok(padrao),
        Some(v) => v.as_i64().filter(|n| (min..=max).contains(n)).ok_or_else(|| format!("{chave} precisa ficar entre {min} e {max}.")),
    }
}

fn ids_unicos(hosts: &[Value]) -> Result<(), String> {
    let ids: std::collections::HashSet<&str> = hosts.iter().filter_map(|h| h["id"].as_str()).collect();
    if ids.len() == hosts.len() { Ok(()) } else { Err("Os ids dos hosts de aparelho precisam ser únicos.".into()) }
}

/// `SshDeviceHostConfigs`: hosts gravados sem `kind` ganham `"ssh"`.
pub fn ler_hosts_ssh(valor: &Value) -> Result<Vec<Value>, String> {
    let lista = valor.as_array().ok_or("Lista de hosts inválida.")?;
    let mut saida = Vec::new();
    for item in lista {
        let obj = item.as_object().ok_or("Host inválido.")?;
        if obj.get("kind").is_some_and(|k| k != "ssh") {
            return Err("Host SSH com tipo errado.".into());
        }
        let alvo = texto(obj, "target")?;
        if alvo.starts_with('-') || alvo.chars().any(char::is_whitespace) {
            return Err("O destino SSH não pode começar com \"-\" nem ter espaço.".into());
        }
        let mut host = json!({ "kind": "ssh", "id": id_configurado(obj.get("id"))?, "label": texto(obj, "label")?, "target": alvo });
        if obj.contains_key("identityFile") {
            host["identityFile"] = json!(texto(obj, "identityFile")?);
        }
        if obj.contains_key("port") {
            host["port"] = json!(inteiro(obj, "port", 22, 1, 65_535)?);
        }
        saida.push(host);
    }
    ids_unicos(&saida)?;
    Ok(saida)
}

/// `EasDeviceHostConfigs`: cada sessão cobra a conta Expo até parar, então tudo tem limite.
pub fn ler_hosts_eas(valor: &Value) -> Result<Vec<Value>, String> {
    let lista = valor.as_array().ok_or("Lista de hosts inválida.")?;
    let mut saida = Vec::new();
    for item in lista {
        let obj = item.as_object().ok_or("Host inválido.")?;
        if obj.get("kind") != Some(&json!("eas")) {
            return Err("Host Expo sem o tipo \"eas\".".into());
        }
        let sessao = inteiro(obj, "maxSessionMinutes", 30, 1, 115)?;
        let ocioso = inteiro(obj, "idleMinutes", 10, 1, 60)?;
        if ocioso >= sessao {
            return Err("Os minutos ociosos precisam ser menos que os minutos da sessão.".into());
        }
        let mut host = json!({
            "kind": "eas",
            "id": id_configurado(obj.get("id"))?,
            "label": texto(obj, "label")?,
            "accessToken": obj.get("accessToken").and_then(Value::as_str).unwrap_or(""),
            "maxSessionMinutes": sessao,
            "idleMinutes": ocioso,
            "maxConcurrentSessions": inteiro(obj, "maxConcurrentSessions", 2, 1, 20)?,
        });
        if obj.contains_key("appId") {
            host["appId"] = json!(texto(obj, "appId")?);
        }
        saida.push(host);
    }
    ids_unicos(&saida)?;
    Ok(saida)
}

/// `secretSettingsFields`: o que vai para o cofre de segredos em cada tipo de host.
pub fn campos_secretos(tipo: &str) -> &'static [&'static str] {
    match tipo {
        "eas" => &["accessToken"],
        "simlock" => &["agentToken"],
        _ => &[],
    }
}

/// `DeviceServiceState` codificado: `hosts` só com `local`/`ssh`, que um cliente antigo entende.
pub fn estado_para_fio(estado: &Value) -> Value {
    let mut fio = estado.clone();
    let hosts = estado["hosts"].as_array().cloned().unwrap_or_default();
    let de = |tipos: &[&str]| -> Vec<Value> { hosts.iter().filter(|h| tipos.contains(&h["kind"].as_str().unwrap_or(""))).cloned().collect() };
    fio["hosts"] = json!(de(&["local", "ssh"]));
    fio["easHosts"] = json!(de(&["eas"]));
    fio["simlockHosts"] = json!(de(&["simlock"]));
    fio
}

/// Decodificado, todo host volta a `hosts`.
pub fn estado_do_fio(fio: &Value) -> Value {
    let mut estado = fio.clone();
    let mut hosts = fio["hosts"].as_array().cloned().unwrap_or_default();
    for chave in ["easHosts", "simlockHosts"] {
        hosts.extend(fio[chave].as_array().cloned().unwrap_or_default());
        if let Some(obj) = estado.as_object_mut() {
            obj.remove(chave);
        }
    }
    estado["hosts"] = json!(hosts);
    estado
}

/// `DeviceBootError.message`: sem detalhes do host, um próximo passo em vez de culpar o servidor do ambiente.
pub fn erro_de_boot(aparelho: &str, motivo: &str, diagnostico: Option<&str>) -> String {
    let explicacao = match motivo {
        "disk_space" => "não há espaço livre suficiente no disco do host do aparelho.",
        "timeout" => "o aparelho não ficou pronto a tempo.",
        _ => "o simulador ou emulador não conseguiu iniciar.",
    };
    let resumo = format!("O aparelho {aparelho} não iniciou: {explicacao}");
    match diagnostico.filter(|d| !d.is_empty()) {
        Some(d) => format!("{resumo}\n\n{}", d.chars().take(2_000).collect::<String>()),
        None => format!("{resumo} O host do aparelho não mandou detalhes. Tente de novo ou abra outro aparelho; se continuar falhando, confira o aparelho nesse host."),
    }
}
