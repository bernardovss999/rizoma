// Modelos de ditado: recomendação por benchmark, escolha na configuração inicial, vocabulário com dicas e quadro PCM (porte do speech.test.ts).
use std::collections::BTreeMap;

use crate::contratos::fala_contrato::{default_speech_transcription_options, SpeechCustomWord, SPEECH_MAX_OPTIONS_BYTES};
use crate::contratos::fala_modelos::*;

#[test]
fn quadro_pcm_ida_e_volta_e_recusas() {
    let pcm: Vec<u8> = [0.25f32, -0.5].iter().flat_map(|f| f.to_le_bytes()).collect();
    let mut o = default_speech_transcription_options();
    o.speech_language = "fr".into();
    let body = encode_speech_pcm_request(&pcm, &o).unwrap();
    assert_eq!(decode_speech_pcm_request(&body).unwrap(), (pcm.clone(), o.clone()));
    let meta = br#"{"speechLanguage":"fr","speechTranslateToEnglish":false,"speechCustomWords":[],"speechRemoveFillerWords":false}"#;
    let mut antigo = (meta.len() as u32).to_le_bytes().to_vec();
    antigo.extend_from_slice(meta);
    antigo.extend_from_slice(&[0, 0, 0, 0]);
    let (_, op) = decode_speech_pcm_request(&antigo).unwrap();
    assert!(op.speech_silence_filtering && !op.speech_remove_filler_words);
    assert!(decode_speech_pcm_request(&[0, 0, 0]).is_err());
    let mut grande = ((SPEECH_MAX_OPTIONS_BYTES + 1) as u32).to_le_bytes().to_vec();
    grande.push(0);
    assert!(decode_speech_pcm_request(&grande).is_err());
    assert!(decode_speech_pcm_request(&encode_speech_pcm_request(&[], &default_speech_transcription_options()).unwrap()).is_err());
}

fn w(term: &str, aliases: &[&str]) -> SpeechCustomWord {
    SpeechCustomWord { term: term.into(), aliases: aliases.iter().map(|a| a.to_string()).collect() }
}

#[test]
fn vocabulario_projeto_vence_dicas_primeiro_e_sem_repetir() {
    let pessoal: Vec<SpeechCustomWord> = (0..100).map(|i| w(&format!("word{i}"), if i == 0 { &["Effect"] } else { &[] })).collect();
    let longa = "x".repeat(51);
    let r = resolve_speech_vocabulary(&pessoal, &[w("effect", &["a fact"])], &["  T3   Code ", "word1", "", &longa]);
    assert_eq!(r.len(), 100);
    assert_eq!(r[..3].to_vec(), vec![w("T3 Code", &[]), w("effect", &["a fact"]), w("word0", &[])]);
    assert_eq!(r.iter().filter(|x| x.term == "word1").count(), 1);
    assert_eq!(r.last().unwrap().term, "word97");
}

fn modelo(id: &str, langs: &[&str], deteccao: bool, recomendado: bool) -> RecModel {
    let e = if recomendado { 4.0 } else { 10.0 };
    RecModel {
        id: id.into(),
        languages: langs.iter().map(|l| l.to_string()).collect(),
        supports_language_detection: deteccao,
        accuracy: Some(langs.iter().map(|l| (l.to_string(), e)).collect()),
        cpu: Some(3.0),
        accelerated: Some(2.0),
    }
}

fn catalogo() -> Vec<RecModel> {
    vec![modelo("unrecommended", &["en", "de", "es"], true, false), modelo("english", &["en"], false, true), modelo("fixed", &["en", "de"], false, true), modelo("detecting", &["en", "de", "fr"], true, true)]
}

#[test]
fn escolha_do_modelo_na_configuracao_inicial() {
    let casos: &[(&str, &str, &[&str], Option<(&str, Option<&str>)>)] = &[
        ("english", "auto", &["en"], Some(("english", Some("en")))),
        ("english", "auto", &["de", "en"], Some(("detecting", Some("de")))),
        ("english", "de", &["en"], Some(("fixed", Some("de")))),
        ("unrecommended", "auto", &["de"], Some(("unrecommended", Some("de")))),
        ("english", "auto", &["ja", "fr"], Some(("detecting", Some("fr")))),
        ("english", "auto", &["es"], Some(("unrecommended", Some("es")))),
        ("english", "auto", &["ja"], None),
        ("fixed", "auto", &[], Some(("fixed", None))),
        ("gone", "auto", &[], None),
    ];
    for (sel, intent, pref, esperado) in casos {
        let c = choose_setup_speech_model(&catalogo(), sel, intent, pref, Some(Tier::Accelerated));
        assert_eq!(c.map(|c| (c.model_id, c.language)), esperado.map(|(i, l)| (i.to_string(), l.map(str::to_string))), "{sel} {intent} {pref:?}");
    }
    let mut best = catalogo()[0].clone();
    best.id = "best".into();
    best.accuracy = Some(BTreeMap::from([("de".to_string(), 1.0)]));
    best.accelerated = Some(1.0);
    best.cpu = Some(2.0);
    let mut com = catalogo();
    com.push(best);
    let c = choose_setup_speech_model(&com, "gone", "auto", &["de", "en"], Some(Tier::Accelerated)).unwrap();
    assert_eq!((c.model_id.as_str(), c.language.as_deref(), c.recommended), ("best", Some("de"), true));
    let c = choose_setup_speech_model(&com, "detecting", "auto", &["de", "en"], Some(Tier::Accelerated)).unwrap();
    assert_eq!((c.model_id.as_str(), c.recommended), ("detecting", false));
    let sem_medida: Vec<RecModel> = catalogo().into_iter().map(|m| RecModel { accuracy: None, cpu: None, accelerated: None, ..m }).collect();
    let c = choose_setup_speech_model(&sem_medida, "gone", "auto", &["de", "en"], Some(Tier::Accelerated)).unwrap();
    assert_eq!((c.model_id.as_str(), c.recommended), ("unrecommended", false));
    assert_eq!(choose_setup_speech_model(&[], "gone", "auto", &[], Some(Tier::Accelerated)), None);
}

fn m(id: &str, erros: &[(&str, f64)], espera: Option<f64>, cpu: Option<f64>) -> RecModel {
    RecModel { id: id.into(), languages: erros.iter().map(|(l, _)| l.to_string()).collect(), supports_language_detection: false, accuracy: Some(erros.iter().map(|(l, e)| (l.to_string(), *e)).collect()), cpu, accelerated: espera }
}

fn papeis(r: Vec<(String, Role)>) -> Vec<(String, Role)> {
    r
}

fn p(xs: &[(&str, Role)]) -> Vec<(String, Role)> {
    xs.iter().map(|(a, b)| (a.to_string(), *b)).collect()
}

#[test]
fn recomendacao_equilibra_idiomas_e_da_um_papel_por_modelo() {
    use Role::*;
    let ms = vec![m("balanced", &[("en", 4.0), ("de", 16.0)], Some(2.0), Some(7.0)), m("fast", &[("en", 7.0), ("de", 7.0)], Some(1.0), Some(3.0)), m("accurate", &[("en", 2.0), ("de", 2.0)], Some(8.0), Some(20.0)), m("incomplete", &[("en", 1.0)], Some(1.0), Some(1.0))];
    let acc = Some(Tier::Accelerated);
    assert_eq!(papeis(recommend_speech_models(&ms[..3], &["en"], acc)), p(&[("balanced", Recommended), ("fast", Faster), ("accurate", Accurate)]));
    assert_eq!(recommend_speech_models(&ms, &["en", "de", "de"], acc), p(&[("fast", Recommended), ("accurate", Accurate)]));
    assert_eq!(recommend_speech_models(&ms[..3], &["en"], Some(Tier::Cpu)), p(&[("fast", Recommended), ("balanced", Accurate)]));
    assert_eq!(recommend_speech_models(&ms, &["en", "de"], Some(Tier::Cpu)), p(&[("fast", Recommended)]));
    assert_eq!(recommend_speech_models(&[m("cpu-fast-gpu-slow", &[("en", 3.0)], Some(4.0), Some(1.0)), m("balanced", &[("en", 3.2)], Some(1.0), Some(8.0))], &["en"], acc), p(&[("balanced", Recommended), ("cpu-fast-gpu-slow", Accurate)]));
    assert_eq!(recommend_speech_models(&[m("equal-accuracy", &[("en", 4.0)], Some(8.0), Some(20.0)), m("balanced", &[("en", 4.0)], Some(2.0), Some(20.0))], &["en"], acc), p(&[("balanced", Recommended)]));
    assert_eq!(recommend_speech_models(&[m("balanced", &[("en", 4.0)], Some(12.0), Some(20.0)), m("outside-budget", &[("en", 2.0)], Some(30.0), Some(40.0))], &["en"], acc), p(&[("balanced", Recommended)]));
}

#[test]
fn recomendacao_nao_inventa_medidas_e_prefere_precisao_util() {
    use Role::*;
    let acc = Some(Tier::Accelerated);
    let ms = vec![m("balanced", &[("en", 4.0)], Some(2.0), Some(7.0))];
    assert!(recommend_speech_models(&ms, &[], acc).is_empty());
    assert!(recommend_speech_models(&ms, &["ja"], acc).is_empty());
    assert!(recommend_speech_models(&ms, &["en"], None).is_empty());
    let mut falta_precisao = m("missing-accuracy", &[("en", 1.0)], Some(1.0), Some(1.0));
    falta_precisao.languages = vec!["en".into(), "de".into()];
    assert!(recommend_speech_models(&[m("missing-speed", &[("en", 1.0), ("de", 1.0)], None, Some(1.0)), falta_precisao], &["en", "de"], acc).is_empty());
    assert_eq!(recommend_speech_models(&[m("no-cpu", &[("en", 1.0)], Some(1.0), None)], &["en"], acc), p(&[("no-cpu", Recommended)]));
    assert!(recommend_speech_models(&[m("no-cpu", &[("en", 1.0)], Some(1.0), None)], &["en"], Some(Tier::Cpu)).is_empty());
    assert_eq!(recommend_speech_models(&[m("cpu-only", &[("en", 1.0)], None, Some(2.0))], &["en"], Some(Tier::Cpu)), p(&[("cpu-only", Recommended)]));
    assert_eq!(recommend_speech_models(&[m("poor", &[("en", 25.0)], Some(1.0), Some(1.0)), m("slow", &[("en", 4.0)], Some(12.0), Some(20.0))], &["en"], acc), p(&[("slow", Recommended)]));
    assert_eq!(recommend_speech_models(&[m("worse", &[("en", 30.0), ("de", 40.0)], Some(1.0), Some(1.0)), m("least-poor", &[("en", 29.0), ("de", 30.0)], Some(20.0), Some(40.0))], &["en", "de"], acc), p(&[("least-poor", Recommended)]));
    assert_eq!(recommend_speech_models(&[m("zero", &[("en", 0.0), ("de", 0.0)], Some(1.0), Some(1.0))], &["en", "de"], acc), p(&[("zero", Recommended)]));
    let auto = RecModel { languages: vec!["en".into(), "pt".into()], supports_language_detection: true, ..Default::default() };
    assert_eq!(effective_speech_language(&auto, "pt"), "pt");
    assert_eq!(effective_speech_language(&auto, "ja"), "auto");
    assert!(CLOUD_SPEECH_LANGUAGES.contains(&"pt"));
}
