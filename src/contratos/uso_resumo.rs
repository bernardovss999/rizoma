//! Contrato de uso (`packages/contracts/src/usage.ts`): resumo, buckets e fontes.
//! Arrays "forward compatible": elemento que não decodifica é descartado, o resto segue.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const USAGE_CONTRACT_VERSION: u32 = 6;
pub const USAGE_MERGE_COMPATIBLE_SINCE: u32 = 4;

pub fn usage_day_valido(dia: &str) -> bool {
    let b = dia.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTokenTotals {
    pub uncached_input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_creation_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageCategoryCost {
    pub input: f64,
    pub cache_read: f64,
    pub cache_write: f64,
    pub output: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageBucket {
    pub day: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hour_start: Option<String>,
    pub provider: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    pub totals: UsageTokenTotals,
    pub cost_usd: f64,
    pub cache_savings_usd: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_cost_usd: Option<UsageCategoryCost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_cost_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ultrafast_cost_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_premium_usd: Option<f64>,
    pub cost_source: String,
    pub records: u64,
    pub unpriced_records: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpriced_tokens: Option<u64>,
    pub sessions: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSourceFingerprint {
    pub host_id: String,
    pub provider: String,
    pub resolved_home_path: String,
    pub volume_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_source_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSource {
    pub fingerprint: UsageSourceFingerprint,
    pub status: String,
    pub scanned_files: u64,
    pub skipped_files: u64,
    pub malformed_records: u64,
    pub distinct_sessions: u64,
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refreshing: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePricing {
    pub status: String,
    pub source: String,
    pub fetched_at: Option<String>,
    pub known_models: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UsageModelSelector {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    pub model: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageModelFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<UsageModelSelector>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<Vec<UsageModelSelector>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UsageSummary {
    pub contract_version: u32,
    pub read_at: String,
    pub time_zone: String,
    pub since_day: String,
    pub until_day: String,
    pub buckets: Vec<UsageBucket>,
    pub sources: Vec<UsageSource>,
    pub pricing: UsagePricing,
    pub scan_duration_ms: u64,
    pub model_filter: Option<UsageModelFilter>,
}

fn texto(v: &Value, k: &str) -> Option<String> {
    v.get(k)?.as_str().map(str::to_string)
}

fn texto_nao_vazio(v: &Value, k: &str) -> Option<String> {
    texto(v, k).filter(|s| !s.trim().is_empty())
}

fn dia(v: &Value, k: &str) -> Option<String> {
    texto(v, k).filter(|s| usage_day_valido(s))
}

fn lista<T: for<'de> Deserialize<'de>>(v: &Value, k: &str) -> Option<Vec<T>> {
    let itens = v.get(k)?.as_array()?;
    Some(itens.iter().filter_map(|i| serde_json::from_value::<T>(i.clone()).ok()).collect())
}

/// `UsageProviderKind` do T3: provedor fora da lista é variante nova e o elemento é descartado.
pub const USAGE_PROVIDER_KINDS: [&str; 8] = ["claude", "codex", "grok", "cursor", "opencode", "antigravity", "pi", "muse"];
pub const USAGE_COST_SOURCES: [&str; 3] = ["providerReported", "modelPriced", "unpriced"];

fn bucket_valido(b: &UsageBucket) -> bool {
    usage_day_valido(&b.day)
        && !b.model.trim().is_empty()
        && USAGE_PROVIDER_KINDS.contains(&b.provider.as_str())
        && USAGE_COST_SOURCES.contains(&b.cost_source.as_str())
}

/// `TrimmedNonEmptyString`: o modelo é aparado na decodificação, antes de agrupar.
fn normalizar_bucket(mut b: UsageBucket) -> UsageBucket {
    b.model = b.model.trim().to_string();
    b
}

pub fn decodificar_resumo(valor: &Value) -> Option<UsageSummary> {
    let buckets: Vec<UsageBucket> =
        lista::<UsageBucket>(valor, "buckets")?.into_iter().filter(bucket_valido).map(normalizar_bucket).collect();
    Some(UsageSummary {
        contract_version: u32::try_from(valor.get("contractVersion")?.as_u64()?).ok()?,
        read_at: texto(valor, "readAt")?,
        time_zone: texto_nao_vazio(valor, "timeZone")?,
        since_day: dia(valor, "sinceDay")?,
        until_day: dia(valor, "untilDay")?,
        buckets,
        sources: lista::<UsageSource>(valor, "sources")?
            .into_iter()
            .filter(|f| USAGE_PROVIDER_KINDS.contains(&f.fingerprint.provider.as_str()))
            .collect(),
        pricing: serde_json::from_value(valor.get("pricing")?.clone()).ok()?,
        scan_duration_ms: valor.get("scanDurationMs")?.as_u64()?,
        model_filter: match valor.get("modelFilter") {
            None => None,
            Some(f) => Some(serde_json::from_value(f.clone()).ok()?),
        },
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageReadReason {
    ScanFailed,
    InvalidWindow,
}

pub fn usage_read_error_message(reason: UsageReadReason, detail: &str) -> String {
    let r = match reason {
        UsageReadReason::ScanFailed => "scanFailed",
        UsageReadReason::InvalidWindow => "invalidWindow",
    };
    format!("Usage read failed ({r}): {detail}")
}

pub fn usage_summary_input_valido(valor: &Value) -> bool {
    dia(valor, "sinceDay").is_some()
        && dia(valor, "untilDay").is_some()
        && texto_nao_vazio(valor, "timeZone").is_some()
        && match valor.get("resolution") {
            None => true,
            Some(r) => matches!(r.as_str(), Some("day") | Some("hour")),
        }
}
