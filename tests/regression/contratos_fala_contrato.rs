// Contrato de fala: dicionário único, aceleração, benchmark antigo e novo, nível inferido no status, opções com padrões, pós-processamento e eventos (speech.ts).
use crate::contratos::fala_contrato::*;
use serde_json::json;

fn w(term: &str, aliases: &[&str]) -> SpeechCustomWord {
    SpeechCustomWord { term: term.into(), aliases: aliases.iter().map(|a| a.to_string()).collect() }
}

#[test]
fn dicionario_aceleracao_e_lingua() {
    assert!(validate_speech_custom_words(&[w("Rizoma", &["rizoma app"]), w("Sett", &[])]).is_ok());
    assert_eq!(validate_speech_custom_words(&[w("Rizoma", &[]), w(" rizoma ", &[])]).unwrap_err(), "Dictionary terms and aliases must be unique and nonempty.");
    assert!(validate_speech_custom_words(&[w(" ", &[])]).is_err());
    assert!(validate_speech_custom_words(&[w(&"a".repeat(51), &[])]).is_err());
    assert!(validate_speech_custom_words(&[w("x", &["1", "2", "3", "4", "5", "6", "7", "8", "9"])]).is_err());
    assert!(speech_acceleration_ok("auto") && speech_acceleration_ok("cpu") && speech_acceleration_ok("gpu:0"));
    assert!(!speech_acceleration_ok("gpu:") && !speech_acceleration_ok("metal"));
    assert!(speech_language_ok("pt") && !speech_language_ok("p"));
    assert_eq!(decode_cloud_speech_keys(&json!({"openai": true, "xai": false})).unwrap(), (true, false, None));
}

#[test]
fn benchmark_antigo_e_novo_e_catalogo() {
    let novo = decode_benchmark_times(&json!({"accuracy": {}, "secondsPer30s": {"cpu": null, "accelerated": 1.5}})).unwrap();
    assert_eq!(novo, BenchmarkTimes { cpu: Some(None), accelerated: Some(1.5) });
    let antigo = decode_benchmark_times(&json!({"accuracy": {}, "secondsPer30s": 2.0, "cpuSecondsPer30s": 9.0})).unwrap();
    assert_eq!(antigo, BenchmarkTimes { cpu: Some(Some(9.0)), accelerated: Some(2.0) });
    let legado = decode_benchmark_times(&json!({"accuracy": {}, "secondsPer30s": null})).unwrap();
    assert_eq!(legado, BenchmarkTimes { cpu: None, accelerated: None });
    let m = decode_environment_speech_model(&json!({"id": "whisper-small", "name": "Small", "description": "d", "size": 466.0, "languages": ["pt", "en"], "accuracy": 0.8, "speed": 0.6,
        "benchmark": {"accuracy": {}, "secondsPer30s": 3.0}, "recommended": true, "supportsStreaming": true, "supportsLanguageDetection": true, "supportsTranslation": false, "active": false, "state": "installed"})).unwrap();
    assert_eq!((m.state.as_str(), m.benchmark.unwrap().accelerated), ("installed", Some(3.0)));
    assert!(decode_environment_speech_model(&json!({"id": "", "state": "installed"})).is_err());
}

#[test]
fn status_infere_o_nivel_do_benchmark() {
    let base = |acc: &str, gpus: serde_json::Value| json!({"supported": true, "state": "ready", "modelId": "m", "model": "M", "size": 1.0, "supportsStreaming": false, "supportsTranslation": false, "acceleration": acc, "modelUnloadTimeout": "min_5", "gpuDevices": gpus});
    let tier = |v: serde_json::Value| match decode_environment_speech_status(&v).unwrap() {
        EnvironmentSpeechStatus::Supported { benchmark_tier, .. } => benchmark_tier,
        _ => unreachable!(),
    };
    assert_eq!(tier(base("cpu", json!([{"id": "0", "name": "RTX"}]))), "cpu");
    assert_eq!(tier(base("auto", json!([]))), "cpu");
    assert_eq!(tier(base("auto", json!([{"id": "0", "name": "RTX"}]))), "accelerated");
    assert_eq!(tier(base("gpu:0", json!([]))), "accelerated");
    assert_eq!(decode_environment_speech_status(&json!({"supported": false, "reason": "Sem modelo"})).unwrap(), EnvironmentSpeechStatus::Unsupported { reason: "Sem modelo".into() });
    let mut ruim = base("cpu", json!([]));
    ruim["modelUnloadTimeout"] = json!("min_3");
    assert!(decode_environment_speech_status(&ruim).is_err());
}

#[test]
fn opcoes_pos_processamento_e_eventos() {
    let o = decode_speech_transcription_options(&json!({"speechLanguage": "pt", "speechTranslateToEnglish": false, "speechCustomWords": [], "speechRemoveFillerWords": true})).unwrap();
    assert!(o.speech_silence_filtering);
    assert_eq!(default_speech_transcription_options().speech_language, "auto");
    assert!(decode_speech_transcription_options(&json!({"speechLanguage": "pt", "speechTranslateToEnglish": false, "speechCustomWords": [], "speechRemoveFillerWords": true, "speechCorrectionWord": "x".repeat(51)})).is_err());
    let pedido = json!({"options": {"speechCustomWords": [], "speechPostProcessingPrompt": {"mode": "custom", "customInstructions": "curto"}}, "transcript": "oi", "draft": {"text": "", "selection": {"start": 0, "end": 0}}});
    assert!(validate_post_processing_request(&pedido).is_ok());
    let mut longo = pedido.clone();
    longo["transcript"] = json!("a".repeat(100_001));
    assert!(validate_post_processing_request(&longo).is_err());
    assert_eq!(decode_speech_stream_event(&json!({"type": "update", "revision": 3, "text": {"committed": "olá", "tentative": " mu"}})).unwrap(), SpeechStreamEvent::Update { revision: 3, committed_tentative: Some(("olá".into(), " mu".into())) });
    assert_eq!(decode_speech_stream_event(&json!({"type": "update", "revision": 4, "text": null})).unwrap(), SpeechStreamEvent::Update { revision: 4, committed_tentative: None });
    assert_eq!(decode_speech_stream_event(&json!({"type": "ready"})).unwrap(), SpeechStreamEvent::Ready);
    assert!(decode_speech_stream_event(&json!({"type": "partial"})).is_err());
    assert_eq!(SPEECH_STREAM_MAX_CHUNK_BYTES, 64_000);
}
