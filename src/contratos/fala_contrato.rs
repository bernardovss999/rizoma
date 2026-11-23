//! Contrato de fala além do ditado em nuvem (T3 `packages/contracts/src/speech.ts`): dicionário de
//! palavras, aceleração, tempo para descarregar o modelo, catálogo de modelos (com a leitura do
//! benchmark antigo), status (com o nível de benchmark inferido), opções de transcrição com padrões,
//! pós-processamento com limites e os eventos do fluxo de transcrição. As frases da nuvem estão em `fala.rs`.

use serde_json::Value;

pub const SPEECH_MAX_OPTIONS_BYTES: usize = 128_000;
pub const SPEECH_STREAM_MAX_CHUNK_BYTES: usize = 16_000 * 4;
pub const SPEECH_STREAM_MAX_QUEUED_BYTES: usize = 16_000 * 4 * 5 * 60;
pub const SPEECH_MODEL_UNLOAD_TIMEOUTS: [&str; 7] = ["never", "immediately", "min_2", "min_5", "min_10", "min_15", "hour_1"];

fn n_utf16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Uma entrada do dicionário: termo e até 8 grafias alternativas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechCustomWord {
    pub term: String,
    pub aliases: Vec<String>,
}

/// `SpeechCustomWords`: até 100 entradas; cada grafia de 1 a 50; termos e grafias únicos sem caixa nem espaço.
pub fn validate_speech_custom_words(entradas: &[SpeechCustomWord]) -> Result<(), String> {
    if entradas.len() > 100 {
        return Err("Dictionary has more than 100 entries.".into());
    }
    let mut chaves: Vec<String> = Vec::new();
    for e in entradas {
        if e.aliases.len() > 8 {
            return Err("A dictionary term has more than 8 aliases.".into());
        }
        for s in std::iter::once(&e.term).chain(e.aliases.iter()) {
            if !(1..=50).contains(&n_utf16(s)) {
                return Err("Dictionary spellings must have 1 to 50 characters.".into());
            }
            chaves.push(s.trim().to_lowercase());
        }
    }
    let mut vistas = std::collections::HashSet::new();
    if chaves.iter().all(|k| !k.is_empty() && vistas.insert(k.clone())) {
        Ok(())
    } else {
        Err("Dictionary terms and aliases must be unique and nonempty.".into())
    }
}

/// `SpeechAcceleration`: "auto", "cpu" ou "gpu:<id>" (até 500).
pub fn speech_acceleration_ok(v: &str) -> bool {
    v == "auto" || v == "cpu" || (v.len() > 4 && v.starts_with("gpu:") && n_utf16(v) <= 500)
}

/// `SpeechLanguage`: de 2 a 16 caracteres.
pub fn speech_language_ok(v: &str) -> bool {
    (2..=16).contains(&n_utf16(v))
}

/// `CloudSpeechKeys`: servidores antes do OpenRouter só mandam os dois primeiros.
pub fn decode_cloud_speech_keys(v: &Value) -> Result<(bool, bool, Option<bool>), String> {
    let b = |k: &str| v.get(k).and_then(Value::as_bool).ok_or_else(|| format!("{k} inválido"));
    let openrouter = match v.get("openrouter") {
        None => None,
        Some(x) => Some(x.as_bool().ok_or("openrouter inválido")?),
    };
    Ok((b("openai")?, b("xai")?, openrouter))
}

/// Tempos do benchmark: `cpu` ausente = servidor antigo; `None` dentro = sem medição.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchmarkTimes {
    pub cpu: Option<Option<f64>>,
    pub accelerated: Option<f64>,
}

fn numero_ou_nulo(v: Option<&Value>) -> Result<Option<f64>, String> {
    match v {
        Some(Value::Null) => Ok(None),
        Some(n) => n.as_f64().map(Some).ok_or_else(|| "número inválido".into()),
        None => Err("número ausente".into()),
    }
}

/// Lê `secondsPer30s` no formato novo (objeto) ou antigo (número/nulo + `cpuSecondsPer30s`).
pub fn decode_benchmark_times(benchmark: &Value) -> Result<BenchmarkTimes, String> {
    let s = benchmark.get("secondsPer30s").ok_or("secondsPer30s ausente")?;
    if s.is_object() {
        let cpu = match s.get("cpu") {
            None => None,
            c => Some(numero_ou_nulo(c)?),
        };
        return Ok(BenchmarkTimes { cpu, accelerated: numero_ou_nulo(s.get("accelerated"))? });
    }
    let accelerated = numero_ou_nulo(Some(s))?;
    let cpu = match benchmark.get("cpuSecondsPer30s") {
        None => None,
        c => Some(numero_ou_nulo(c)?),
    };
    Ok(BenchmarkTimes { cpu, accelerated })
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentSpeechModel {
    pub id: String,
    pub name: String,
    pub size: f64,
    pub languages: Vec<String>,
    pub recommended: bool,
    pub active: bool,
    pub state: String,
    pub benchmark: Option<BenchmarkTimes>,
    pub downloaded: Option<f64>,
    pub linked_from: Option<String>,
}

pub fn decode_environment_speech_model(v: &Value) -> Result<EnvironmentSpeechModel, String> {
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{k} inválido"));
    let b = |k: &str| v.get(k).and_then(Value::as_bool).ok_or_else(|| format!("{k} inválido"));
    let f = |k: &str| v.get(k).and_then(Value::as_f64).ok_or_else(|| format!("{k} inválido"));
    let id = s("id")?;
    if !(1..=160).contains(&n_utf16(&id)) {
        return Err("id inválido".into());
    }
    for k in ["supportsStreaming", "supportsLanguageDetection", "supportsTranslation"] {
        b(k)?;
    }
    s("description")?;
    f("accuracy")?;
    f("speed")?;
    let state = s("state")?;
    if !["downloadable", "downloading", "verifying", "installed"].contains(&state.as_str()) {
        return Err("state inválido".into());
    }
    Ok(EnvironmentSpeechModel {
        id,
        name: s("name")?,
        size: f("size")?,
        languages: v.get("languages").and_then(Value::as_array).ok_or("languages inválido")?.iter().map(|l| l.as_str().map(str::to_string).ok_or_else(|| "língua inválida".to_string())).collect::<Result<_, _>>()?,
        recommended: b("recommended")?,
        active: b("active")?,
        state,
        benchmark: match v.get("benchmark") {
            None => None,
            Some(bm) => Some(decode_benchmark_times(bm)?),
        },
        downloaded: match v.get("downloaded") {
            None => None,
            Some(d) => Some(d.as_f64().ok_or("downloaded inválido")?),
        },
        linked_from: match v.get("linkedFrom") {
            None => None,
            Some(l) => Some(l.as_str().ok_or("linkedFrom inválido")?.to_string()),
        },
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum EnvironmentSpeechStatus {
    Unsupported { reason: String },
    Supported { state: String, model_id: String, acceleration: String, benchmark_tier: String, model_unload_timeout: String, gpu_devices: usize, supports_streaming: bool },
}

/// `EnvironmentSpeechStatus`: sem `benchmarkTier`, ele vem da aceleração ("cpu", ou "auto" sem GPU = cpu).
pub fn decode_environment_speech_status(v: &Value) -> Result<EnvironmentSpeechStatus, String> {
    match v.get("supported").and_then(Value::as_bool) {
        Some(false) => Ok(EnvironmentSpeechStatus::Unsupported { reason: v.get("reason").and_then(Value::as_str).ok_or("reason inválido")?.to_string() }),
        Some(true) => {
            let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{k} inválido"));
            let state = s("state")?;
            if !["missing-model", "ready", "transcribing"].contains(&state.as_str()) {
                return Err("state inválido".into());
            }
            let acceleration = s("acceleration")?;
            if !speech_acceleration_ok(&acceleration) {
                return Err("acceleration inválido".into());
            }
            let timeout = s("modelUnloadTimeout")?;
            if !SPEECH_MODEL_UNLOAD_TIMEOUTS.contains(&timeout.as_str()) {
                return Err("modelUnloadTimeout inválido".into());
            }
            let gpus = v.get("gpuDevices").and_then(Value::as_array).ok_or("gpuDevices inválido")?.len();
            let tier = match v.get("benchmarkTier").and_then(Value::as_str) {
                Some(t @ ("cpu" | "accelerated")) => t.to_string(),
                Some(_) => return Err("benchmarkTier inválido".into()),
                None if acceleration == "cpu" || (acceleration == "auto" && gpus == 0) => "cpu".into(),
                None => "accelerated".into(),
            };
            Ok(EnvironmentSpeechStatus::Supported {
                state,
                model_id: s("modelId")?,
                acceleration,
                benchmark_tier: tier,
                model_unload_timeout: timeout,
                gpu_devices: gpus,
                supports_streaming: v.get("supportsStreaming").and_then(Value::as_bool).ok_or("supportsStreaming inválido")?,
            })
        }
        None => Err("supported inválido".into()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechTranscriptionOptions {
    pub speech_language: String,
    pub speech_translate_to_english: bool,
    pub speech_custom_words: Vec<SpeechCustomWord>,
    pub speech_remove_filler_words: bool,
    pub speech_correction_word: Option<String>,
    pub speech_silence_filtering: bool,
}

/// `DEFAULT_SPEECH_TRANSCRIPTION_OPTIONS`.
pub fn default_speech_transcription_options() -> SpeechTranscriptionOptions {
    SpeechTranscriptionOptions { speech_language: "auto".into(), speech_translate_to_english: false, speech_custom_words: vec![], speech_remove_filler_words: true, speech_correction_word: None, speech_silence_filtering: true }
}

fn decode_words(v: Option<&Value>) -> Result<Vec<SpeechCustomWord>, String> {
    let lista = v.and_then(Value::as_array).ok_or("speechCustomWords inválido")?;
    let ws = lista
        .iter()
        .map(|e| {
            Ok(SpeechCustomWord {
                term: e.get("term").and_then(Value::as_str).ok_or("term inválido")?.to_string(),
                aliases: e.get("aliases").and_then(Value::as_array).ok_or("aliases inválido")?.iter().map(|a| a.as_str().map(str::to_string).ok_or_else(|| "alias inválido".to_string())).collect::<Result<_, _>>()?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    validate_speech_custom_words(&ws)?;
    Ok(ws)
}

fn decode_cue(v: &Value) -> Result<Option<String>, String> {
    match v.get("speechCorrectionWord") {
        None => Ok(None),
        Some(c) => c.as_str().filter(|s| n_utf16(s) <= 50).map(|s| Some(s.to_string())).ok_or_else(|| "speechCorrectionWord inválido".into()),
    }
}

/// `SpeechTranscriptionOptions`: `speechSilenceFiltering` ausente vale `true`.
pub fn decode_speech_transcription_options(v: &Value) -> Result<SpeechTranscriptionOptions, String> {
    let lang = v.get("speechLanguage").and_then(Value::as_str).filter(|l| speech_language_ok(l)).ok_or("speechLanguage inválido")?;
    let b = |k: &str| v.get(k).and_then(Value::as_bool).ok_or_else(|| format!("{k} inválido"));
    Ok(SpeechTranscriptionOptions {
        speech_language: lang.to_string(),
        speech_translate_to_english: b("speechTranslateToEnglish")?,
        speech_custom_words: decode_words(v.get("speechCustomWords"))?,
        speech_remove_filler_words: b("speechRemoveFillerWords")?,
        speech_correction_word: decode_cue(v)?,
        speech_silence_filtering: match v.get("speechSilenceFiltering") {
            None => true,
            Some(x) => x.as_bool().ok_or("speechSilenceFiltering inválido")?,
        },
    })
}

/// `EnvironmentSpeechPostProcessingRequest`: transcrição e rascunho até 100.000; instruções até 10.000.
pub fn validate_post_processing_request(v: &Value) -> Result<(), String> {
    let o = v.get("options").ok_or("options ausente")?;
    decode_words(o.get("speechCustomWords"))?;
    decode_cue(o)?;
    let p = o.get("speechPostProcessingPrompt").ok_or("speechPostProcessingPrompt ausente")?;
    if !matches!(p.get("mode").and_then(Value::as_str), Some("default" | "custom")) {
        return Err("mode inválido".into());
    }
    if p.get("customInstructions").and_then(Value::as_str).is_none_or(|s| n_utf16(s) > 10_000) {
        return Err("customInstructions inválido".into());
    }
    if v.get("transcript").and_then(Value::as_str).is_none_or(|s| n_utf16(s) > 100_000) {
        return Err("transcript inválido".into());
    }
    let d = v.get("draft").ok_or("draft ausente")?;
    if d.get("text").and_then(Value::as_str).is_none_or(|s| n_utf16(s) > 100_000) {
        return Err("draft inválido".into());
    }
    let sel = d.get("selection").ok_or("selection ausente")?;
    if sel.get("start").and_then(Value::as_f64).is_none() || sel.get("end").and_then(Value::as_f64).is_none() {
        return Err("selection inválido".into());
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeechStreamEvent {
    Ready,
    Update { revision: i64, committed_tentative: Option<(String, String)> },
    Finished { text: String },
    Error { message: String },
}

/// `SpeechStreamEvent`.
pub fn decode_speech_stream_event(v: &Value) -> Result<SpeechStreamEvent, String> {
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{k} inválido"));
    match v.get("type").and_then(Value::as_str) {
        Some("ready") => Ok(SpeechStreamEvent::Ready),
        Some("update") => {
            let revision = v.get("revision").and_then(Value::as_i64).ok_or("revision inválido")?;
            let texto = match v.get("text") {
                Some(Value::Null) => None,
                Some(t) => Some((t.get("committed").and_then(Value::as_str).ok_or("committed inválido")?.to_string(), t.get("tentative").and_then(Value::as_str).ok_or("tentative inválido")?.to_string())),
                None => return Err("text ausente".into()),
            };
            Ok(SpeechStreamEvent::Update { revision, committed_tentative: texto })
        }
        Some("finished") => Ok(SpeechStreamEvent::Finished { text: s("text")? }),
        Some("error") => Ok(SpeechStreamEvent::Error { message: s("message")? }),
        _ => Err("type inválido".into()),
    }
}
