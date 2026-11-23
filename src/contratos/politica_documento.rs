//! Documento e resumo da política gerida (T3 `packages/contracts/src/managedPolicy.ts`).
//!
//! O documento que o administrador instala é lido com chaves extras recusadas: uma chave que esta
//! versão não conhece pode ser uma restrição que ela não sabe aplicar. As mensagens e o teto de
//! modo estão em `politica_gerida.rs`.

use serde_json::{Map, Value};

use crate::contratos::politica_gerida::RuntimeMode;

pub const MANAGED_POLICY_CLIENTS: [&str; 3] = ["desktop", "local-browser", "remote"];

fn so_chaves(o: &Map<String, Value>, permitidas: &[&str], onde: &str) -> Result<(), String> {
    match o.keys().find(|k| !permitidas.contains(&k.as_str())) {
        Some(k) => Err(format!("{onde}: chave desconhecida {k}")),
        None => Ok(()),
    }
}

fn aparado(v: &Value, onde: &str) -> Result<String, String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| format!("{onde} inválido"))
}

fn bool_opc(o: &Map<String, Value>, k: &str) -> Result<Option<bool>, String> {
    match o.get(k) {
        None => Ok(None),
        Some(b) => b.as_bool().map(Some).ok_or_else(|| format!("{k} inválido")),
    }
}

/// Slug de driver/instância: letras minúsculas, dígitos, `-` e `_`, começando por letra ou dígito.
fn slug_ok(s: &str) -> bool {
    // `PROVIDER_SLUG_PATTERN` do T3: `^[a-zA-Z][a-zA-Z0-9_-]*$`, até 64 caracteres.
    let mut c = s.chars();
    s.len() <= 64 && c.next().is_some_and(|p| p.is_ascii_alphabetic()) && c.all(|x| x.is_ascii_alphanumeric() || x == '-' || x == '_')
}

fn nome_de_variavel_ok(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|p| p.is_ascii_alphabetic() || p == '_') && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManagedSetting {
    pub value: Value,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagedProviderInstance {
    pub locked: bool,
    pub environment: Option<Vec<(String, String)>>,
    pub binary_path: Option<String>,
    pub launch_args: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagedUpdates {
    pub mode: String,
    pub feed_url: Option<String>,
    pub allow_nightly: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ManagedLimits {
    pub max_runtime_mode: Option<RuntimeMode>,
    pub clients: Option<Vec<String>>,
    pub connect: Option<bool>,
    pub webhook_tasks: Option<bool>,
    pub telemetry: Option<bool>,
    pub browser_cookie_import: Option<bool>,
    pub preview_tunnel: Option<bool>,
    pub allowed_drivers: Option<Vec<String>>,
    pub instances: Vec<(String, ManagedProviderInstance)>,
    pub updates: Option<ManagedUpdates>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManagedPolicyDocument {
    pub organization: String,
    pub support_url: Option<String>,
    pub settings: Vec<(String, ManagedSetting)>,
    pub limits: Option<ManagedLimits>,
}

fn lista_nao_vazia(v: &Value, k: &str, ok: impl Fn(&str) -> bool) -> Result<Vec<String>, String> {
    let l = v.as_array().filter(|l| !l.is_empty()).ok_or_else(|| format!("{k} precisa de ao menos um item"))?;
    l.iter().map(|x| x.as_str().filter(|s| ok(s)).map(str::to_string).ok_or_else(|| format!("{k} inválido"))).collect()
}

fn decode_updates(v: &Value, com_feed: bool) -> Result<ManagedUpdates, String> {
    let o = v.as_object().ok_or("updates inválido")?;
    so_chaves(o, if com_feed { &["mode", "feedUrl", "allowNightly"] } else { &["mode", "allowNightly"] }, "updates")?;
    let mode = o.get("mode").and_then(Value::as_str).filter(|m| matches!(*m, "auto" | "off")).ok_or("updates.mode inválido")?.to_string();
    let feed_url = match o.get("feedUrl") {
        None => None,
        Some(f) => {
            let u = aparado(f, "feedUrl")?;
            let resto = u.get(..8).filter(|p| p.eq_ignore_ascii_case("https://")).map(|_| &u[8..]).ok_or("feedUrl precisa ser https")?;
            if resto.is_empty() || resto.starts_with('/') || resto.chars().next().is_some_and(char::is_whitespace) {
                return Err("feedUrl precisa ser https".into());
            }
            Some(u)
        }
    };
    Ok(ManagedUpdates { mode, feed_url, allow_nightly: bool_opc(o, "allowNightly")? })
}

fn decode_limits(v: &Value) -> Result<ManagedLimits, String> {
    let o = v.as_object().ok_or("limits inválido")?;
    so_chaves(o, &["maxRuntimeMode", "clients", "connect", "webhookTasks", "telemetry", "browserCookieImport", "previewTunnel", "providers", "updates"], "limits")?;
    let mut l = ManagedLimits {
        max_runtime_mode: match o.get("maxRuntimeMode") {
            None => None,
            Some(m) => Some(m.as_str().and_then(RuntimeMode::parse).ok_or("maxRuntimeMode inválido")?),
        },
        clients: match o.get("clients") {
            None => None,
            Some(c) => Some(lista_nao_vazia(c, "clients", |s| MANAGED_POLICY_CLIENTS.contains(&s))?),
        },
        connect: bool_opc(o, "connect")?,
        webhook_tasks: bool_opc(o, "webhookTasks")?,
        telemetry: bool_opc(o, "telemetry")?,
        browser_cookie_import: bool_opc(o, "browserCookieImport")?,
        preview_tunnel: bool_opc(o, "previewTunnel")?,
        updates: match o.get("updates") {
            None => None,
            Some(u) => Some(decode_updates(u, true)?),
        },
        ..Default::default()
    };
    if let Some(p) = o.get("providers") {
        let po = p.as_object().ok_or("providers inválido")?;
        so_chaves(po, &["allowedDrivers", "instances"], "providers")?;
        if let Some(a) = po.get("allowedDrivers") {
            l.allowed_drivers = Some(lista_nao_vazia(a, "allowedDrivers", slug_ok)?);
        }
        if let Some(i) = po.get("instances") {
            for (driver, inst) in i.as_object().ok_or("instances inválido")? {
                if !slug_ok(driver) {
                    return Err(format!("driver inválido: {driver}"));
                }
                let io = inst.as_object().ok_or("instância inválida")?;
                so_chaves(io, &["locked", "environment", "binaryPath", "launchArgs"], "instância")?;
                let environment = match io.get("environment") {
                    None => None,
                    Some(e) => Some(
                        e.as_array()
                            .ok_or("environment inválido")?
                            .iter()
                            .map(|x| {
                                let n = x.get("name").and_then(Value::as_str).filter(|n| nome_de_variavel_ok(n)).ok_or("nome de variável inválido")?;
                                let val = x.get("value").and_then(Value::as_str).ok_or("valor de variável inválido")?;
                                Ok((n.to_string(), val.to_string()))
                            })
                            .collect::<Result<Vec<_>, String>>()?,
                    ),
                };
                l.instances.push((
                    driver.clone(),
                    ManagedProviderInstance {
                        locked: io.get("locked").and_then(Value::as_bool).ok_or("locked inválido")?,
                        environment,
                        binary_path: io.get("binaryPath").map(|b| aparado(b, "binaryPath")).transpose()?,
                        launch_args: io.get("launchArgs").map(|b| aparado(b, "launchArgs")).transpose()?,
                    },
                ));
            }
        }
    }
    Ok(l)
}

/// `ManagedPolicyDocument`, recusando chaves que esta versão não conhece.
pub fn decode_managed_policy_document(v: &Value) -> Result<ManagedPolicyDocument, String> {
    let o = v.as_object().ok_or("documento inválido")?;
    so_chaves(o, &["schemaVersion", "organization", "supportUrl", "settings", "limits"], "documento")?;
    if o.get("schemaVersion").and_then(Value::as_u64) != Some(1) {
        return Err("schemaVersion precisa ser 1".into());
    }
    let mut settings = Vec::new();
    if let Some(s) = o.get("settings") {
        for (caminho, item) in s.as_object().ok_or("settings inválido")? {
            let io = item.as_object().ok_or("setting inválido")?;
            so_chaves(io, &["value", "locked"], "setting")?;
            settings.push((caminho.clone(), ManagedSetting { value: io.get("value").cloned().unwrap_or(Value::Null), locked: io.get("locked").and_then(Value::as_bool).ok_or("locked inválido")? }));
        }
    }
    Ok(ManagedPolicyDocument {
        organization: aparado(o.get("organization").unwrap_or(&Value::Null), "organization")?,
        support_url: o.get("supportUrl").map(|s| aparado(s, "supportUrl")).transpose()?,
        settings,
        limits: o.get("limits").map(decode_limits).transpose()?,
    })
}

/// O que os clientes veem do documento: caminhos travados, sem valores; sem `feedUrl` (pode levar
/// token); `connect` falso também quando `clients` não inclui `remote`; campos de instância travados.
pub fn summarize_managed_policy(d: &ManagedPolicyDocument) -> Value {
    let mut travadas: Vec<&str> = d.settings.iter().filter(|(_, s)| s.locked).map(|(k, _)| k.as_str()).collect();
    travadas.sort();
    let mut out = serde_json::json!({"organization": d.organization, "lockedSettings": travadas});
    if let Some(u) = &d.support_url {
        out["supportUrl"] = u.clone().into();
    }
    if let Some(l) = &d.limits {
        let mut lim = Map::new();
        if let Some(m) = l.max_runtime_mode {
            lim.insert("maxRuntimeMode".into(), m.as_str().into());
        }
        if let Some(c) = &l.clients {
            lim.insert("clients".into(), c.clone().into());
        }
        let sem_remoto = l.clients.as_ref().is_some_and(|c| !c.iter().any(|x| x == "remote"));
        match (l.connect, sem_remoto) {
            (_, true) => {
                lim.insert("connect".into(), false.into());
            }
            (Some(b), false) => {
                lim.insert("connect".into(), b.into());
            }
            _ => {}
        }
        for (k, v) in [("webhookTasks", l.webhook_tasks), ("telemetry", l.telemetry), ("browserCookieImport", l.browser_cookie_import), ("previewTunnel", l.preview_tunnel)] {
            if let Some(b) = v {
                lim.insert(k.into(), b.into());
            }
        }
        let mut prov = Map::new();
        if let Some(a) = &l.allowed_drivers {
            prov.insert("allowedDrivers".into(), a.clone().into());
        }
        let travados: Map<String, Value> = l
            .instances
            .iter()
            .filter(|(_, i)| i.locked)
            .map(|(d, i)| {
                let mut campos: Vec<String> = Vec::new();
                if i.binary_path.is_some() {
                    campos.push("config.binaryPath".into());
                }
                if i.launch_args.is_some() {
                    campos.push("config.launchArgs".into());
                }
                for (n, _) in i.environment.iter().flatten() {
                    campos.push(format!("environment.{n}"));
                }
                (d.clone(), campos.into())
            })
            .collect();
        if !travados.is_empty() {
            prov.insert("lockedInstanceFields".into(), Value::Object(travados));
        }
        if !prov.is_empty() {
            lim.insert("providers".into(), Value::Object(prov));
        }
        if let Some(u) = &l.updates {
            let mut up = serde_json::json!({"mode": u.mode});
            if let Some(n) = u.allow_nightly {
                up["allowNightly"] = n.into();
            }
            lim.insert("updates".into(), up);
        }
        out["limits"] = Value::Object(lim);
    }
    out
}
