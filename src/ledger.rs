//! Histórico de uso consolidado: lê as transcrições do Claude Code (de todas as contas) e do Codex deste computador,
//! guarda o progresso de cada arquivo e agrega por dia, máquina, conta, provedor, modelo e entrada (headless `sdk-cli`,
//! TUI `cli`, Desktop…). Cada máquina grava o seu resumo numa pasta; apontando várias máquinas para a mesma pasta
//! sincronizada (ex.: Google Drive), a matriz junta todas.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code):
//! - `apps/server/src/provider/Drivers/claudeUsage.ts`: registros `assistant` com `message.usage`, chave
//!   `message.id:requestId` repetida por bloco (conta uma vez, pelo maior valor de cada canal), modelo `<synthetic>`
//!   ignorado e chamadas de conselheiro em `usage.iterations`;
//! - `apps/server/src/provider/Drivers/codexUsage.ts`: `session_meta`, `turn_context` (modelo), `token_usage_record`
//!   (autoritativo) e `token_count` (`last_token_usage`, com o total acumulado para descartar repetições); a entrada do
//!   Codex já inclui o cache;
//! - `apps/server/src/usage/usageScanCache.ts`: varredura incremental por arquivo;
//! - `apps/server/src/usage/usagePricing.ts`: preços do LiteLLM, cache lido e gravado com taxa própria;
//! - a separação por entrada vem de futin/claude-agents-dashboard#143.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

/// Dias guardados no resumo (o padrão do t3code é 92).
pub const RETENTION_DAYS: i64 = 92;
pub const PRICES_URL: &str = "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    #[serde(default)]
    pub uncached: u64,
    #[serde(default)]
    pub cache_read: u64,
    #[serde(default)]
    pub cache_write: u64,
    #[serde(default)]
    pub output: u64,
    /// Raciocínio (já dentro de `output` no Codex; o Claude não separa).
    #[serde(default)]
    pub reasoning: u64,
    #[serde(default)]
    pub requests: u64,
    /// Custo informado pelo próprio harness, quando há.
    #[serde(default)]
    pub reported_usd: f64,
}

impl Tokens {
    pub fn add(&mut self, other: &Tokens) {
        self.uncached += other.uncached;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
        self.output += other.output;
        self.reasoning += other.reasoning;
        self.requests += other.requests;
        self.reported_usd += other.reported_usd;
    }
    pub fn input(&self) -> u64 {
        self.uncached + self.cache_read + self.cache_write
    }
    pub fn total(&self) -> u64 {
        self.input() + self.output
    }
    /// Fração da entrada que veio do cache.
    pub fn cache_hit(&self) -> f64 {
        let input = self.input();
        if input == 0 { 0.0 } else { self.cache_read as f64 / input as f64 }
    }
    /// O maior valor de cada canal (blocos repetidos do mesmo pedido do Claude).
    fn max_with(&self, other: &Tokens) -> Tokens {
        Tokens {
            uncached: self.uncached.max(other.uncached),
            cache_read: self.cache_read.max(other.cache_read),
            cache_write: self.cache_write.max(other.cache_write),
            output: self.output.max(other.output),
            reasoning: self.reasoning.max(other.reasoning),
            requests: self.requests.max(other.requests),
            reported_usd: self.reported_usd.max(other.reported_usd),
        }
    }
    fn minus(&self, other: &Tokens) -> Tokens {
        Tokens {
            uncached: self.uncached.saturating_sub(other.uncached),
            cache_read: self.cache_read.saturating_sub(other.cache_read),
            cache_write: self.cache_write.saturating_sub(other.cache_write),
            output: self.output.saturating_sub(other.output),
            reasoning: self.reasoning.saturating_sub(other.reasoning),
            requests: self.requests.saturating_sub(other.requests),
            reported_usd: (self.reported_usd - other.reported_usd).max(0.0),
        }
    }
}

/// Uma linha do resumo: um dia de uma combinação.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub day: String,
    #[serde(default)]
    pub host: String,
    pub account: String,
    pub provider: String,
    pub model: String,
    /// `sdk-cli` (headless, o caminho do Rizoma), `cli` (TUI), `claude-desktop`, `texto` (títulos e commits)…
    #[serde(default)]
    pub surface: String,
    pub tokens: Tokens,
}

// ---------------------------------------------------------------------------------------------------------------------
// Datas
// ---------------------------------------------------------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `2026-11-18T13:14:04.040Z` (ou com `+hh:mm`) em milissegundos Unix.
pub fn parse_rfc3339(text: &str) -> Option<i64> {
    let t = text.trim();
    let (date, rest) = t.split_once('T').or_else(|| t.split_once(' '))?;
    let mut d = date.split('-');
    let (y, m, day) = (d.next()?.parse::<i64>().ok()?, d.next()?.parse::<i64>().ok()?, d.next()?.parse::<i64>().ok()?);
    let (clock, offset_secs) = if let Some(c) = rest.strip_suffix('Z') {
        (c, 0)
    } else if let Some(pos) = rest.rfind(['+', '-']).filter(|p| *p >= 8) {
        let (c, off) = rest.split_at(pos);
        let sign = if off.starts_with('-') { -1 } else { 1 };
        let mut parts = off[1..].split(':');
        let hh: i64 = parts.next()?.parse().ok()?;
        let mm: i64 = parts.next().unwrap_or("0").parse().ok()?;
        (c, sign * (hh * 3600 + mm * 60))
    } else {
        (rest, 0)
    };
    let mut c = clock.split(':');
    let hh: i64 = c.next()?.parse().ok()?;
    let mi: i64 = c.next()?.parse().ok()?;
    let sec_text = c.next().unwrap_or("0");
    let (s, frac) = sec_text.split_once('.').unwrap_or((sec_text, ""));
    let s: i64 = s.parse().ok()?;
    let ms: i64 = frac.chars().take(3).collect::<String>().parse::<i64>().map(|v| v * 10_i64.pow(3 - frac.len().min(3) as u32)).unwrap_or(0);
    let days = days_from_civil(y, m, day);
    Some(((days * 86_400 + hh * 3600 + mi * 60 + s - offset_secs) * 1000) + ms)
}

/// O dia local (`aaaa-mm-dd`) de um instante, com o fuso em segundos.
pub fn local_day(ms: i64, offset_secs: i64) -> String {
    let secs = ms.div_euclid(1000) + offset_secs;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// O fuso deste computador, em segundos (o relógio local menos o UTC).
pub fn local_offset_secs() -> i64 {
    let stamp = crate::local::now_stamp();
    let utc = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    parse_rfc3339(&stamp).map(|local_as_utc| ((local_as_utc / 1000 - utc) as f64 / 60.0).round() as i64 * 60).unwrap_or(0)
}

pub fn day_minus(day: &str, days: i64) -> String {
    parse_rfc3339(&format!("{day}T00:00:00Z")).map(|ms| local_day(ms - days * 86_400_000, 0)).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------------------------------
// Leitura das transcrições
// ---------------------------------------------------------------------------------------------------------------------

fn n(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).unwrap_or(0)
}

/// Um pedido ao modelo lido de uma linha.
#[derive(Clone, Debug, PartialEq)]
pub struct Rec {
    pub key: Option<String>,
    pub ms: i64,
    pub model: String,
    pub surface: String,
    pub tokens: Tokens,
}

/// Uma linha da transcrição do Claude Code. Linhas sem `"usage"` nem são decodificadas.
pub fn parse_claude_line(line: &str) -> Vec<Rec> {
    if !line.contains("\"usage\"") || !line.contains("\"assistant\"") {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    if v["type"] != "assistant" {
        return Vec::new();
    }
    let message = &v["message"];
    let usage = &message["usage"];
    if !usage.is_object() {
        return Vec::new();
    }
    let Some(ms) = v["timestamp"].as_str().and_then(parse_rfc3339) else { return Vec::new() };
    let model = message["model"].as_str().unwrap_or_default();
    if model.is_empty() || model == "<synthetic>" {
        return Vec::new();
    }
    let key = match (message["id"].as_str(), v["requestId"].as_str()) {
        (None, None) => None,
        (a, b) => Some(format!("{}:{}", a.unwrap_or_default(), b.unwrap_or_default())),
    };
    let surface = v["entrypoint"].as_str().unwrap_or("desconhecida").to_owned();
    let tokens = |u: &Value| Tokens {
        uncached: n(&u["input_tokens"]),
        cache_read: n(&u["cache_read_input_tokens"]),
        cache_write: n(&u["cache_creation_input_tokens"]),
        output: n(&u["output_tokens"]),
        reasoning: 0,
        requests: 1,
        reported_usd: v["costUSD"].as_f64().unwrap_or(0.0),
    };
    let mut out = vec![Rec { key: key.clone(), ms, model: model.to_owned(), surface: surface.clone(), tokens: tokens(usage) }];
    if let Some(iterations) = usage["iterations"].as_array() {
        for (i, it) in iterations.iter().enumerate() {
            if it["type"] != "advisor_message" {
                continue;
            }
            let advisor = it["model"].as_str().unwrap_or_default();
            if advisor.is_empty() || advisor == "<synthetic>" {
                continue;
            }
            let mut t = tokens(it);
            t.reported_usd = 0.0;
            out.push(Rec { key: key.as_ref().map(|k| format!("{k}:advisor:{i}")), ms, model: advisor.to_owned(), surface: surface.clone(), tokens: t });
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CodexState {
    pub model: String,
    pub saw_meta: bool,
    pub source: String,
    pub last_cumulative: Option<[u64; 5]>,
    pub last_signature: Option<[u64; 5]>,
    pub ledger_active: bool,
}

fn codex_usage(v: &Value) -> Option<[u64; 5]> {
    let input = v["input_tokens"].as_u64()?;
    let output = v["output_tokens"].as_u64()?;
    let cached = n(&v["cached_input_tokens"]);
    let write = n(&v["cache_write_input_tokens"]);
    let reasoning = n(&v["reasoning_output_tokens"]);
    (cached + write <= input && reasoning <= output).then_some([input, cached, write, output, reasoning])
}

fn codex_tokens(u: [u64; 5]) -> Tokens {
    Tokens { uncached: u[0] - u[1] - u[2], cache_read: u[1], cache_write: u[2], output: u[3], reasoning: u[4], requests: 1, reported_usd: 0.0 }
}

/// Uma linha do rollout do Codex (`~/.codex/sessions`).
pub fn parse_codex_line(line: &str, state: &mut CodexState) -> Vec<Rec> {
    let interesting = ["\"token_count\"", "\"token_usage_record\"", "\"turn_context\"", "\"session_meta\""];
    if !interesting.iter().any(|m| line.contains(m)) {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    let payload = &v["payload"];
    let ms = v["timestamp"].as_str().and_then(parse_rfc3339);
    match v["type"].as_str() {
        Some("session_meta") => {
            if !state.saw_meta {
                state.saw_meta = true;
                state.source = payload["originator"].as_str().or(payload["source"].as_str()).unwrap_or("codex").to_owned();
            }
            return Vec::new();
        }
        Some("turn_context") => {
            state.ledger_active = false;
            if let Some(model) = payload["model"].as_str() {
                state.model = model.to_owned();
            }
            return Vec::new();
        }
        Some("token_usage_record") => {
            let (Some(ms), Some(u)) = (ms, codex_usage(&payload["usage"])) else { return Vec::new() };
            if state.model.is_empty() {
                return Vec::new();
            }
            state.ledger_active = true;
            let prev = state.last_cumulative.unwrap_or_default();
            state.last_cumulative = Some([prev[0] + u[0], prev[1] + u[1], prev[2] + u[2], prev[3] + u[3], prev[4] + u[4]]);
            let key = payload["response_id"].as_str().map(|id| format!("codex:{id}"));
            return vec![Rec { key, ms, model: state.model.clone(), surface: state.source.clone(), tokens: codex_tokens(u) }];
        }
        _ => {}
    }
    if payload["type"] != "token_count" {
        return Vec::new();
    }
    let info = &payload["info"];
    let (Some(ms), false) = (ms, state.model.is_empty()) else { return Vec::new() };
    let cumulative = codex_usage(&info["total_token_usage"]);
    if state.ledger_active {
        if cumulative.is_some() {
            state.last_cumulative = cumulative;
        }
        return Vec::new();
    }
    let Some(last) = codex_usage(&info["last_token_usage"]) else { return Vec::new() };
    if last[0] + last[3] == 0 {
        state.last_signature = None;
        return Vec::new();
    }
    if let Some(c) = cumulative {
        // O mesmo total acumulado repetido: é a mesma contagem reenviada.
        if state.last_cumulative == Some(c) {
            return Vec::new();
        }
        state.last_cumulative = Some(c);
    } else if state.last_signature == Some(last) {
        return Vec::new();
    }
    state.last_signature = Some(last);
    vec![Rec { key: None, ms, model: state.model.clone(), surface: state.source.clone(), tokens: codex_tokens(last) }]
}

// ---------------------------------------------------------------------------------------------------------------------
// Varredura incremental
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Claude,
    Codex,
}

/// Uma pasta de histórico: `<config>/projects` do Claude de uma conta, ou `<CODEX_HOME>/sessions`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub kind: Kind,
    pub account: String,
    pub dir: PathBuf,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct FileState {
    len: u64,
    offset: u64,
    account: String,
    provider: String,
    #[serde(default)]
    recent: VecDeque<(String, Tokens)>,
    #[serde(default)]
    codex: CodexState,
    /// `dia|modelo|entrada` -> tokens.
    buckets: BTreeMap<String, Tokens>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Cache {
    files: HashMap<String, FileState>,
}

const RECENT_KEYS: usize = 64;

impl FileState {
    fn record(&mut self, rec: Rec, offset_secs: i64) {
        let delta = match &rec.key {
            Some(key) => {
                if let Some(pos) = self.recent.iter().position(|(k, _)| k == key) {
                    let (_, seen) = &self.recent[pos];
                    let merged = seen.max_with(&rec.tokens);
                    let delta = merged.minus(seen);
                    self.recent[pos].1 = merged;
                    delta
                } else {
                    self.recent.push_back((key.clone(), rec.tokens.clone()));
                    if self.recent.len() > RECENT_KEYS {
                        self.recent.pop_front();
                    }
                    rec.tokens.clone()
                }
            }
            None => rec.tokens.clone(),
        };
        if delta.total() == 0 && delta.requests == 0 {
            return;
        }
        let key = format!("{}|{}|{}", local_day(rec.ms, offset_secs), rec.model, rec.surface);
        self.buckets.entry(key).or_default().add(&delta);
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(t) if t.is_dir() => walk(&path, out),
            Ok(t) if t.is_file() && path.extension().is_some_and(|e| e == "jsonl") => out.push(path),
            _ => {}
        }
    }
}

/// Lê o que cresceu em cada arquivo desde a última vez. Devolve quantos bytes leu.
pub fn scan(cache: &mut Cache, sources: &[Source], offset_secs: i64, progress: &mut dyn FnMut(usize, usize)) -> u64 {
    let mut seen_dirs = std::collections::HashSet::new();
    let mut files = Vec::new();
    for source in sources {
        let canon = source.dir.canonicalize().unwrap_or_else(|_| source.dir.clone());
        if !seen_dirs.insert(canon) {
            continue; // contas que dividem a mesma pasta contam uma vez
        }
        let mut list = Vec::new();
        walk(&source.dir, &mut list);
        files.extend(list.into_iter().map(|p| (source.clone(), p)));
    }
    let present: std::collections::HashSet<String> = files.iter().map(|(_, p)| p.to_string_lossy().into_owned()).collect();
    // Arquivo apagado: o resumo dele fica (o Claude apaga as transcrições depois de 30 dias; o t3code também guarda).
    let _ = &present;
    let total = files.len();
    let mut read = 0;
    let debug = std::env::var_os("RIZOMA_DEBUG_USO").is_some();
    let clock = std::time::Instant::now();
    for (i, (source, path)) in files.into_iter().enumerate() {
        progress(i, total);
        if debug {
            eprintln!("{:>8.1}s {i}/{total} {}", clock.elapsed().as_secs_f64(), path.display());
        }
        let key = path.to_string_lossy().into_owned();
        let Ok(meta) = fs::metadata(&path) else { continue };
        let len = meta.len();
        let state = cache.files.entry(key).or_insert_with(|| FileState {
            account: source.account.clone(),
            provider: match source.kind { Kind::Claude => "claude".into(), Kind::Codex => "codex".into() },
            ..Default::default()
        });
        if len < state.offset {
            // Arquivo reescrito: começa de novo.
            *state = FileState { account: state.account.clone(), provider: state.provider.clone(), ..Default::default() };
        }
        if len == state.offset {
            continue;
        }
        let Ok(mut file) = fs::File::open(&path) else { continue };
        if file.seek(SeekFrom::Start(state.offset)).is_err() {
            continue;
        }
        let mut reader = BufReader::with_capacity(1 << 20, file.by_ref());
        let mut raw = Vec::new();
        let mut consumed = state.offset;
        loop {
            raw.clear();
            match reader.read_until(b'\n', &mut raw) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    if raw.last() != Some(&b'\n') {
                        break; // linha ainda sendo escrita: lê na próxima
                    }
                    consumed += count as u64;
                    let line = String::from_utf8_lossy(&raw);
                    let recs = match source.kind {
                        Kind::Claude => parse_claude_line(&line),
                        Kind::Codex => parse_codex_line(&line, &mut state.codex),
                    };
                    for rec in recs {
                        state.record(rec, offset_secs);
                    }
                }
            }
        }
        read += consumed - state.offset;
        state.offset = consumed;
        state.len = len;
    }
    progress(total, total);
    read
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default()
}

/// As pastas de histórico: o `projects` de cada conta do Claude e o `sessions` do Codex.
pub fn sources_for(accounts: &[crate::contas::Account]) -> Vec<Source> {
    let mut out = Vec::new();
    for account in accounts {
        let base = if account.is_default() {
            std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home().join(".claude"))
        } else {
            PathBuf::from(&account.dir)
        };
        out.push(Source { kind: Kind::Claude, account: account.id.clone(), dir: base.join("projects") });
    }
    let codex = std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".codex"));
    out.push(Source { kind: Kind::Codex, account: "codex".into(), dir: codex.join("sessions") });
    out
}

/// Atualiza o resumo desta máquina: varre, grava o cache e o `uso-<máquina>.json` na pasta escolhida. Devolve todas
/// as linhas (de todas as máquinas da pasta) e os bytes lidos.
pub fn refresh(data_dir: &Path, share_dir: &Path, accounts: &[crate::contas::Account], progress: &mut dyn FnMut(usize, usize)) -> Result<(Vec<Row>, u64), String> {
    let cache_path = data_dir.join("uso-cache.json");
    let mut cache = load_cache(&cache_path);
    let offset = local_offset_secs();
    let read = scan(&mut cache, &sources_for(accounts), offset, progress);
    if read > 0 || !cache_path.exists() {
        save_json(&cache_path, &cache)?;
    }
    let mut names: HashMap<String, String> = accounts.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
    names.insert("codex".into(), "Codex".into());
    let today = local_day(crate::threads::now_ms() as i64, offset);
    let since = day_minus(&today, RETENTION_DAYS);
    let host = host_name();
    let mut mine = rows(&cache, &host, &names, &since);
    for mut extra in load_extra(&data_dir.join("uso-texto.jsonl")) {
        if extra.day >= since {
            extra.host = host.clone();
            mine.push(extra);
        }
    }
    save_json(&share_dir.join(format!("uso-{host}.json")), &mine)?;
    let mut all = load_hosts(share_dir);
    if !all.iter().any(|r| r.host == host) {
        all.extend(mine);
    }
    Ok((all, read))
}

fn share_cache() -> &'static Mutex<HashMap<PathBuf, PathBuf>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, PathBuf>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn read_share_dir(data_dir: &Path) -> PathBuf {
    fs::read_to_string(data_dir.join("uso-pasta.txt"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("uso"))
}

/// A pasta dos resumos por máquina: a escrita em `uso-pasta.txt` (ex.: uma pasta do Google Drive, para juntar
/// várias máquinas) ou `uso` dentro da pasta do Rizoma. O arquivo é lido uma vez e fica em memória; a tela de
/// Uso chama isto a cada quadro. Só `set_share_dir` (a pessoa trocou a pasta) lê de novo.
pub fn share_dir(data_dir: &Path) -> PathBuf {
    let key = data_dir.to_path_buf();
    if let Ok(cache) = share_cache().lock()
        && let Some(hit) = cache.get(&key)
    {
        return hit.clone();
    }
    let value = read_share_dir(data_dir);
    if let Ok(mut cache) = share_cache().lock() {
        cache.insert(key, value.clone());
    }
    value
}

// Chamada só por `history_ui` (desktop/extras), hoje fora do fluxo; fica porque `share_dir` depende dela para reler a pasta.
#[cfg_attr(not(test), allow(dead_code))]
pub fn set_share_dir(data_dir: &Path, dir: &str) -> Result<(), String> {
    let dir = dir.trim();
    fs::write(data_dir.join("uso-pasta.txt"), dir).map_err(|e| e.to_string())?;
    if let Ok(mut cache) = share_cache().lock() {
        cache.insert(data_dir.to_path_buf(), read_share_dir(data_dir));
    }
    Ok(())
}

/// Preços do LiteLLM guardados em `precos-litellm.json`; baixa de novo (com o `curl` do Windows) quando têm mais de um
/// dia. Sem rede, usa o arquivo antigo; sem arquivo, os modelos aparecem sem preço.
pub fn prices(data_dir: &Path) -> Prices {
    let path = data_dir.join("precos-litellm.json");
    let stale = fs::metadata(&path).and_then(|m| m.modified()).map(|t| t.elapsed().map(|e| e.as_secs() > 86_400).unwrap_or(true)).unwrap_or(true);
    if stale {
        let staging = path.with_extension("baixando");
        let mut cmd = std::process::Command::new("curl");
        cmd.args(["-sfL", "--max-time", "20", "-o"]).arg(&staging).arg(PRICES_URL);
        cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if crate::local::hidden(&mut cmd).status().is_ok_and(|s| s.success())
            && fs::read_to_string(&staging).is_ok_and(|raw| !Prices::from_litellm(&raw).is_empty())
        {
            let _ = fs::rename(&staging, &path);
        } else {
            let _ = fs::remove_file(&staging);
        }
    }
    fs::read_to_string(&path).map(|raw| Prices::from_litellm(&raw)).unwrap_or_default()
}

/// Os dias deste computador, prontos para o resumo da máquina.
pub fn rows(cache: &Cache, host: &str, account_names: &HashMap<String, String>, since_day: &str) -> Vec<Row> {
    let mut merged: BTreeMap<(String, String, String, String, String), Tokens> = BTreeMap::new();
    for state in cache.files.values() {
        for (key, tokens) in &state.buckets {
            let mut parts = key.splitn(3, '|');
            let (Some(day), Some(model), Some(surface)) = (parts.next(), parts.next(), parts.next()) else { continue };
            if day < since_day {
                continue;
            }
            let account = account_names.get(&state.account).cloned().unwrap_or_else(|| state.account.clone());
            merged
                .entry((day.to_owned(), account, state.provider.clone(), model.to_owned(), surface.to_owned()))
                .or_default()
                .add(tokens);
        }
    }
    merged
        .into_iter()
        .map(|((day, account, provider, model, surface), tokens)| Row { day, host: host.to_owned(), account, provider, model, surface, tokens })
        .collect()
}

pub fn load_cache(path: &Path) -> Cache {
    fs::read_to_string(path).ok().and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default()
}

pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    crate::contratos::escrita_atomica::escrever_atomico(path, &bytes).map_err(|e| e.to_string())
}

pub fn host_name() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "este-computador".into())
}

/// Lê os resumos de todas as máquinas na pasta (um `uso-<máquina>.json` por máquina).
pub fn load_hosts(dir: &Path) -> Vec<Row> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else { return out };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("uso-") && name.ends_with(".json")) {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(entry.path())
            && let Ok(list) = serde_json::from_str::<Vec<Row>>(&raw)
        {
            out.extend(list);
        }
    }
    out
}

/// Gasto antigo fora das transcrições (títulos e commits que o Rizoma gerava com o Haiku antes de virarem código).
/// Só leitura: nada novo é gravado aqui.
pub fn load_extra(path: &Path) -> Vec<Row> {
    fs::read_to_string(path)
        .map(|raw| raw.lines().filter_map(|l| serde_json::from_str::<Row>(l).ok()).collect())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------------------------------
// Preços
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rate {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Prices {
    rates: HashMap<String, Rate>,
}

impl Prices {
    /// Lê o JSON do LiteLLM (o mesmo que o t3code usa). Taxas de cache ausentes caem na de entrada.
    pub fn from_litellm(raw: &str) -> Self {
        let mut rates = HashMap::new();
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) {
            for (name, entry) in map {
                let (Some(input), Some(output)) = (entry["input_cost_per_token"].as_f64(), entry["output_cost_per_token"].as_f64()) else { continue };
                let rate = Rate {
                    input,
                    output,
                    cache_read: entry["cache_read_input_token_cost"].as_f64().unwrap_or(input),
                    cache_write: entry["cache_creation_input_token_cost"].as_f64().unwrap_or(input),
                };
                let short = name.rsplit('/').next().unwrap_or(&name).to_owned();
                rates.entry(short).or_insert(rate);
                rates.insert(name, rate);
            }
        }
        Self { rates }
    }

    pub fn is_empty(&self) -> bool {
        self.rates.is_empty()
    }

    /// Preço personalizado (US$ por milhão de tokens, como o T3 Code) que vale sobre a tabela; o cache cai na entrada.
    pub fn set_custom(&mut self, model: &str, input_per_million: f64, output_per_million: f64) {
        let (input, output) = (input_per_million / 1e6, output_per_million / 1e6);
        self.rates.insert(model.trim().to_owned(), Rate { input, output, cache_read: input, cache_write: input });
    }

    /// O preço do modelo: nome exato, sem o sufixo de data, ou com `.` no lugar de `-` na versão.
    pub fn rate(&self, model: &str) -> Option<Rate> {
        let model = model.trim();
        if let Some(r) = self.rates.get(model) {
            return Some(*r);
        }
        let without_date = model.rsplit_once('-').filter(|(_, d)| d.len() == 8 && d.chars().all(|c| c.is_ascii_digit())).map(|(m, _)| m);
        if let Some(r) = without_date.and_then(|m| self.rates.get(m)) {
            return Some(*r);
        }
        None
    }

    /// Custo equivalente de API. `None` quando o modelo não tem preço conhecido.
    pub fn cost(&self, model: &str, t: &Tokens) -> Option<f64> {
        let r = self.rate(model)?;
        Some(t.uncached as f64 * r.input + t.cache_read as f64 * r.cache_read + t.cache_write as f64 * r.cache_write + t.output as f64 * r.output)
    }

    /// Quanto o cache poupou: o que a leitura custaria como entrada comum menos o que custou.
    pub fn cache_savings(&self, model: &str, t: &Tokens) -> Option<f64> {
        let r = self.rate(model)?;
        Some(t.cache_read as f64 * (r.input - r.cache_read))
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Matriz
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Matrix {
    /// Linhas: modelos, do maior gasto para o menor.
    pub models: Vec<String>,
    /// Colunas: contas (`provedor · conta`).
    pub accounts: Vec<String>,
    pub hosts: Vec<String>,
    pub cells: HashMap<(String, String), Tokens>,
    pub by_model: HashMap<String, Tokens>,
    pub by_account: HashMap<String, Tokens>,
    pub by_surface: BTreeMap<String, Tokens>,
    pub by_day: BTreeMap<String, Tokens>,
    pub by_model_day: HashMap<String, BTreeMap<String, Tokens>>,
    pub total: Tokens,
    /// Custo equivalente de API (modelos com preço conhecido) por entrada, conta e dia.
    pub surface_cost: BTreeMap<String, f64>,
    pub account_cost: HashMap<String, f64>,
    pub day_cost: BTreeMap<String, f64>,
}

pub fn account_column(row: &Row) -> String {
    let provider = match row.provider.as_str() {
        "claude" => "Claude",
        "codex" => "Codex",
        other => other,
    };
    format!("{provider} · {}", row.account)
}

/// Agrega a partir de `since_day` (inclusive). `host` vazio = todas as máquinas.
pub fn matrix(rows: &[Row], since_day: &str, host: &str, prices: &Prices) -> Matrix {
    let mut m = Matrix::default();
    let mut hosts = std::collections::BTreeSet::new();
    for row in rows {
        hosts.insert(row.host.clone());
        if row.day.as_str() < since_day || (!host.is_empty() && row.host != host) {
            continue;
        }
        let column = account_column(row);
        let cost = prices.cost(&row.model, &row.tokens).unwrap_or(0.0);
        *m.surface_cost.entry(surface_label(&row.surface).to_owned()).or_default() += cost;
        *m.account_cost.entry(column.clone()).or_default() += cost;
        *m.day_cost.entry(row.day.clone()).or_default() += cost;
        m.cells.entry((row.model.clone(), column.clone())).or_default().add(&row.tokens);
        m.by_model.entry(row.model.clone()).or_default().add(&row.tokens);
        m.by_account.entry(column).or_default().add(&row.tokens);
        m.by_surface.entry(surface_label(&row.surface).to_owned()).or_default().add(&row.tokens);
        m.by_day.entry(row.day.clone()).or_default().add(&row.tokens);
        m.by_model_day.entry(row.model.clone()).or_default().entry(row.day.clone()).or_default().add(&row.tokens);
        m.total.add(&row.tokens);
    }
    let weight = |model: &str, t: &Tokens| prices.cost(model, t).unwrap_or(0.0) * 1e6 + t.total() as f64 * 1e-6;
    let mut models: Vec<_> = m.by_model.iter().map(|(k, t)| (k.clone(), weight(k, t))).collect();
    models.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    m.models = models.into_iter().map(|(k, _)| k).collect();
    let mut accounts: Vec<_> = m.by_account.iter().map(|(k, t)| (k.clone(), t.total())).collect();
    accounts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    m.accounts = accounts.into_iter().map(|(k, _)| k).collect();
    m.hosts = hosts.into_iter().collect();
    m
}

/// Custo total da matriz com os preços; modelos sem preço ficam de fora e são contados.
pub fn matrix_cost(m: &Matrix, prices: &Prices) -> (f64, Vec<String>) {
    let mut total = 0.0;
    let mut unpriced = Vec::new();
    for (model, t) in &m.by_model {
        match prices.cost(model, t) {
            Some(c) => total += c,
            None => unpriced.push(model.clone()),
        }
    }
    unpriced.sort();
    (total, unpriced)
}

pub fn surface_label(surface: &str) -> &str {
    match surface {
        "sdk-cli" | "sdk-ts" | "sdk-py" => "Headless (claude -p / SDK)",
        "cli" => "Interativo (TUI)",
        "claude-desktop" => "Interativo (Desktop)",
        "claude-vscode" | "vscode" => "Interativo (VS Code)",
        "texto" => "Títulos e commits do Rizoma",
        "codex_exec" | "codex_cli_rs" | "codex" | "exec" => "Codex CLI",
        other if other.starts_with("codex") => "Codex CLI",
        "desconhecida" => "Sem entrada registrada",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datas_rfc3339_e_dia_local() {
        let ms = parse_rfc3339("2026-11-18T02:30:00.500Z").unwrap();
        assert_eq!(local_day(ms, 0), "2026-11-18");
        assert_eq!(local_day(ms, -3 * 3600), "2026-11-17", "em Brasília ainda é dia 17");
        assert_eq!(parse_rfc3339("2026-11-18T00:00:00-03:00").unwrap(), parse_rfc3339("2026-11-18T03:00:00Z").unwrap());
        assert_eq!(day_minus("2026-03-01", 1), "2026-02-28");
        assert_eq!(ms % 1000, 500);
    }

    fn claude_line(id: &str, req: &str, out: u64, entry: &str) -> String {
        format!(r#"{{"type":"assistant","timestamp":"2026-11-18T12:00:00Z","requestId":"{req}","entrypoint":"{entry}","message":{{"id":"{id}","model":"claude-sonnet-5-5","usage":{{"input_tokens":10,"cache_read_input_tokens":1000,"cache_creation_input_tokens":200,"output_tokens":{out}}}}}}}"#)
    }

    #[test]
    fn claude_conta_cada_pedido_uma_vez_pelo_maior_valor() {
        let mut state = FileState::default();
        // Mesmo pedido repetido por bloco, com a saída crescendo: conta uma vez, com a saída final.
        for line in [claude_line("m1", "r1", 5, "sdk-cli"), claude_line("m1", "r1", 40, "sdk-cli"), claude_line("m2", "r2", 7, "cli")] {
            for rec in parse_claude_line(&line) {
                state.record(rec, 0);
            }
        }
        let headless = &state.buckets["2026-11-18|claude-sonnet-5-5|sdk-cli"];
        assert_eq!((headless.output, headless.cache_read, headless.requests), (40, 1000, 1));
        let tui = &state.buckets["2026-11-18|claude-sonnet-5-5|cli"];
        assert_eq!(tui.output, 7);
        assert!(parse_claude_line(r#"{"type":"user","message":{"content":"usage"}}"#).is_empty());
        assert!(parse_claude_line(&claude_line("m3", "r3", 1, "cli").replace("claude-sonnet-5-5", "<synthetic>")).is_empty());
    }

    #[test]
    fn codex_usa_o_registro_por_pedido_e_ignora_contagem_repetida() {
        let mut s = CodexState::default();
        let meta = r#"{"type":"session_meta","timestamp":"2026-11-18T12:00:00Z","payload":{"id":"s1","originator":"codex_exec"}}"#;
        let ctx = r#"{"type":"turn_context","timestamp":"2026-11-18T12:00:01Z","payload":{"model":"gpt-5.5"}}"#;
        let count = r#"{"type":"event_msg","timestamp":"2026-11-18T12:00:02Z","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":1000,"cached_input_tokens":800,"output_tokens":50,"reasoning_output_tokens":20,"total_tokens":1050},"total_token_usage":{"input_tokens":1000,"cached_input_tokens":800,"output_tokens":50,"reasoning_output_tokens":20,"total_tokens":1050}}}}"#;
        assert!(parse_codex_line(meta, &mut s).is_empty());
        assert!(parse_codex_line(ctx, &mut s).is_empty());
        let recs = parse_codex_line(count, &mut s);
        assert_eq!(recs.len(), 1);
        assert_eq!((recs[0].tokens.uncached, recs[0].tokens.cache_read, recs[0].tokens.reasoning), (200, 800, 20));
        assert_eq!(recs[0].surface, "codex_exec");
        assert!(parse_codex_line(count, &mut s).is_empty(), "o mesmo acumulado reenviado não conta de novo");
    }

    #[test]
    fn varredura_incremental_le_so_o_que_cresceu_e_espera_linha_inteira() {
        let dir = std::env::temp_dir().join(format!("rizoma-ledger-{}-{}", std::process::id(), crate::threads::now_ms()));
        let proj = dir.join("projects").join("p");
        fs::create_dir_all(&proj).unwrap();
        let file = proj.join("s.jsonl");
        fs::write(&file, format!("{}\n{}", claude_line("a", "1", 5, "sdk-cli"), &claude_line("b", "2", 9, "cli")[..30])).unwrap();
        let sources = vec![Source { kind: Kind::Claude, account: "padrao".into(), dir: dir.join("projects") }];
        let mut cache = Cache::default();
        scan(&mut cache, &sources, 0, &mut |_, _| {});
        let names: HashMap<String, String> = [("padrao".to_string(), "Padrão".to_string())].into();
        let r = rows(&cache, "PC", &names, "2026-01-01");
        assert_eq!(r.len(), 1, "a linha incompleta espera");
        fs::write(&file, format!("{}\n{}\n", claude_line("a", "1", 5, "sdk-cli"), claude_line("b", "2", 9, "cli"))).unwrap();
        let lido = scan(&mut cache, &sources, 0, &mut |_, _| {});
        assert!(lido > 0);
        let r = rows(&cache, "PC", &names, "2026-01-01");
        assert_eq!(r.len(), 2);
        assert!(r.iter().all(|row| row.account == "Padrão" && row.host == "PC"));
        assert_eq!(scan(&mut cache, &sources, 0, &mut |_, _| {}), 0, "nada novo, nada lido");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn matriz_cruza_modelo_conta_maquina_e_entrada_com_preco() {
        let t = |out| Tokens { uncached: 1_000_000, cache_read: 1_000_000, cache_write: 0, output: out, requests: 1, ..Default::default() };
        let rows = vec![
            Row { day: "2026-11-18".into(), host: "PC".into(), account: "Padrão".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "sdk-cli".into(), tokens: t(1_000_000) },
            Row { day: "2026-11-18".into(), host: "NOTE".into(), account: "Trabalho".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "cli".into(), tokens: t(0) },
            Row { day: "2026-10-01".into(), host: "PC".into(), account: "Padrão".into(), provider: "claude".into(), model: "velho".into(), surface: "cli".into(), tokens: t(5) },
        ];
        let prices = Prices::from_litellm(r#"{"claude-sonnet-5-5":{"input_cost_per_token":0.000003,"output_cost_per_token":0.000015,"cache_read_input_token_cost":0.0000003}}"#);
        let m = matrix(&rows, "2026-11-01", "", &prices);
        assert_eq!(m.models, vec!["claude-sonnet-5-5"]);
        assert_eq!(m.accounts.len(), 2);
        assert_eq!(m.hosts, vec!["NOTE", "PC"]);
        assert_eq!(m.by_surface.len(), 2);
        let cost = prices.cost("claude-sonnet-5-5", &m.by_model["claude-sonnet-5-5"]).unwrap();
        assert!((cost - (6.0 + 0.6 + 15.0)).abs() < 1e-6, "{cost}");
        assert!((prices.cache_savings("claude-sonnet-5-5", &m.total).unwrap() - 5.4).abs() < 1e-6);
        let so_pc = matrix(&rows, "2026-11-01", "PC", &prices);
        assert_eq!(so_pc.accounts, vec!["Claude · Padrão"]);
        assert_eq!(prices.rate("claude-sonnet-5-5-20261001").unwrap().input, 0.000003, "sufixo de data");
        let (_, sem_preco) = matrix_cost(&matrix(&rows, "2026-01-01", "", &prices), &prices);
        assert_eq!(sem_preco, vec!["velho"]);
    }
}
