//! Modelos de ditado (T3 `packages/shared/src/speech.ts`): recomendação por benchmark (equilibrado,
//! mais rápido, mais preciso), idioma efetivo, o modelo que a configuração inicial oferece, o
//! vocabulário (projeto vence pessoal, dicas primeiro, até 100) e o quadro binário do pedido PCM.

use std::collections::{BTreeMap, HashSet};

use crate::contratos::fala_contrato::{decode_speech_transcription_options, SpeechCustomWord, SpeechTranscriptionOptions, SPEECH_MAX_OPTIONS_BYTES};

// speechRecommendationPolicy.json
const FREE_WAIT_SECONDS: f64 = 3.0;
const WAIT_WEIGHT: f64 = 0.5;
const OVERALL_MAX_WAIT_SECONDS: f64 = 5.0;
const MAX_LANGUAGE_ERROR_PERCENT: f64 = 20.0;
const ACCURATE_MAX_WAIT_SECONDS: f64 = 10.0;
const FAST_MAX_WAIT_SECONDS: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Recommended,
    Faster,
    Accurate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Cpu,
    Accelerated,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecModel {
    pub id: String,
    pub languages: Vec<String>,
    pub supports_language_detection: bool,
    /// Erro por idioma (em %), se medido.
    pub accuracy: Option<BTreeMap<String, f64>>,
    pub cpu: Option<f64>,
    pub accelerated: Option<f64>,
}

struct Pontuado {
    id: String,
    error: f64,
    worst: f64,
    wait: f64,
    cost: f64,
}

/// `recommendSpeechModels`: cada modelo recebe seu primeiro papel; sem preferência ou medida, nada.
pub fn recommend_speech_models(models: &[RecModel], languages: &[&str], tier: Option<Tier>) -> Vec<(String, Role)> {
    let mut wanted: Vec<&str> = Vec::new();
    for l in languages {
        if !wanted.contains(l) {
            wanted.push(l);
        }
    }
    let mut roles: Vec<(String, Role)> = Vec::new();
    let Some(tier) = tier else { return roles };
    if wanted.is_empty() {
        return roles;
    }
    let scored: Vec<Pontuado> = models
        .iter()
        .filter_map(|m| {
            if !wanted.iter().all(|l| m.languages.iter().any(|x| x == l)) {
                return None;
            }
            let errors: Vec<Option<f64>> = wanted.iter().map(|l| m.accuracy.as_ref().and_then(|a| a.get(*l).copied())).collect();
            let wait = match tier {
                Tier::Cpu => m.cpu,
                Tier::Accelerated => m.accelerated,
            }?;
            if !wait.is_finite() || wait < 0.0 || errors.iter().any(|e| e.is_none_or(|e| !e.is_finite() || e < 0.0)) {
                return None;
            }
            let medidos: Vec<f64> = errors.into_iter().flatten().collect();
            let error = (medidos.iter().map(|v| v.ln()).sum::<f64>() / medidos.len() as f64).exp();
            Some(Pontuado { id: m.id.clone(), error, worst: medidos.iter().cloned().fold(f64::MIN, f64::max), wait, cost: error + WAIT_WEIGHT * (wait - FREE_WAIT_SECONDS).max(0.0) })
        })
        .collect();
    if scored.is_empty() {
        return roles;
    }
    let useful: Vec<&Pontuado> = scored.iter().filter(|m| m.worst < MAX_LANGUAGE_ERROR_PERCENT).collect();
    let pool: Vec<&Pontuado> = if useful.is_empty() { scored.iter().collect() } else { useful.clone() };
    let lowest = |items: &[&Pontuado], score: &dyn Fn(&Pontuado) -> f64| -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, it) in items.iter().enumerate() {
            if best.is_none_or(|b| score(it) < score(items[b])) {
                best = Some(i);
            }
        }
        best
    };
    let within: Vec<&Pontuado> = pool.iter().copied().filter(|m| m.wait <= OVERALL_MAX_WAIT_SECONDS).collect();
    let best: &Pontuado = if !useful.is_empty() {
        let base = if within.is_empty() { &pool } else { &within };
        base[lowest(base, &|m| m.cost).unwrap()]
    } else {
        pool[lowest(&pool, &|m| m.worst + m.error / 1000.0).unwrap()]
    };
    let quicker: Vec<&Pontuado> = pool.iter().copied().filter(|m| m.wait < best.wait).collect();
    let fast: Option<&Pontuado> = if useful.is_empty() {
        None
    } else {
        let rapidos: Vec<&Pontuado> = quicker.iter().copied().filter(|m| m.wait <= FAST_MAX_WAIT_SECONDS).collect();
        lowest(&rapidos, &|m| m.error).map(|i| rapidos[i]).or_else(|| lowest(&quicker, &|m| m.wait + m.error / 1000.0).map(|i| quicker[i]))
    };
    let accurate: Option<&Pontuado> = if useful.is_empty() {
        None
    } else {
        let precisos: Vec<&Pontuado> = pool.iter().copied().filter(|m| m.error < best.error && m.wait <= ACCURATE_MAX_WAIT_SECONDS).collect();
        lowest(&precisos, &|m| m.error).map(|i| precisos[i])
    };
    for (m, role) in [(Some(best), Role::Recommended), (fast, Role::Faster), (accurate, Role::Accurate)] {
        if let Some(m) = m {
            if !roles.iter().any(|(id, _)| *id == m.id) {
                roles.push((m.id.clone(), role));
            }
        }
    }
    roles
}

/// `cloudSpeechLanguages`: dicas que todas as APIs de nuvem entendem.
pub const CLOUD_SPEECH_LANGUAGES: [&str; 34] = ["ar", "bg", "ca", "cs", "da", "de", "el", "en", "es", "fa", "fi", "fr", "hi", "hr", "hu", "id", "it", "ja", "ko", "mk", "ms", "nl", "pl", "pt", "ro", "ru", "sk", "sv", "th", "tr", "uk", "ur", "vi", "zh"];

/// `effectiveSpeechLanguage`: o idioma que o modelo vai produzir para o pedido.
pub fn effective_speech_language(m: &RecModel, intent: &str) -> String {
    if m.languages.len() == 1 {
        return m.languages[0].clone();
    }
    if intent != "auto" && m.languages.iter().any(|l| l == intent) {
        return intent.to_string();
    }
    if m.supports_language_detection {
        return "auto".into();
    }
    m.languages.iter().find(|l| *l == "en").or(m.languages.first()).cloned().unwrap_or_else(|| "auto".into())
}

#[derive(Clone, Debug, PartialEq)]
pub struct SetupChoice {
    pub model_id: String,
    pub language: Option<String>,
    pub recommended: bool,
}

/// `chooseSetupSpeechModel`: o selecionado, senão o recomendado, senão qualquer um que transcreva o idioma.
pub fn choose_setup_speech_model(models: &[RecModel], selected: &str, intent: &str, preferred: &[&str], tier: Option<Tier>) -> Option<SetupChoice> {
    if intent == "auto" && preferred.is_empty() {
        return models.iter().find(|m| m.id == selected).map(|m| SetupChoice { model_id: m.id.clone(), language: None, recommended: false });
    }
    let idiomas: Vec<&str> = if intent == "auto" { preferred.to_vec() } else { vec![intent] };
    for lang in idiomas {
        let capazes: Vec<RecModel> = models
            .iter()
            .filter(|m| {
                let e = effective_speech_language(m, intent);
                e == lang || (e == "auto" && m.languages.iter().any(|l| l == lang))
            })
            .cloned()
            .collect();
        let recomendado = recommend_speech_models(&capazes, &[lang], tier).first().map(|(id, _)| id.clone());
        let m = capazes.iter().find(|m| m.id == selected).or_else(|| capazes.iter().find(|m| Some(&m.id) == recomendado.as_ref())).or(capazes.first());
        if let Some(m) = m {
            return Some(SetupChoice { model_id: m.id.clone(), language: Some(lang.to_string()), recommended: Some(&m.id) == recomendado.as_ref() });
        }
    }
    None
}

fn chave(s: &str) -> String {
    s.trim().to_lowercase()
}

/// `resolveSpeechVocabulary`: dicas primeiro (para o limite de 100 não cortá-las), depois o projeto, depois o pessoal; sem repetir grafia.
pub fn resolve_speech_vocabulary(personal: &[SpeechCustomWord], project: &[SpeechCustomWord], hints: &[&str]) -> Vec<SpeechCustomWord> {
    let conhecidas: HashSet<String> = project.iter().chain(personal).flat_map(|w| std::iter::once(&w.term).chain(w.aliases.iter()).map(|s| chave(s))).collect();
    let dicas: Vec<SpeechCustomWord> = hints
        .iter()
        .filter_map(|h| {
            let termo = h.split_whitespace().collect::<Vec<_>>().join(" ");
            (!termo.is_empty() && termo.encode_utf16().count() <= 50 && !conhecidas.contains(&chave(&termo))).then_some(SpeechCustomWord { term: termo, aliases: vec![] })
        })
        .collect();
    let mut vistas: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for w in dicas.iter().chain(project).chain(personal) {
        if !vistas.insert(chave(&w.term)) {
            continue;
        }
        let aliases = w.aliases.iter().filter(|a| vistas.insert(chave(a))).cloned().collect();
        out.push(SpeechCustomWord { term: w.term.clone(), aliases });
        if out.len() == 100 {
            break;
        }
    }
    out
}

fn options_json(o: &SpeechTranscriptionOptions) -> String {
    let mut v = serde_json::json!({
        "speechLanguage": o.speech_language,
        "speechTranslateToEnglish": o.speech_translate_to_english,
        "speechCustomWords": o.speech_custom_words.iter().map(|w| serde_json::json!({"term": w.term, "aliases": w.aliases})).collect::<Vec<_>>(),
        "speechRemoveFillerWords": o.speech_remove_filler_words,
        "speechSilenceFiltering": o.speech_silence_filtering,
    });
    if let Some(c) = &o.speech_correction_word {
        v["speechCorrectionWord"] = c.clone().into();
    }
    v.to_string()
}

/// `encodeSpeechPcmRequest`: 4 bytes (little-endian) com o tamanho das opções, as opções em UTF-8, depois o PCM.
pub fn encode_speech_pcm_request(pcm: &[u8], options: &SpeechTranscriptionOptions) -> Result<Vec<u8>, String> {
    let meta = options_json(options).into_bytes();
    if meta.len() > SPEECH_MAX_OPTIONS_BYTES {
        return Err("Speech options are too large.".into());
    }
    let mut body = Vec::with_capacity(4 + meta.len() + pcm.len());
    body.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    body.extend_from_slice(&meta);
    body.extend_from_slice(pcm);
    Ok(body)
}

/// `decodeSpeechPcmRequest`: recusa quadro curto, tamanho grande demais e pedido sem áudio.
pub fn decode_speech_pcm_request(body: &[u8]) -> Result<(Vec<u8>, SpeechTranscriptionOptions), String> {
    if body.len() < 4 {
        return Err("Missing speech options.".into());
    }
    let n = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    if n > SPEECH_MAX_OPTIONS_BYTES || 4 + n >= body.len() {
        return Err("Invalid speech options length.".into());
    }
    let texto = std::str::from_utf8(&body[4..4 + n]).map_err(|_| "Invalid speech options.".to_string())?;
    let v: serde_json::Value = serde_json::from_str(texto).map_err(|e| e.to_string())?;
    Ok((body[4 + n..].to_vec(), decode_speech_transcription_options(&v)?))
}
