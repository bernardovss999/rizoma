//! Limites de uso dos provedores: janela esgotada (por driver), troca do modelo da conversa nova,
//! contas mescladas entre ambientes e hubs, poços de janelas com peso por plano, ritmo, contagem até
//! o reinício, o comando `/usage-limits` e os textos (avisos, duração, créditos de reinício).
//!
//! Portions adapted from t3code (`packages/shared/src/usageLimits.ts` e `usageLimitsCopy.ts`),
//! Copyright (c) 2026 T3 Tools Inc., MIT.
//!
//! Provedores, janelas e fontes são o JSON dos contratos (`ServerProvider`,
//! `ServerProviderUsageWindow`, `UsageLimitSourceSnapshot`). Textos em inglês, como o `mFallback`.

use crate::contratos::ajustes::resolve_project_provider_instance_enabled;
use crate::contratos::classificacao_host::{is_local_loopback_host, is_wildcard_host};
use crate::contratos::data_iso::parse_iso_ms;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const MINUTE: f64 = 60_000.0;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn date(t: Option<&str>) -> f64 {
    t.and_then(parse_iso_ms).map(|x| x as f64).unwrap_or(f64::NAN)
}

/// `Math.round`.
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

fn checked(limits: &Value) -> f64 {
    date(s(limits, "checkedAt"))
}

/// `PROVIDER_DISPLAY_NAMES`.
pub fn provider_display_name(driver: &str) -> Option<&'static str> {
    Some(match driver {
        "antigravity" => "Antigravity",
        "codex" => "Codex",
        "claudeAgent" => "Claude",
        "cursor" => "Cursor",
        "grok" => "Grok",
        "fx" => "fx",
        "kiro" => "Kiro",
        "muse" => "Muse Code",
        "acpRegistry" => "ACP Registry",
        "pi" => "Pi",
        "opencode" => "OpenCode",
        _ => return None,
    })
}

/// `isProviderAvailable`.
pub fn is_provider_available(p: &Value) -> bool {
    s(p, "availability") != Some("unavailable")
}

fn bool_de(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// `exhaustedUsageWindow`: a janela esgotada que bloqueia o provedor (e o modelo, quando dado).
pub fn exhausted_usage_window(provider: Option<&Value>, now: f64, model: Option<&str>) -> Option<Value> {
    let windows = provider.and_then(|p| p.get("usageLimits")).map(|l| arr(l, "windows")).unwrap_or(&[]);
    let exhausted: Vec<&Value> = windows
        .iter()
        .filter(|w| {
            num(w, "usedPercent").unwrap_or(0.0) >= 100.0
                && model.is_none_or(|m| w.get("modelIds").and_then(Value::as_array).is_none_or(|ids| ids.iter().any(|i| i.as_str() == Some(m))))
                && model.is_none_or(|m| w.get("providerIds").and_then(Value::as_array).is_none_or(|ids| ids.iter().any(|i| i.as_str() == Some(m.split('/').next().unwrap_or("")))))
                && match s(w, "resetsAt").filter(|r| !r.is_empty()) {
                    None => true,
                    Some(r) => {
                        let at = date(Some(r));
                        !at.is_finite() || at > now
                    }
                }
        })
        .collect();
    let Some(model) = model else { return exhausted.first().map(|w| (*w).clone()) };
    let id = |w: &&Value| s(w, "id").unwrap_or("").to_string();
    let achado: Option<&Value> = match provider.and_then(|p| s(p, "driver")) {
        Some("cursor") => {
            let api = exhausted.iter().find(|w| id(w) == "apiPercentUsed").copied();
            let auto = exhausted.iter().find(|w| id(w) == "autoPercentUsed").copied();
            let cursor_model = ["auto", "default", "grok", "composer"].iter().any(|p| model.starts_with(p));
            if cursor_model { auto.and(api) } else { api }
        }
        Some("antigravity") => {
            let familia = ["gemini", "claude", "gpt"].into_iter().find(|f| model.starts_with(&format!("{f}-")));
            exhausted
                .iter()
                .find(|w| {
                    let i = id(w);
                    let pool = ["gemini", "claude", "gpt", "3p"].into_iter().find(|p| i.starts_with(&format!("{p}-")));
                    match (pool, familia) {
                        (None, _) | (_, None) => true,
                        (Some(p), Some(f)) => p == f || (p == "3p" && (f == "claude" || f == "gpt")),
                    }
                })
                .copied()
        }
        Some("codex") => {
            let tem_plano = windows.iter().any(|w| matches!(s(w, "id"), Some("primary") | Some("secondary")));
            exhausted.iter().find(|w| id(w) != "individual" || !tem_plano).copied()
        }
        Some("opencode") => exhausted.iter().find(|w| !id(w).starts_with("go_") || model.starts_with("opencode-go/")).copied(),
        _ => exhausted.first().copied(),
    };
    achado.cloned()
}

/// O que `resolveNewThreadModelSelection` devolve.
#[derive(Clone, Debug, PartialEq)]
pub struct SelecaoConversaNova {
    pub selection: Option<Value>,
    /// O provedor esgotado e quando ele volta.
    pub fallback: Option<(Value, Option<String>)>,
}

/// `resolveNewThreadModelSelection`: a conversa nova troca para o modelo reserva quando o padrão
/// está esgotado e o reserva pode rodar.
pub fn resolve_new_thread_model_selection(
    default_selection: Option<&Value>,
    explicit_selection: Option<&Value>,
    fallback_selection: Option<&Value>,
    providers: &[Value],
    now: f64,
    settings: Option<&Value>,
    project_id: Option<&str>,
) -> SelecaoConversaNova {
    let selection = explicit_selection.or(default_selection);
    let igual = SelecaoConversaNova { selection: selection.cloned(), fallback: None };
    let (Some(sel), Some(reserva)) = (selection, fallback_selection) else { return igual };
    if explicit_selection.is_some() {
        return igual;
    }
    let por_instancia = |i: Option<&str>| providers.iter().find(|p| s(p, "instanceId") == i);
    let provider = por_instancia(s(sel, "instanceId"));
    let window = exhausted_usage_window(provider, now, s(sel, "model"));
    let fallback = por_instancia(s(reserva, "instanceId"));
    let (Some(provider), Some(window), Some(fb)) = (provider, window, fallback) else { return igual };
    if !bool_de(fb, "enabled")
        || !bool_de(fb, "installed")
        || fb.get("auth").and_then(|a| s(a, "status")) == Some("unauthenticated")
        || !is_provider_available(fb)
        || exhausted_usage_window(Some(fb), now, s(reserva, "model")).is_some()
        || settings.is_some_and(|st| !resolve_project_provider_instance_enabled(st, project_id.unwrap_or(""), s(fb, "instanceId").unwrap_or("")))
    {
        return igual;
    }
    SelecaoConversaNova { selection: Some(reserva.clone()), fallback: Some((provider.clone(), s(&window, "resetsAt").map(str::to_string))) }
}

pub const CHATGPT_USAGE_URL: &str = "https://chatgpt.com/#settings/Usage";
pub const CHATGPT_USAGE_LIMIT_CODE: &str = "subscription_sharing_usage_limit_exceeded";
pub const CHATGPT_WORKSPACE_USAGE_LIMIT_CODE: &str = "subscription_sharing_workplace_individual_usage_limit_exceeded";
pub const CHATGPT_WORKSPACE_ADMIN_REQUEST: &str = "I've reached the limit for using my ChatGPT plan in T3 Code. Could you increase our workspace's usage limits so I can continue?\n\nGo to admin.openai.com → Workspace → Usage limits. Thank you!";

/// `usesChatGptSharing`: só com o compartilhamento verificado pelo login, não pelo driver.
pub fn uses_chatgpt_sharing(provider: Option<&Value>) -> bool {
    provider.and_then(|p| p.get("auth")).is_some_and(|a| s(a, "status") == Some("authenticated") && a.get("subscriptionSharing").and_then(Value::as_bool) == Some(true))
}

/// `CURSOR_USAGE_WINDOWS`.
pub const CURSOR_USAGE_WINDOWS: [(&str, &str, &str); 3] = [
    ("totalPercentUsed", "Overall", "All usage on your plan this billing cycle."),
    ("autoPercentUsed", "Cursor Models", "Grok, Composer, and Auto use this allowance."),
    ("apiPercentUsed", "Other Models", "Usage allowance for third-party models such as Claude, GPT, and Gemini."),
];

fn cursor_rank(id: &str) -> usize {
    CURSOR_USAGE_WINDOWS.iter().position(|(i, _, _)| *i == id).unwrap_or(CURSOR_USAGE_WINDOWS.len())
}

/// `providersWithLimits`.
pub fn providers_with_limits(providers: &[Value]) -> Vec<&Value> {
    providers.iter().filter(|p| bool_de(p, "enabled") && bool_de(p, "installed") && is_provider_available(p) && p.get("usageLimits").is_some_and(|l| !l.is_null())).collect()
}

/// Uma apresentação de ambiente (`LimitPresentations`): id, rótulo e a configuração do servidor.
#[derive(Clone, Debug, PartialEq)]
pub struct Apresentacao {
    pub environment_id: String,
    pub label: String,
    /// `{ providers, usageLimitSources? }`, ou `None` quando ainda não chegou.
    pub server_config: Option<Value>,
}

fn provedores(a: &Apresentacao) -> &[Value] {
    a.server_config.as_ref().map(|c| arr(c, "providers")).unwrap_or(&[])
}

fn fontes(a: &Apresentacao) -> &[Value] {
    a.server_config.as_ref().map(|c| arr(c, "usageLimitSources")).unwrap_or(&[])
}

fn nome_provedor(p: &Value) -> String {
    s(p, "displayName").map(str::to_string).unwrap_or_else(|| s(p, "instanceId").unwrap_or("").to_string())
}

/// Um destino de uso externo (`collectExternalUsageLinks`).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkUsoExterno {
    pub label: String,
    pub url: String,
    pub message: Option<String>,
    pub accounts: Vec<String>,
}

/// `collectExternalUsageLinks`: um destino por URL, com as contas que levam a ele.
pub fn collect_external_usage_links(apresentacoes: &[Apresentacao]) -> Vec<LinkUsoExterno> {
    let mut links: Vec<LinkUsoExterno> = vec![];
    for a in apresentacoes {
        for p in providers_with_limits(provedores(a)) {
            let limites = &p["usageLimits"];
            let Some(ext) = limites.get("externalUsage").filter(|e| e.is_object()) else { continue };
            if p.get("auth").and_then(|x| s(x, "status")) != Some("authenticated") {
                continue;
            }
            let conta = format!("{} on {}", nome_provedor(p), a.label);
            let url = s(ext, "url").unwrap_or("").to_string();
            let mut contas = links.iter().find(|l| l.url == url).map(|l| l.accounts.clone()).unwrap_or_default();
            if !contas.contains(&conta) {
                contas.push(conta);
            }
            let novo = LinkUsoExterno { label: s(ext, "label").unwrap_or("").into(), url: url.clone(), message: limites.get("unavailable").and_then(|u| s(u, "message")).map(str::to_string), accounts: contas };
            match links.iter_mut().find(|l| l.url == url) {
                Some(l) => *l = novo,
                None => links.push(novo),
            }
        }
    }
    links
}

#[derive(Clone, Debug)]
struct Relatorio {
    driver: String,
    email: Option<String>,
    workspace_id: Option<String>,
    usage_limits: Option<Value>,
}

fn relatorio_nativo(p: &Value) -> Relatorio {
    let auth = p.get("auth").cloned().unwrap_or(Value::Null);
    Relatorio { driver: s(p, "driver").unwrap_or("").into(), email: s(&auth, "email").map(str::to_string), workspace_id: s(&auth, "workspaceId").map(str::to_string), usage_limits: p.get("usageLimits").cloned() }
}

fn relatorio_hub(conta: &Value) -> Relatorio {
    Relatorio { driver: s(conta, "driver").unwrap_or("").into(), email: s(conta, "email").map(str::to_string), workspace_id: s(conta, "workspaceId").map(str::to_string), usage_limits: conta.get("usageLimits").cloned() }
}

fn account_key(r: &Relatorio) -> Option<String> {
    if let Some(e) = r.email.as_deref().map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty()) {
        return Some(format!("{}:{e}", r.driver));
    }
    r.usage_limits.as_ref().and_then(|l| s(l, "credentialFingerprint")).filter(|f| !f.is_empty()).map(|f| format!("{}:credential:{f}", r.driver))
}

/// `accountKeyResolver`: a mesma conta em vários lugares tem uma chave; o espaço de trabalho separa.
fn resolvedor(relatorios: &[Relatorio]) -> impl Fn(&Relatorio) -> Option<String> {
    let mut espacos: HashMap<String, Vec<String>> = HashMap::new();
    for r in relatorios {
        if let (Some(k), Some(w)) = (account_key(r), &r.workspace_id) {
            let v = espacos.entry(k).or_default();
            if !v.contains(w) {
                v.push(w.clone());
            }
        }
    }
    move |r: &Relatorio| {
        let k = account_key(r)?;
        if let Some(w) = &r.workspace_id {
            return Some(format!("{k}:{w}"));
        }
        match espacos.get(&k) {
            None => Some(k),
            Some(v) if v.len() == 1 => Some(format!("{k}:{}", v[0])),
            Some(_) => None,
        }
    }
}

fn nome_conta_hub(conta: &Value) -> String {
    let id = s(conta, "id").unwrap_or("");
    if id.len() >= 5 && id[id.len() - 5..].eq_ignore_ascii_case(".json") { id[..id.len() - 5].to_string() } else { id.to_string() }
}

/// `hubIdentity`: só um endpoint remoto nomeia o mesmo hub entre ambientes.
fn hub_identity(env: &str, fonte: &Value) -> String {
    let id = s(fonte, "id").unwrap_or("");
    let Some(endpoint) = s(fonte, "endpoint") else { return format!("{env}:{id}") };
    let host = (|| {
        let resto = endpoint.strip_prefix("https://").or_else(|| endpoint.strip_prefix("http://"))?;
        let h = if let Some(r) = resto.strip_prefix('[') {
            let fim = r.find(']')?;
            format!("[{}]", &r[..fim])
        } else {
            let fim = resto.find([':', '/', '?', '#', '@']).unwrap_or(resto.len());
            resto[..fim].to_string()
        };
        (!h.is_empty()).then_some(h)
    })();
    let local = match &host {
        None => true,
        Some(h) => {
            let baixo = h.to_lowercase();
            is_local_loopback_host(h)
                || is_wildcard_host(Some(h))
                || baixo.trim_end_matches('.').ends_with(".localhost")
                || baixo.starts_with("[::ffff:127.")
                || (baixo.starts_with("[::ffff:7f") && baixo.len() > 12 && baixo.as_bytes()[12] == b':')
        }
    };
    if local { format!("{env}:{id}") } else { endpoint.to_string() }
}

/// `LimitAccount`.
#[derive(Clone, Debug, PartialEq)]
pub struct ContaLimite {
    pub key: String,
    pub driver: String,
    pub display_name: Option<String>,
    pub email: Option<String>,
    pub plan: Option<String>,
    pub accent_color: Option<String>,
    pub environments: Vec<(String, String)>,
    pub source_label: Option<String>,
    /// Ambiente e a entrada de `ProviderConsumeResetCreditInput`.
    pub redeem: Option<(String, Value)>,
    pub limits: Value,
}

/// `limitsNotice` (sem tradução: os textos em inglês do T3).
pub fn limits_notice(limits: &Value) -> Option<String> {
    let un = limits.get("unavailable");
    match un.and_then(|u| s(u, "reason")) {
        Some("unsupported") => return Some(un.and_then(|u| s(u, "message")).unwrap_or("This account has no subscription limits.").to_string()),
        Some("probeFailed") => return Some(un.and_then(|u| s(u, "message")).unwrap_or("Could not read limits.").to_string()),
        _ => {}
    }
    arr(limits, "windows").is_empty().then(|| "No limits reported.".to_string())
}

/// `collectLimitAccounts`.
pub fn collect_limit_accounts(apresentacoes: &[Apresentacao]) -> Vec<ContaLimite> {
    let mut contas: Vec<(String, ContaLimite)> = vec![];
    let mut creditos: HashMap<String, ContaLimite> = HashMap::new();
    let mut hubs: HashMap<String, ContaLimite> = HashMap::new();
    let mut planos: HashMap<String, ContaLimite> = HashMap::new();
    let mut mescla = |key: String, next: ContaLimite| {
        let mais_novo = |a: &ContaLimite, b: Option<&ContaLimite>| b.is_none_or(|b| checked(&a.limits) > checked(&b.limits));
        if next.redeem.as_ref().is_some_and(|(_, i)| i.get("sourceId").is_some()) && mais_novo(&next, hubs.get(&key)) {
            hubs.insert(key.clone(), next.clone());
        }
        if next.limits.get("resetCredits").is_some_and(|c| !c.is_null()) && mais_novo(&next, creditos.get(&key)) {
            creditos.insert(key.clone(), next.clone());
        }
        if next.plan.is_some() && mais_novo(&next, planos.get(&key)) {
            planos.insert(key.clone(), next.clone());
        }
        let Some(pos) = contas.iter().position(|(k, _)| *k == key) else {
            contas.push((key, next));
            return;
        };
        let previous = contas[pos].1.clone();
        let fresher = checked(&next.limits) > checked(&previous.limits);
        let mut environments = previous.environments.clone();
        for e in &next.environments {
            if !environments.iter().any(|x| x.0 == e.0) {
                environments.push(e.clone());
            }
        }
        let winner = if fresher { &next } else { &previous };
        let credito = creditos.get(&key);
        let hub_email = [&previous, &next].iter().any(|a| a.environments.is_empty() && a.email.is_some());
        let display = previous.display_name.clone().or(next.display_name.clone());
        let display = if hub_email && display.as_deref().map(str::to_lowercase) == provider_display_name(&previous.driver).map(str::to_lowercase) { None } else { display };
        let mut limits = winner.limits.clone();
        if let Some(o) = limits.as_object_mut() {
            match credito.and_then(|c| c.limits.get("resetCredits")).filter(|c| !c.is_null()) {
                Some(c) => {
                    o.insert("resetCredits".into(), c.clone());
                }
                None => {
                    o.remove("resetCredits");
                }
            }
        }
        let redeem = hubs.get(&key).and_then(|h| h.redeem.clone()).or_else(|| match credito {
            Some(c) => c.redeem.clone(),
            None => winner.redeem.clone().or(previous.redeem.clone()).or(next.redeem.clone()),
        });
        contas[pos].1 = ContaLimite {
            display_name: display,
            plan: planos.get(&key).and_then(|p| p.plan.clone()).or(previous.plan.clone()).or(next.plan.clone()),
            accent_color: previous.accent_color.clone().or(next.accent_color.clone()),
            source_label: if environments.is_empty() { previous.source_label.clone().or(next.source_label.clone()) } else { None },
            environments,
            redeem,
            limits,
            ..previous
        };
    };
    let todos: Vec<Relatorio> = apresentacoes
        .iter()
        .flat_map(|a| provedores(a).iter().filter(|p| bool_de(p, "enabled")).map(relatorio_nativo).chain(fontes(a).iter().flat_map(|f| arr(f, "accounts").iter().map(relatorio_hub))).collect::<Vec<_>>())
        .collect();
    let resolve = resolvedor(&todos);
    for a in apresentacoes {
        for p in providers_with_limits(provedores(a)) {
            let limites = &p["usageLimits"];
            if limits_notice(limites).is_some() {
                continue;
            }
            let instancia = s(p, "instanceId").unwrap_or("");
            let auth = p.get("auth").cloned().unwrap_or(Value::Null);
            mescla(
                resolve(&relatorio_nativo(p)).unwrap_or_else(|| format!("{}:{instancia}", a.environment_id)),
                ContaLimite {
                    key: format!("{}:{instancia}", a.environment_id),
                    driver: s(p, "driver").unwrap_or("").into(),
                    display_name: s(p, "displayName").map(str::trim).filter(|d| !d.is_empty()).map(str::to_string),
                    email: s(&auth, "email").map(str::to_string),
                    plan: s(&auth, "label").map(str::to_string),
                    accent_color: s(p, "accentColor").map(str::to_string),
                    environments: vec![(a.environment_id.clone(), a.label.clone())],
                    source_label: None,
                    redeem: Some((a.environment_id.clone(), json!({"instanceId": instancia}))),
                    limits: limites.clone(),
                },
            );
        }
    }
    let rotular = apresentacoes.len() > 1;
    for a in apresentacoes {
        for f in fontes(a) {
            let rotulo_fonte = s(f, "label").unwrap_or("");
            let source_label = if rotular { format!("{} · {rotulo_fonte}", a.label) } else { rotulo_fonte.to_string() };
            for conta in arr(f, "accounts") {
                let limites = &conta["usageLimits"];
                if limits_notice(limites).is_some() {
                    continue;
                }
                let resolvida = resolve(&relatorio_hub(conta));
                let hub = if resolvida.is_some() { format!("{}:{}", a.environment_id, s(f, "id").unwrap_or("")) } else { hub_identity(&a.environment_id, f) };
                let key = format!("{hub}:{}{}", s(conta, "id").unwrap_or(""), s(conta, "workspaceId").map(|w| format!(":{w}")).unwrap_or_default());
                let credito = limites.get("resetCredits").and_then(|c| s(c, "nextCreditId"));
                mescla(
                    resolvida.unwrap_or_else(|| key.clone()),
                    ContaLimite {
                        key,
                        driver: s(conta, "driver").unwrap_or("").into(),
                        display_name: if s(conta, "email").is_some() { None } else { Some(nome_conta_hub(conta)) },
                        email: s(conta, "email").map(str::to_string),
                        plan: s(conta, "plan").map(str::to_string),
                        accent_color: None,
                        environments: vec![],
                        source_label: Some(source_label.clone()),
                        redeem: credito.map(|c| (a.environment_id.clone(), json!({"sourceId": s(f, "id"), "accountId": s(conta, "id"), "creditId": c}))),
                        limits: limites.clone(),
                    },
                );
            }
        }
    }
    contas.into_iter().map(|(_, c)| c).collect()
}

/// `LimitPoolMember`.
#[derive(Clone, Debug, PartialEq)]
pub struct MembroPoco {
    pub account: ContaLimite,
    pub window: Value,
    pub refill_percent: f64,
}

/// `LimitPoolWindow`.
#[derive(Clone, Debug, PartialEq)]
pub struct JanelaPoco {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub members: Vec<MembroPoco>,
    /// Uma coluna por conta do poço: o membro dela, ou `None` (a conta não informou esta janela).
    pub columns: Vec<(String, Option<MembroPoco>)>,
    pub remaining_percent: f64,
    pub used_percent: f64,
    pub pace: Option<&'static str>,
    /// (chave da conta, quando, quanto restaura)
    pub resets: Vec<(String, f64, f64)>,
}

/// `LimitPool`.
#[derive(Clone, Debug, PartialEq)]
pub struct Poco {
    pub driver: String,
    pub accounts: Vec<ContaLimite>,
    pub windows: Vec<JanelaPoco>,
}

fn ordem_tipo(kind: &str) -> u8 {
    match kind {
        "session" => 0,
        "weekly" => 1,
        "monthly" => 2,
        _ => 3,
    }
}

fn reset_millis(w: &Value) -> Option<f64> {
    let at = date(s(w, "resetsAt"));
    s(w, "resetsAt").and(at.is_finite().then_some(at))
}

/// `elapsedShare`: quanto da janela já passou (0 a 1), ou `None` sem relógio.
pub fn elapsed_share(w: &Value, now: f64) -> Option<f64> {
    let resets = reset_millis(w)?;
    let dur = num(w, "windowDurationMins")?;
    let len = dur * MINUTE;
    if len <= 0.0 {
        return None;
    }
    Some(((len - (resets - now)) / len).clamp(0.0, 1.0))
}

/// `paceRemainingPercent`: a barra mostra o que resta, então o ritmo justo segue o tempo restante.
pub fn pace_remaining_percent(w: &Value, now: f64) -> Option<f64> {
    elapsed_share(w, now).map(|e| round((1.0 - e) * 100.0))
}

fn pace_of_shares(used: f64, elapsed: f64) -> &'static str {
    let gap = used - elapsed * 100.0;
    if gap > 5.0 {
        "ahead"
    } else if gap < -5.0 {
        "under"
    } else {
        "on"
    }
}

/// `paceOf`.
pub fn pace_of(w: &Value, now: f64) -> Option<&'static str> {
    elapsed_share(w, now).map(|e| pace_of_shares(num(w, "usedPercent").unwrap_or(0.0), e))
}

/// `remainingPercent`.
pub fn remaining_percent(w: &Value) -> f64 {
    round(100.0 - num(w, "usedPercent").unwrap_or(0.0).clamp(0.0, 100.0))
}

fn pool_key(driver: &str, w: &Value) -> String {
    let kind = s(w, "kind").unwrap_or("");
    if driver == "codex" { kind.to_string() } else { format!("{kind}:{}", s(w, "id").unwrap_or("")) }
}

fn plan_capacity(c: &ContaLimite, kind: &str) -> Option<f64> {
    let plano = c.plan.as_deref()?;
    if c.driver == "codex" && (kind == "session" || kind == "weekly") {
        return match plano {
            "ChatGPT Plus Subscription" => Some(1.0),
            "ChatGPT Pro 100 Subscription" => Some(5.0),
            "ChatGPT Pro 200 Subscription" => Some(20.0),
            _ => None,
        };
    }
    if c.driver == "claudeAgent" && kind == "session" {
        return match plano {
            "Pro" => Some(1.0),
            "Max" => Some(5.0),
            "Ultra" => Some(20.0),
            _ => None,
        };
    }
    None
}

/// `poolMember`: a sessão bloqueada pela semana esgotada conta como 100% e volta quando dá.
fn pool_member(c: &ContaLimite, reported: &Value, now: f64) -> MembroPoco {
    let used = num(reported, "usedPercent").unwrap_or(0.0);
    let gasto_semanal = (s(reported, "kind") == Some("session"))
        .then(|| {
            arr(&c.limits, "windows").iter().find(|w| {
                num(w, "usedPercent").unwrap_or(0.0) >= 100.0
                    && if c.driver == "claudeAgent" { s(w, "id") == Some("seven_day") } else { c.driver == "codex" && s(w, "kind") == Some("weekly") }
            })
        })
        .flatten();
    let Some(semanal) = gasto_semanal else { return MembroPoco { account: c.clone(), window: reported.clone(), refill_percent: used } };
    let reset_semana = reset_millis(semanal);
    let reset_sessao = reset_millis(reported);
    let corte = now.max(checked(&c.limits));
    let mut resets_at: Option<Value> = None;
    let mut refill = 0.0;
    if let (Some(rs), Some(rss)) = (reset_semana, reset_sessao) {
        if rs > corte && rss > corte {
            if rss <= rs {
                resets_at = semanal.get("resetsAt").cloned();
                refill = 100.0;
            } else if used >= 100.0 {
                resets_at = reported.get("resetsAt").cloned();
                refill = 100.0;
            } else {
                resets_at = semanal.get("resetsAt").cloned();
                refill = 100.0 - used.clamp(0.0, 100.0);
            }
        }
    }
    let mut w = reported.as_object().cloned().unwrap_or_default();
    w.insert("usedPercent".into(), json!(100));
    w.remove("windowDurationMins");
    match resets_at {
        Some(r) => {
            w.insert("resetsAt".into(), r);
        }
        None => {
            w.remove("resetsAt");
        }
    }
    MembroPoco { account: c.clone(), window: Value::Object(w), refill_percent: refill }
}

fn pool_windows(contas: &[ContaLimite], now: f64) -> Vec<JanelaPoco> {
    let mut por_chave: Vec<(String, Vec<MembroPoco>)> = vec![];
    for c in contas {
        for reported in arr(&c.limits, "windows") {
            let m = pool_member(c, reported, now);
            let pooled = pool_key(&c.driver, &m.window);
            let ja = por_chave.iter().find(|(k, _)| *k == pooled).is_some_and(|(_, v)| v.iter().any(|x| x.account.key == c.key));
            let key = if ja { format!("{}:{}", s(&m.window, "kind").unwrap_or(""), s(&m.window, "id").unwrap_or("")) } else { pooled };
            match por_chave.iter_mut().find(|(k, _)| *k == key) {
                Some((_, v)) => v.push(m),
                None => por_chave.push((key, vec![m])),
            }
        }
    }
    let mut pocos: Vec<JanelaPoco> = por_chave
        .into_iter()
        .map(|(key, members)| {
            let first = members[0].window.clone();
            let kind = s(&first, "kind").unwrap_or("").to_string();
            let id = if members[0].account.driver == "codex" { key.clone() } else { s(&first, "id").unwrap_or("").to_string() };
            let caps: Vec<Option<f64>> = members.iter().map(|m| plan_capacity(&m.account, &kind)).collect();
            let pesos: Vec<f64> = if caps.iter().all(Option::is_some) { caps.iter().map(|c| c.unwrap()).collect() } else { vec![1.0; members.len()] };
            let total: f64 = pesos.iter().sum();
            let used = members.iter().zip(&pesos).map(|(m, w)| num(&m.window, "usedPercent").unwrap_or(0.0) * w).sum::<f64>() / total;
            let timed: Vec<(f64, f64, f64)> = members.iter().zip(&pesos).filter_map(|(m, w)| elapsed_share(&m.window, now).map(|e| (num(&m.window, "usedPercent").unwrap_or(0.0), e, *w))).collect();
            let tw: f64 = timed.iter().map(|t| t.2).sum();
            let timed_used = timed.iter().map(|t| t.0 * t.2).sum::<f64>() / tw;
            let mean_elapsed = (!timed.is_empty()).then(|| timed.iter().map(|t| t.1 * t.2).sum::<f64>() / tw);
            let mut resets: Vec<(String, f64, f64)> = members.iter().zip(&pesos).filter_map(|(m, w)| reset_millis(&m.window).map(|at| (m.account.key.clone(), at, round(m.refill_percent * w / total)))).collect();
            resets.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            JanelaPoco {
                id,
                label: s(&first, "label").unwrap_or("").into(),
                columns: contas.iter().map(|c| (c.key.clone(), members.iter().find(|m| m.account.key == c.key).cloned())).collect(),
                used_percent: round(used),
                remaining_percent: round(100.0 - used),
                pace: mean_elapsed.map(|e| pace_of_shares(timed_used, e)),
                resets,
                kind,
                members,
            }
        })
        .collect();
    pocos.sort_by_key(|p| ordem_tipo(&p.kind));
    pocos
}

/// `collectLimitPools`: um poço por driver, contas pela ordem do reinício da primeira janela.
pub fn collect_limit_pools(contas: &[ContaLimite], now: f64) -> Vec<Poco> {
    let mut por_driver: Vec<(String, Vec<ContaLimite>)> = vec![];
    for c in contas {
        match por_driver.iter_mut().find(|(d, _)| *d == c.driver) {
            Some((_, v)) => v.push(c.clone()),
            None => por_driver.push((c.driver.clone(), vec![c.clone()])),
        }
    }
    por_driver
        .into_iter()
        .map(|(driver, membros)| {
            let mut todas: Vec<&Value> = membros.iter().flat_map(|c| arr(&c.limits, "windows")).collect();
            todas.sort_by_key(|w| ordem_tipo(s(w, "kind").unwrap_or("")));
            let ordem = todas.first().map(|w| pool_key(&driver, w));
            let reinicio = |c: &ContaLimite| -> f64 {
                arr(&c.limits, "windows")
                    .iter()
                    .find(|w| Some(pool_key(&driver, w)) == ordem)
                    .and_then(|w| reset_millis(&pool_member(c, w, now).window))
                    .unwrap_or(f64::INFINITY)
            };
            let nome = |c: &ContaLimite| c.display_name.clone().or(c.email.clone()).unwrap_or(c.key.clone()).to_lowercase();
            let mut ordenadas = membros.clone();
            ordenadas.sort_by(|a, b| {
                reinicio(a).partial_cmp(&reinicio(b)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| nome(a).cmp(&nome(b))).then_with(|| a.key.cmp(&b.key))
            });
            let windows = pool_windows(&ordenadas, now);
            Poco { driver, accounts: ordenadas, windows }
        })
        .collect()
}

fn total_duplicado_cursor(p: &Poco) -> bool {
    if p.windows.len() != 2 {
        return false;
    }
    let (Some(total), Some(auto)) = (p.windows.iter().find(|w| w.id == "totalPercentUsed"), p.windows.iter().find(|w| w.id == "autoPercentUsed")) else { return false };
    total.members.len() == auto.members.len()
        && total.members.iter().all(|m| {
            arr(&m.account.limits, "windows").iter().any(|c| s(c, "id") == Some(&auto.id) && s(c, "kind") == Some(&auto.kind) && c.get("usedPercent") == m.window.get("usedPercent") && c.get("resetsAt") == m.window.get("resetsAt"))
        })
}

/// `displayLimitWindows`: Antigravity com Gemini primeiro; Cursor sem o total quando é redundante.
pub fn display_limit_windows(p: &Poco) -> Vec<JanelaPoco> {
    let mut w = p.windows.clone();
    if p.driver == "antigravity" {
        let base = |id: &str| {
            for suf in ["-5h", "-weekly", "-quota"] {
                if let Some(b) = id.strip_suffix(suf) {
                    return b.to_string();
                }
            }
            id.to_string()
        };
        w.sort_by(|a, b| (!a.id.starts_with("gemini-")).cmp(&!b.id.starts_with("gemini-")).then_with(|| base(&a.id).cmp(&base(&b.id))).then_with(|| ordem_tipo(&a.kind).cmp(&ordem_tipo(&b.kind))));
        return w;
    }
    if p.driver != "cursor" {
        return w;
    }
    let esconde = (w.iter().any(|x| x.id == "autoPercentUsed") && w.iter().any(|x| x.id == "apiPercentUsed")) || total_duplicado_cursor(p);
    w.retain(|x| !esconde || x.id != "totalPercentUsed");
    w.sort_by_key(|x| cursor_rank(&x.id));
    w
}

/// `cursorUsageWindowDetails`: rótulo e descrição da janela do Cursor (sem rótulo quando é a única ou duplicada).
pub fn cursor_usage_window_details(id: &str, p: &Poco) -> Option<(Option<&'static str>, Option<&'static str>)> {
    let (_, label, desc) = CURSOR_USAGE_WINDOWS.iter().find(|(i, _, _)| *i == id)?;
    if (p.windows.len() == 1 && id == "totalPercentUsed") || total_duplicado_cursor(p) {
        Some((None, None))
    } else {
        Some((Some(label), Some(desc)))
    }
}

/// `ResetCountdown`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contagem {
    Agora,
    Ja,
    Em(f64),
}

/// `resetCountdown`.
pub fn reset_countdown(w: &Value, now: f64) -> Option<Contagem> {
    let at = reset_millis(w)?;
    Some(if at <= now {
        Contagem::Agora
    } else if at - now < MINUTE {
        Contagem::Ja
    } else {
        Contagem::Em(at - now)
    })
}

pub const USAGE_LIMITS_COMMAND_NAME: &str = "usage-limits";
pub const USAGE_LIMITS_COMMAND_DESCRIPTION: &str = "Show this provider's usage limits";

/// `isUsageLimitsCommand`.
pub fn is_usage_limits_command(prompt: &str) -> bool {
    prompt.trim().to_lowercase() == "/usage-limits"
}

fn fonte_ilegivel(f: &Value) -> bool {
    f.get("error").is_some_and(|e| !e.is_null()) && arr(f, "accounts").is_empty()
}

/// `hasProviderUsageLimits`.
pub fn has_provider_usage_limits(driver: &str, providers: &[Value], sources: &[Value]) -> bool {
    providers_with_limits(providers).iter().any(|p| s(p, "driver") == Some(driver)) || sources.iter().any(|f| arr(f, "accounts").iter().any(|a| s(a, "driver") == Some(driver)) || fonte_ilegivel(f))
}

/// `sameUsageLimitCommandCoverage`: só os drivers oferecidos contam, não a cota que se moveu.
pub fn same_usage_limit_command_coverage(previous: &[Value], next: &[Value]) -> bool {
    let cobertura = |fs: &[Value]| -> HashSet<String> {
        fs.iter().flat_map(|f| if fonte_ilegivel(f) { vec!["*".to_string()] } else { arr(f, "accounts").iter().map(|a| s(a, "driver").unwrap_or("").to_string()).collect() }).collect()
    };
    cobertura(previous) == cobertura(next)
}

/// `withUsageLimitsCommands`: anuncia `/usage-limits` no catálogo global e nos de workspace.
pub fn with_usage_limits_commands(providers: &[Value], sources: &[Value]) -> Vec<Value> {
    let mut suportados: HashSet<String> = providers_with_limits(providers).iter().filter_map(|p| s(p, "driver").map(str::to_string)).collect();
    suportados.extend(sources.iter().flat_map(|f| arr(f, "accounts").iter().filter_map(|a| s(a, "driver").map(str::to_string))));
    let ilegivel = sources.iter().any(fonte_ilegivel);
    let comandos = |itens: &[Value]| -> Value {
        let mut v: Vec<Value> = itens.iter().filter(|c| s(c, "name") != Some(USAGE_LIMITS_COMMAND_NAME)).cloned().collect();
        v.push(json!({"name": USAGE_LIMITS_COMMAND_NAME, "description": USAGE_LIMITS_COMMAND_DESCRIPTION}));
        Value::Array(v)
    };
    providers
        .iter()
        .map(|p| {
            if !ilegivel && !suportados.contains(s(p, "driver").unwrap_or("")) {
                return p.clone();
            }
            let mut o: Map<String, Value> = p.as_object().cloned().unwrap_or_default();
            o.insert("slashCommands".into(), comandos(arr(p, "slashCommands")));
            if let Some(snaps) = p.get("workspaceSnapshots").and_then(Value::as_array) {
                let novos: Vec<Value> = snaps
                    .iter()
                    .map(|sn| {
                        let mut so = sn.as_object().cloned().unwrap_or_default();
                        so.insert("slashCommands".into(), comandos(arr(sn, "slashCommands")));
                        Value::Object(so)
                    })
                    .collect();
                o.insert("workspaceSnapshots".into(), Value::Array(novos));
            }
            Value::Object(o)
        })
        .collect()
}

/// `collectProviderUsageLimits`: o relatório de `/usage-limits` para a instância escolhida.
pub fn collect_provider_usage_limits(instance_id: &str, providers: &[Value], sources: &[Value], created_at: &str) -> Option<Value> {
    let selecionado = providers.iter().find(|p| s(p, "instanceId") == Some(instance_id))?;
    let driver = s(selecionado, "driver").unwrap_or("");
    if !has_provider_usage_limits(driver, providers, sources) {
        return None;
    }
    let todos: Vec<Relatorio> = providers.iter().filter(|p| bool_de(p, "enabled")).map(relatorio_nativo).chain(sources.iter().flat_map(|f| arr(f, "accounts").iter().map(relatorio_hub))).collect();
    let resolve = resolvedor(&todos);
    // (chave, (uso: provedor, limites), créditos)
    let mut nativos: Vec<(String, (Value, Value), Option<(Value, Value)>)> = vec![];
    for p in providers_with_limits(providers) {
        if s(p, "driver") != Some(driver) {
            continue;
        }
        let limites = p["usageLimits"].clone();
        let key = resolve(&relatorio_nativo(p)).unwrap_or_else(|| format!("instance:{}", s(p, "instanceId").unwrap_or("")));
        let pos = nativos.iter().position(|(k, _, _)| *k == key);
        let usavel = limits_notice(&limites).is_none();
        let (vence, credito_anterior) = match pos {
            None => (true, None),
            Some(i) => {
                let ant = &nativos[i];
                let ant_usavel = limits_notice(&ant.1 .1).is_none();
                (usavel && !ant_usavel || (usavel == ant_usavel && checked(&limites) > checked(&ant.1 .1)), ant.2.clone())
            }
        };
        let tem_credito = limites.get("resetCredits").is_some_and(|c| !c.is_null());
        let creditos = if tem_credito && credito_anterior.as_ref().is_none_or(|c| checked(&limites) > checked(&c.1)) { Some((p.clone(), limites.clone())) } else { credito_anterior };
        match pos {
            None => nativos.push((key, (p.clone(), limites), creditos)),
            Some(i) => {
                if vence {
                    nativos[i].1 = (p.clone(), limites);
                }
                nativos[i].2 = creditos;
            }
        }
    }
    let chaves_nativas: HashSet<String> = nativos.iter().filter_map(|(_, (p, l), _)| resolve(&relatorio_nativo(p)).filter(|_| !arr(l, "windows").is_empty() && l.get("unavailable").is_none_or(Value::is_null))).collect();
    let mut contas: Vec<Value> = vec![];
    let mut avisos: Vec<String> = vec![];
    for (_, (p, limites), creditos) in &nativos {
        let key = resolve(&relatorio_nativo(p));
        let mut hub_creditos: Vec<(&Value, &Value)> = sources
            .iter()
            .flat_map(|f| arr(f, "accounts").iter().map(move |a| (f, a)))
            .filter(|(_, a)| key.is_some() && resolve(&relatorio_hub(a)) == key && a["usageLimits"].get("resetCredits").is_some_and(|c| !c.is_null()) && limits_notice(&a["usageLimits"]).is_none())
            .collect();
        hub_creditos.sort_by(|x, y| checked(&y.1["usageLimits"]).partial_cmp(&checked(&x.1["usageLimits"])).unwrap_or(std::cmp::Ordering::Equal));
        let hub = hub_creditos.first().copied();
        let hub_credit_id = hub.and_then(|(_, a)| a["usageLimits"]["resetCredits"].get("nextCreditId")).and_then(Value::as_str);
        let mostra_hub = hub.is_some_and(|(_, a)| creditos.as_ref().is_none_or(|c| checked(&a["usageLimits"]) > checked(&c.1)));
        let creditos_mostrados = if mostra_hub { hub.map(|(_, a)| a["usageLimits"]["resetCredits"].clone()) } else { creditos.as_ref().map(|c| c.1["resetCredits"].clone()) };
        let instancia = s(p, "instanceId").unwrap_or("");
        let auth = p.get("auth").cloned().unwrap_or(Value::Null);
        let mut o = Map::new();
        o.insert("id".into(), json!(instancia));
        o.insert("driver".into(), json!(driver));
        let nome = s(p, "displayName").map(str::trim).filter(|d| !d.is_empty()).unwrap_or(driver);
        o.insert("label".into(), json!(format!("{nome} [{instancia}]")));
        if let Some(pl) = s(&auth, "label") {
            o.insert("plan".into(), json!(pl));
        }
        o.insert("instanceId".into(), json!(instancia));
        let entrada = match (hub_credit_id, hub) {
            (Some(c), Some((f, a))) => json!({"sourceId": s(f, "id"), "accountId": s(a, "id"), "creditId": c}),
            _ => json!({"instanceId": creditos.as_ref().and_then(|c| s(&c.0, "instanceId")).unwrap_or(instancia)}),
        };
        o.insert("resetCreditInput".into(), entrada);
        for (k, v) in [("displayName", s(p, "displayName")), ("accentColor", s(p, "accentColor")), ("email", s(&auth, "email"))] {
            if let Some(v) = v.filter(|v| !v.is_empty()) {
                o.insert(k.into(), json!(v));
            }
        }
        let mut l = limites.clone();
        if let (Some(c), Some(lo)) = (creditos_mostrados.filter(|c| !c.is_null()), l.as_object_mut()) {
            lo.insert("resetCredits".into(), c);
        }
        o.insert("limits".into(), l);
        contas.push(Value::Object(o));
    }
    for f in sources {
        let do_driver: Vec<&Value> = arr(f, "accounts").iter().filter(|a| s(a, "driver") == Some(driver)).collect();
        for a in &do_driver {
            if resolve(&relatorio_hub(a)).is_some_and(|k| chaves_nativas.contains(&k)) {
                continue;
            }
            let mut o = Map::new();
            o.insert("id".into(), json!(format!("{}:{}", s(f, "id").unwrap_or(""), s(a, "id").unwrap_or(""))));
            o.insert("driver".into(), json!(s(a, "driver")));
            o.insert("label".into(), json!(format!("{} · {}", s(f, "label").unwrap_or(""), nome_conta_hub(a))));
            o.insert("sourceLabel".into(), json!("CLI Proxy"));
            if let Some(c) = a["usageLimits"].get("resetCredits").and_then(|c| s(c, "nextCreditId")) {
                o.insert("resetCreditInput".into(), json!({"sourceId": s(f, "id"), "accountId": s(a, "id"), "creditId": c}));
            }
            for k in ["plan", "email"] {
                if let Some(v) = s(a, k) {
                    o.insert(k.into(), json!(v));
                }
            }
            o.insert("limits".into(), a["usageLimits"].clone());
            contas.push(Value::Object(o));
        }
        if let Some(e) = s(f, "error") {
            if !do_driver.is_empty() || arr(f, "accounts").is_empty() {
                avisos.push(format!("{}: {e}", s(f, "label").unwrap_or("")));
            }
        }
    }
    Some(json!({"createdAt": created_at, "accounts": contas, "notices": avisos}))
}

// ---------------------------------------------------------------------------------------------
// usageLimitsCopy
// ---------------------------------------------------------------------------------------------

/// `unshownFailedHubAccounts` (T3 #36939): contas do hub cuja leitura falhou e que nenhum outro relatório mostra como
/// linha, com o nome (e-mail ou id do arquivo). Chave: (apresentação, fonte, conta).
fn contas_hub_falhas_sem_linha(apresentacoes: &[Apresentacao]) -> HashMap<(usize, usize, usize), String> {
    let todos: Vec<Relatorio> = apresentacoes
        .iter()
        .flat_map(|a| provedores(a).iter().filter(|p| bool_de(p, "enabled")).map(relatorio_nativo).chain(fontes(a).iter().flat_map(|f| arr(f, "accounts").iter().map(relatorio_hub))).collect::<Vec<_>>())
        .collect();
    let resolve = resolvedor(&todos);
    let chave_hub = |a: &Apresentacao, f: &Value, conta: &Value| -> String {
        resolve(&relatorio_hub(conta)).unwrap_or_else(|| format!("{}:{}{}", hub_identity(&a.environment_id, f), s(conta, "id").unwrap_or(""), s(conta, "workspaceId").map(|w| format!(":{w}")).unwrap_or_default()))
    };
    let mut mostradas: HashSet<String> = HashSet::new();
    for a in apresentacoes {
        for p in providers_with_limits(provedores(a)) {
            if limits_notice(&p["usageLimits"]).is_none() {
                mostradas.insert(resolve(&relatorio_nativo(p)).unwrap_or_else(|| format!("{}:{}", a.environment_id, s(p, "instanceId").unwrap_or(""))));
            }
        }
        for f in fontes(a) {
            for conta in arr(f, "accounts") {
                if limits_notice(&conta["usageLimits"]).is_none() {
                    mostradas.insert(chave_hub(a, f, conta));
                }
            }
        }
    }
    let mut falhas = HashMap::new();
    for (ai, a) in apresentacoes.iter().enumerate() {
        for (fi, f) in fontes(a).iter().enumerate() {
            for (ci, conta) in arr(f, "accounts").iter().enumerate() {
                if conta["usageLimits"].get("unavailable").and_then(|u| s(u, "reason")) != Some("probeFailed") || mostradas.contains(&chave_hub(a, f, conta)) {
                    continue;
                }
                falhas.insert((ai, fi, ci), s(conta, "email").map(str::to_string).unwrap_or_else(|| nome_conta_hub(conta)));
            }
        }
    }
    falhas
}

/// `collectLimitNotices`: um aviso por provedor ou fonte com problema, rotulado pelo ambiente
/// quando há mais de um.
pub fn collect_limit_notices(apresentacoes: &[Apresentacao]) -> Vec<String> {
    let falhas_hub = contas_hub_falhas_sem_linha(apresentacoes);
    let mut avisos: Vec<String> = vec![];
    let mut add = |a: String| {
        if !avisos.contains(&a) {
            avisos.push(a);
        }
    };
    let varios = apresentacoes.len() > 1;
    for (ai, a) in apresentacoes.iter().enumerate() {
        let rotulo = |sujeito: &str| if varios { format!("{} · {sujeito}", a.label) } else { sujeito.to_string() };
        for p in providers_with_limits(provedores(a)) {
            let l = &p["usageLimits"];
            // T3 #40481: "unsupported" sem mensagem é conta sem limites (some); com mensagem mostra o motivo, a não ser
            // que haja link de uso externo.
            if l.get("unavailable").and_then(|u| s(u, "reason")) == Some("unsupported")
                && (l["unavailable"].get("message").and_then(Value::as_str).is_none_or(str::is_empty) || l.get("externalUsage").is_some_and(|x| !x.is_null()))
            {
                continue;
            }
            let nome = s(p, "displayName").map(str::trim).filter(|d| !d.is_empty()).unwrap_or(s(p, "driver").unwrap_or(""));
            if let Some(n) = limits_notice(l) {
                add(format!("{}: {n}", rotulo(nome)));
            }
        }
        for (fi, f) in fontes(a).iter().enumerate() {
            let rot = rotulo(s(f, "label").unwrap_or(""));
            if let Some(e) = s(f, "error") {
                add(format!("{rot}: {e}"));
            } else if arr(f, "accounts").is_empty() {
                add(format!("{rot}: No accounts reported."));
            }
            // T3 #36939: a conta do hub cuja leitura falhou não some calada.
            for (ci, conta) in arr(f, "accounts").iter().enumerate() {
                if let (Some(nome), Some(aviso)) = (falhas_hub.get(&(ai, fi, ci)), limits_notice(&conta["usageLimits"])) {
                    add(format!("{rot} · {nome}: {aviso}"));
                }
            }
        }
    }
    avisos
}

/// `formatDuration`: `2d 3h`, `2h 5m` ou `5m`.
pub fn format_duration(ms: f64) -> String {
    let r = ms.max(0.0);
    let dias = (r / DAY).floor();
    let horas = ((r % DAY) / HOUR).floor();
    let minutos = ((r % HOUR) / MINUTE).floor();
    if dias > 0.0 {
        format!("{dias}d {horas}h")
    } else if horas > 0.0 {
        format!("{horas}h {minutos}m")
    } else {
        format!("{minutos}m")
    }
}

/// `formatResetsIn`: `resets in 2h 5m` (`full`), `in 2h 5m` (`in`) ou `↻ 2h 5m` (`refill`).
pub fn format_resets_in(w: &Value, now: f64, estilo: &str) -> Option<String> {
    Some(match reset_countdown(w, now)? {
        Contagem::Agora => "resets now".into(),
        Contagem::Ja => "Resets momentarily".into(),
        Contagem::Em(ms) => {
            let d = format_duration(ms);
            match estilo {
                "in" => format!("in {d}"),
                "refill" => format!("↻ {d}"),
                _ => format!("resets in {d}"),
            }
        }
    })
}

/// `ResetCreditChoice`.
#[derive(Clone, Debug, PartialEq)]
pub struct EscolhaCredito {
    pub key: String,
    pub summary: String,
    pub action_label: String,
    pub confirm_description: String,
    pub available_count: u64,
    pub input: Value,
}

/// `resetCreditChoices`: as opções de crédito de reinício como os clientes oferecem.
pub fn reset_credit_choices(credits: &Value, input: &Value, now: f64, compact: bool) -> Vec<EscolhaCredito> {
    let expira = |at: Option<&str>| at.map(|a| format_duration(date(Some(a)) - now));
    if let (Some(opcoes), true) = (credits.get("options").and_then(Value::as_array), input.get("instanceId").is_some()) {
        return opcoes
            .iter()
            .map(|o| {
                let label = s(o, "label").unwrap_or("");
                let count = o.get("availableCount").and_then(Value::as_u64).unwrap_or(0);
                let mut entrada = input.as_object().cloned().unwrap_or_default();
                entrada.insert("creditId".into(), o.get("creditId").cloned().unwrap_or(Value::Null));
                EscolhaCredito {
                    key: s(o, "creditId").unwrap_or("").into(),
                    summary: match expira(s(o, "expiresAt")) {
                        Some(e) => format!("{label} · {count} left · expires in {e}"),
                        None => format!("{label} · {count} left"),
                    },
                    action_label: "Use".into(),
                    confirm_description: format!("{label}: {} This cannot be undone.", s(o, "description").unwrap_or("")),
                    available_count: count,
                    input: Value::Object(entrada),
                }
            })
            .collect();
    }
    let count = credits.get("availableCount").and_then(Value::as_u64).unwrap_or(0);
    let e = expira(s(credits, "nextExpiresAt"));
    let plural = |n: u64| if n == 1 { "reset credit" } else { "reset credits" };
    let summary = if count == 0 {
        "No reset credits banked".to_string()
    } else if compact {
        match &e {
            Some(e) => format!("{count} banked · expires in {e}"),
            None => format!("{count} banked"),
        }
    } else {
        match &e {
            Some(e) => format!("{count} {} banked · next expires in {e}", plural(count)),
            None => format!("{count} {} banked", plural(count)),
        }
    };
    vec![EscolhaCredito {
        key: "next".into(),
        summary,
        action_label: "Use reset".into(),
        confirm_description: "This redeems one credit on your account and clears the current rate-limit windows. It cannot be undone.".into(),
        available_count: count,
        input: input.clone(),
    }]
}
