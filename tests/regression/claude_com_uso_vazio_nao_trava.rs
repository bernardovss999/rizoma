// Quadros de uso vazios ou parciais do stream do Claude (proxies) não travam nem inventam contexto (T3 #40804).
use crate::sessions::{parse_claude_line, Event};

#[test]
fn uso_vazio_e_parcial_sao_aceitos() {
    let vazio = r#"{"type":"assistant","message":{"id":"msg_1","model":"claude","content":[{"type":"text","text":"oi"}],"usage":{}}}"#;
    let ev = parse_claude_line(vazio);
    assert!(!ev.iter().any(|e| matches!(e, Event::Context { .. })), "uso vazio não vira contexto");
    let parcial = r#"{"type":"assistant","message":{"id":"msg_2","model":"claude","content":[],"usage":{"input_tokens":12345}}}"#;
    assert!(parse_claude_line(parcial).iter().any(|e| matches!(e, Event::Context { used: 12345, .. })));
    let negativo = r#"{"type":"result","subtype":"success","result":"ok","usage":{"input_tokens":-3,"output_tokens":"x"}}"#;
    assert!(parse_claude_line(negativo).iter().any(|e| matches!(e, Event::Usage { input_tokens: 0, output_tokens: 0, .. })), "negativo ou inválido conta zero");
}
