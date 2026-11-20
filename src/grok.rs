//! Grok CLI no disco: instalação, login, plano, modelos aceitos e uso das sessões.
//! Não lê `auth.json` (credencial). Só confere se o arquivo existe e tem tamanho.
//! O plano sai de `settings_cache.json`; os modelos, de `models_cache.json` ou do texto de `grok models`.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::Value;

/// Esforços que o `grok models` não lista, mas o cache da CLI traz quando o modelo aceita raciocínio.
const ESFORCOS_RESERVA: [&str; 4] = ["low", "medium", "high", "xhigh"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modelo {
    pub id: String,
    pub nome: String,
    pub esforcos: Vec<String>,
    /// Valor de `--effort` quando o usuário não escolhe.
    pub esforco_padrao: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalogo {
    pub modelos: Vec<Modelo>,
    pub padrao: Option<String>,
    pub esforco_padrao: Option<String>,
    /// Texto curto para o seletor: "conta conectada · SuperGrok Plus" ou "reserva".
    pub fonte: String,
    pub plano: String,
    pub logado: bool,
    pub versao: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uso {
    pub sessoes: u64,
    pub mensagens: u64,
    pub entrada: u64,
    pub saida: u64,
    pub modelos: Vec<String>,
    pub ultimo: String,
}

/// `grok.exe` em `%USERPROFILE%\.grok\bin`, ou ao lado se o caminho já for o executável.
pub fn executavel(home: &Path) -> Option<PathBuf> {
    let direto = home.join(".grok").join("bin").join(grok_exe_name());
    if direto.is_file() {
        return Some(direto);
    }
    if home.is_file() && home.file_name().is_some_and(|n| n.eq_ignore_ascii_case(grok_exe_name())) {
        return Some(home.to_path_buf());
    }
    None
}

fn grok_exe_name() -> &'static str {
    if cfg!(windows) { "grok.exe" } else { "grok" }
}

/// Pasta `.grok` a partir do executável (`…\.grok\bin\grok.exe`) ou de um home de teste.
pub fn pasta_grok(exe_ou_home: &Path) -> PathBuf {
    if let Some(bin) = exe_ou_home.parent() {
        if bin.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")) {
            if let Some(grok) = bin.parent() {
                if grok.file_name().is_some_and(|n| n.eq_ignore_ascii_case(".grok")) {
                    return grok.to_path_buf();
                }
            }
        }
    }
    if exe_ou_home.file_name().is_some_and(|n| n.eq_ignore_ascii_case(".grok")) {
        return exe_ou_home.to_path_buf();
    }
    exe_ou_home.join(".grok")
}

/// Login sem abrir o conteúdo de `auth.json`: arquivo presente e com bytes.
pub fn logado(pasta: &Path) -> bool {
    fs::metadata(pasta.join("auth.json")).ok().is_some_and(|m| m.is_file() && m.len() > 0)
}

/// Catálogo para o seletor. Sem cache e sem lista, fica o modelo de reserva.
pub fn catalogo(exe_ou_home: &Path) -> Catalogo {
    let pasta = pasta_grok(exe_ou_home);
    let conectado = logado(&pasta);
    let (plano, versao_settings, modelo_settings) = ler_settings(&pasta.join("settings_cache.json"));
    if let Some(mut cat) = ler_cache_modelos(&pasta.join("models_cache.json")) {
        cat.logado = conectado;
        if cat.plano.is_empty() {
            cat.plano = plano;
        }
        if cat.versao.is_empty() {
            cat.versao = versao_settings;
        }
        if let Some(id) = modelo_settings {
            if cat.modelos.iter().any(|m| m.id == id) {
                cat.padrao = Some(id.clone());
                if let Some(m) = cat.modelos.iter().find(|m| m.id == id) {
                    cat.esforco_padrao = m.esforco_padrao.clone();
                }
            }
        }
        cat.fonte = fonte_conta(conectado, &cat.plano);
        return cat;
    }
    Catalogo {
        modelos: vec![modelo_reserva()],
        padrao: Some("grok-4.7".into()),
        esforco_padrao: Some("low".into()),
        fonte: if conectado { fonte_conta(true, &plano) } else { "reserva".into() },
        plano,
        logado: conectado,
        versao: versao_settings,
    }
}

fn fonte_conta(conectado: bool, plano: &str) -> String {
    let base = if conectado { "conta conectada" } else { "instalado, sem login" };
    if plano.is_empty() { base.into() } else { format!("{base} · {plano}") }
}

fn modelo_reserva() -> Modelo {
    Modelo {
        id: "grok-4.7".into(),
        nome: "Grok 4.7".into(),
        esforcos: ESFORCOS_RESERVA.iter().map(|s| (*s).to_string()).collect(),
        esforco_padrao: Some("low".into()),
    }
}

/// `settings_cache.json`: o `payload` é uma string JSON. Devolve plano, versão e modelo padrão.
fn ler_settings(path: &Path) -> (String, String, Option<String>) {
    let Ok(raw) = fs::read_to_string(path) else { return (String::new(), String::new(), None) };
    let Ok(root) = serde_json::from_str::<Value>(&raw) else { return (String::new(), String::new(), None) };
    let payload = match root.get("payload") {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).unwrap_or(Value::Null),
        Some(v) => v.clone(),
        None => root,
    };
    let settings = payload.get("settings").cloned().unwrap_or(Value::Null);
    let plano = settings.get("subscription_tier_display").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let versao = payload.get("grok_version").and_then(Value::as_str).unwrap_or("").to_string();
    let modelo = settings.get("default_model").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    (plano, versao, modelo)
}

/// Cache que o `grok models` grava. Ignora chaves de API.
pub fn ler_cache_modelos(path: &Path) -> Option<Catalogo> {
    let raw = fs::read_to_string(path).ok()?;
    parse_cache_modelos(&raw)
}

pub fn parse_cache_modelos(raw: &str) -> Option<Catalogo> {
    let root: Value = serde_json::from_str(raw).ok()?;
    let map = root.get("models")?.as_object()?;
    if map.is_empty() {
        return None;
    }
    let mut modelos = Vec::new();
    for (id, entry) in map {
        let info = entry.get("info").unwrap_or(entry);
        if info.get("hidden").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let nome = info.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(id);
        let (esforcos, padrao) = esforcos_de(info);
        modelos.push(Modelo {
            id: id.clone(),
            nome: nome.to_string(),
            esforcos,
            esforco_padrao: padrao,
        });
    }
    if modelos.is_empty() {
        return None;
    }
    modelos.sort_by(|a, b| a.id.cmp(&b.id));
    let versao = root.get("grok_version").and_then(Value::as_str).unwrap_or("").to_string();
    let mut cat = Catalogo {
        modelos,
        padrao: None,
        esforco_padrao: None,
        fonte: String::new(),
        plano: String::new(),
        logado: false,
        versao,
    };
    // O default marcado em reasoning_efforts do primeiro modelo nomeado grok-4.7, senão o primeiro.
    if let Some(pref) = cat.modelos.iter().find(|m| m.id == "grok-4.7").or(cat.modelos.first()) {
        cat.padrao = Some(pref.id.clone());
        cat.esforco_padrao = pref.esforco_padrao.clone();
    }
    Some(cat)
}

fn esforcos_de(info: &Value) -> (Vec<String>, Option<String>) {
    let Some(list) = info.get("reasoning_efforts").and_then(Value::as_array) else {
        let unico = info.get("reasoning_effort").and_then(Value::as_str).map(str::to_string);
        return (unico.clone().into_iter().collect(), unico);
    };
    let mut ids = Vec::new();
    let mut padrao = None;
    for item in list {
        let id = item.get("value").or_else(|| item.get("id")).and_then(Value::as_str).unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        if item.get("default").and_then(Value::as_bool) == Some(true) {
            padrao = Some(id.to_string());
        }
        ids.push(id.to_string());
    }
    if ids.is_empty() {
        return (ESFORCOS_RESERVA.iter().map(|s| (*s).to_string()).collect(), Some("high".into()));
    }
    (ids, padrao.or_else(|| info.get("reasoning_effort").and_then(Value::as_str).map(str::to_string)))
}

/// Saída de `grok models`. A linha "You are logged in" confirma a sessão; não traz o plano.
pub fn parse_lista_modelos(texto: &str) -> Catalogo {
    let mut modelos = Vec::new();
    let mut padrao = None;
    let logado = texto.lines().any(|l| l.to_ascii_lowercase().contains("logged in") || l.to_ascii_lowercase().contains("conectado"));
    for line in texto.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Default model:") {
            let id = rest.trim();
            if !id.is_empty() {
                padrao = Some(id.to_string());
            }
            continue;
        }
        let id = t.strip_prefix("* ").or_else(|| t.strip_prefix("- ")).unwrap_or("");
        let id = id.trim();
        if id.is_empty() || id.contains(' ') && !id.ends_with("(default)") {
            // "Available models:" e frases não são ids.
            if !id.contains("(default)") {
                continue;
            }
        }
        let default_here = id.ends_with("(default)");
        let id = id.trim_end_matches("(default)").trim().to_string();
        if id.is_empty() || id.contains(' ') {
            continue;
        }
        if default_here {
            padrao = Some(id.clone());
        }
        let esforcos: Vec<String> = ESFORCOS_RESERVA.iter().map(|s| (*s).to_string()).collect();
        modelos.push(Modelo { id, nome: String::new(), esforcos, esforco_padrao: Some("high".into()) });
    }
    for m in &mut modelos {
        if m.nome.is_empty() {
            m.nome = nome_bonito(&m.id);
        }
    }
    if modelos.is_empty() {
        return Catalogo {
            modelos: vec![modelo_reserva()],
            padrao: Some("grok-4.7".into()),
            esforco_padrao: Some("low".into()),
            fonte: "reserva".into(),
            plano: String::new(),
            logado,
            versao: String::new(),
        };
    }
    let esforco = Some("high".into());
    Catalogo {
        padrao: padrao.clone().or_else(|| modelos.first().map(|m| m.id.clone())),
        esforco_padrao: esforco,
        fonte: if logado { "conta conectada".into() } else { "grok models".into() },
        plano: String::new(),
        logado,
        versao: String::new(),
        modelos,
    }
}

fn nome_bonito(id: &str) -> String {
    let mut out = String::new();
    for (i, part) in id.split('-').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut chars = part.chars();
        if let Some(c) = chars.next() {
            out.extend(c.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out
}

/// Soma as sessões dos últimos 30 dias. `usage.json` traz tokens; `summary.json`, mensagens e modelo.
pub fn uso(pasta_ou_home: &Path, agora: SystemTime) -> Uso {
    let pasta = pasta_grok(pasta_ou_home);
    let limite = agora.checked_sub(Duration::from_secs(30 * 24 * 60 * 60)).unwrap_or(UNIX_EPOCH);
    let sessoes = pasta.join("sessions");
    let mut uso = Uso::default();
    let mut vistos = std::collections::BTreeMap::<String, u64>::new();
    let mut ultimo: Option<(SystemTime, String)> = None;
    let Ok(nivel1) = fs::read_dir(&sessoes) else { return uso };
    for a in nivel1.flatten() {
        let Ok(nivel2) = fs::read_dir(a.path()) else { continue };
        for b in nivel2.flatten() {
            let dir = b.path();
            if !dir.is_dir() {
                continue;
            }
            let quando = momento_da_sessao(&dir);
            let recente = quando.is_some_and(|t| t >= limite);
            if let Some(t) = quando {
                let stamp = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let texto = stamp.to_string();
                if ultimo.as_ref().is_none_or(|(prev, _)| t > *prev) {
                    ultimo = Some((t, texto));
                }
            }
            if !recente {
                continue;
            }
            uso.sessoes += 1;
            if let Some(sum) = fs::read_to_string(dir.join("summary.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                uso.mensagens += sum.get("num_chat_messages").and_then(Value::as_u64).unwrap_or(0);
                if let Some(m) = sum.get("current_model_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    *vistos.entry(m.to_string()).or_default() += 1;
                }
            }
            if let Some(u) = fs::read_to_string(dir.join("usage.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                let sess = u.get("session").cloned().unwrap_or(Value::Null);
                uso.entrada += sess.get("inputTokens").and_then(Value::as_u64).unwrap_or(0);
                uso.saida += sess.get("outputTokens").and_then(Value::as_u64).unwrap_or(0);
                if let Some(map) = sess.get("modelUsage").and_then(Value::as_object) {
                    for id in map.keys() {
                        *vistos.entry(id.clone()).or_default() += 1;
                    }
                }
            }
        }
    }
    let mut pares: Vec<(String, u64)> = vistos.into_iter().collect();
    pares.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    uso.modelos = pares.into_iter().take(4).map(|(id, _)| id).collect();
    if let Some((t, _)) = ultimo {
        uso.ultimo = formatar_hora(t);
    }
    uso
}

fn momento_da_sessao(dir: &Path) -> Option<SystemTime> {
    let usage = fs::read_to_string(dir.join("usage.json")).ok();
    let summary = fs::read_to_string(dir.join("summary.json")).ok();
    let mut melhor = None;
    if let Some(raw) = usage.as_deref() {
        if let Ok(v) = serde_json::from_str::<Value>(raw) {
            melhor = v.get("updatedAt").and_then(Value::as_str).and_then(parse_tempo);
        }
    }
    if let Some(raw) = summary.as_deref() {
        if let Ok(v) = serde_json::from_str::<Value>(raw) {
            for chave in ["last_active_at", "updated_at", "created_at"] {
                if let Some(t) = v.get(chave).and_then(Value::as_str).and_then(parse_tempo) {
                    if melhor.is_none_or(|prev| t > prev) {
                        melhor = Some(t);
                    }
                }
            }
        }
    }
    melhor
}

fn formatar_hora(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dias = secs / 86_400;
    let z = dias as i64 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    let hora = (secs % 86_400) / 3600;
    let min = (secs % 3600) / 60;
    format!("{y:04}-{m:02}-{d:02} {hora:02}:{min:02}")
}

/// `2026-11-19T13:41:03.689731600Z` ou com offset `+00:00`. Sem fuso, trata como UTC.
fn parse_tempo(s: &str) -> Option<SystemTime> {
    let s = s.trim();
    // Datas válidas são ASCII; texto com acento cairia no meio de um caractere ao fatiar por byte.
    if s.len() < 19 || !s.is_ascii() {
        return None;
    }
    let ano: i64 = s[0..4].parse().ok()?;
    let mes: u32 = s[5..7].parse().ok()?;
    let dia: u32 = s[8..10].parse().ok()?;
    let hora: u32 = s[11..13].parse().ok()?;
    let min: u32 = s[14..16].parse().ok()?;
    let seg: u32 = s[17..19].parse().ok()?;
    if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) || hora > 23 || min > 59 || seg > 60 {
        return None;
    }
    let dias = dias_desde_epoch(ano, mes, dia)?;
    let total = dias * 86_400 + i64::from(hora) * 3600 + i64::from(min) * 60 + i64::from(seg);
    let mut ajuste = 0_i64;
    let resto = s[19..].trim();
    if let Some(off) = resto.find(['+', '-']).filter(|i| resto.as_bytes().get(*i).is_some()) {
        let sinal = if resto.as_bytes()[off] == b'+' { 1 } else { -1 };
        let body = &resto[off + 1..];
        let (oh, om) = if let Some((h, m)) = body.split_once(':') {
            (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?)
        } else if body.len() >= 4 {
            (body[..2].parse().ok()?, body[2..4].parse().ok()?)
        } else {
            (body.parse().unwrap_or(0), 0)
        };
        ajuste = -sinal * (oh * 3600 + om * 60);
    }
    let stamp = total + ajuste;
    if stamp < 0 {
        return None;
    }
    UNIX_EPOCH.checked_add(Duration::from_secs(stamp as u64))
}

fn dias_desde_epoch(ano: i64, mes: u32, dia: u32) -> Option<i64> {
    let a = if mes <= 2 { ano - 1 } else { ano };
    let m = if mes <= 2 { mes + 12 } else { mes };
    let dias = 365 * a + a / 4 - a / 100 + a / 400 + (153 * (m as i64 - 3) + 2) / 5 + dia as i64 - 719_469;
    Some(dias)
}

#[cfg(test)]
mod tests {
    // Bug original: um carimbo com acento ("2026-11-19T13:41:é") derrubava o app ao fatiar `s[0..4]` fora de um limite de caractere.
    #[test]
    fn carimbo_com_acento_nao_derruba_o_leitor() {
        assert!(parse_tempo("2026-11-19T13:41:03Z").is_some());
        assert!(parse_tempo("20é6-11-19T13:41:03Z").is_none());
        assert!(parse_tempo("ééééééééééé").is_none());
        assert!(parse_tempo("2026-11-19T13:41:03.5+0é").is_none());
    }

    use super::*;

    const CACHE: &str = r#"{
        "grok_version": "1.0.89",
        "models": {
            "grok-4.5": {"info": {"id": "grok-4.5", "name": "Grok 4.5", "reasoning_efforts": [
                {"value": "high", "default": true}, {"value": "low", "default": false}
            ]}},
            "grok-4.7": {"info": {"id": "grok-4.7", "name": "Grok 4.7", "reasoning_efforts": [
                {"value": "xhigh", "default": false}, {"value": "high", "default": true}, {"value": "low", "default": false}
            ]}}
        }
    }"#;

    #[test]
    fn cache_lista_os_modelos_e_o_esforco_padrao() {
        let cat = parse_cache_modelos(CACHE).unwrap();
        let ids: Vec<&str> = cat.modelos.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["grok-4.5", "grok-4.7"]);
        assert_eq!(cat.padrao.as_deref(), Some("grok-4.7"));
        let g = cat.modelos.iter().find(|m| m.id == "grok-4.7").unwrap();
        assert_eq!(g.nome, "Grok 4.7");
        assert_eq!(g.esforco_padrao.as_deref(), Some("high"));
        assert!(g.esforcos.iter().any(|e| e == "xhigh"));
    }

    #[test]
    fn lista_do_comando_models_marca_login_e_o_padrao() {
        let texto = "You are logged in with grok.com.\n\nDefault model: grok-4.7\n\nAvailable models:\n  * grok-4.7 (default)\n  - grok-4.6\n";
        let cat = parse_lista_modelos(texto);
        assert!(cat.logado);
        assert_eq!(cat.fonte, "conta conectada");
        assert_eq!(cat.padrao.as_deref(), Some("grok-4.7"));
        assert_eq!(cat.modelos.len(), 2);
        assert_eq!(cat.modelos[1].id, "grok-4.6");
    }

    #[test]
    fn sem_auth_nao_e_conta_conectada_mesmo_com_cache() {
        let dir = std::env::temp_dir().join(format!("rizoma-grok-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let pasta = dir.join(".grok");
        fs::create_dir_all(pasta.join("bin")).unwrap();
        fs::write(pasta.join("bin").join(grok_exe_name()), b"x").unwrap();
        assert!(executavel(&dir).is_some());
        fs::write(pasta.join("models_cache.json"), CACHE).unwrap();
        let settings = r#"{"payload":"{\"grok_version\":\"1.0.89\",\"settings\":{\"subscription_tier_display\":\"SuperGrok Plus\",\"default_model\":\"grok-4.5\"}}"}"#;
        fs::write(pasta.join("settings_cache.json"), settings).unwrap();
        let sem = catalogo(&dir);
        assert!(!sem.logado);
        assert!(sem.fonte.contains("sem login"));
        assert!(sem.fonte.contains("SuperGrok Plus"));
        assert_eq!(sem.padrao.as_deref(), Some("grok-4.5"));
        fs::write(pasta.join("auth.json"), b"{}").unwrap();
        let com = catalogo(&dir);
        assert!(com.logado);
        assert!(com.fonte.starts_with("conta conectada"));
        assert_eq!(com.modelos.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn uso_soma_so_os_ultimos_30_dias() {
        let dir = std::env::temp_dir().join(format!("rizoma-grok-uso-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let recente = dir.join(".grok").join("sessions").join("C%3A").join("nova");
        let antiga = dir.join(".grok").join("sessions").join("C%3A").join("velha");
        fs::create_dir_all(&recente).unwrap();
        fs::create_dir_all(&antiga).unwrap();
        fs::write(recente.join("summary.json"), r#"{"current_model_id":"grok-4.7","num_chat_messages":4,"updated_at":"2099-01-02T00:00:00Z"}"#).unwrap();
        fs::write(recente.join("usage.json"), r#"{"updatedAt":"2099-01-02T00:00:00Z","session":{"inputTokens":10,"outputTokens":3,"modelUsage":{"grok-4.7":{}}}}"#).unwrap();
        fs::write(antiga.join("summary.json"), r#"{"current_model_id":"grok-4.5","num_chat_messages":9,"updated_at":"2000-01-01T00:00:00Z"}"#).unwrap();
        let agora = parse_tempo("2099-01-15T00:00:00Z").unwrap();
        let u = uso(&dir, agora);
        assert_eq!(u.sessoes, 1);
        assert_eq!(u.mensagens, 4);
        assert_eq!((u.entrada, u.saida), (10, 3));
        assert_eq!(u.modelos, ["grok-4.7"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
