//! O Grok headless precisa entrar no motor: `streaming-json` virava linha ignorada e o destino não existia.
use crate::sessions::{self, Access, Event, Provider, Request};

#[test]
fn fixture_real_do_streaming_json_vira_eventos() {
    let fixture = include_str!("../fixtures/grok-streaming.jsonl");
    let mut events = Vec::new();
    for line in fixture.lines().take(6) {
        events.extend(sessions::parse_grok_line(line));
    }
    assert!(events.iter().any(|e| matches!(e, Event::Text(t) if t == "ok")));
    assert!(matches!(events.last(), Some(Event::Done { ok: true, .. })));
    let mut req = Request::new(Provider::Grok, "grok.exe".into(), "oi", std::env::temp_dir());
    req.access = Access::ReadOnly;
    req.effort = Some("low".into());
    let args: Vec<String> = sessions::build_args(&req).iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert!(args.windows(2).any(|w| w[0] == "--output-format" && w[1] == "streaming-json"));
    assert!(args.windows(2).any(|w| w[0] == "--effort" && w[1] == "low"));
    assert!(args.windows(2).any(|w| w[0] == "-m" && w[1] == "grok-4.7"));
}
