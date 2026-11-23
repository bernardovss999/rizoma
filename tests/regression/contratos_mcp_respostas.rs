// Cargas de resposta HTTP de MCP: SSE partido em qualquer byte, eventos grandes e tipo de mídia (porte do mcpResponsePayloads.test.ts).
use crate::contratos::mcp_respostas::*;
use serde_json::json;

#[test]
fn sse_com_quebras_partidas_em_qualquer_byte() {
    for sep in ["\n\n", "\r\r", "\r\n\r\n", "\r\n\n", "\n\r", "\n\r\n", "\r\r\n", "\r\n\r"] {
        for linha in ["\n", "\r", "\r\n"] {
            let texto = format!(
                ": keep-alive{sep}data: {{\"id\":1,{linha}data: \"result\":{{\"text\":\"café😀\"}}}}{sep}data: {{\"id\":2,\"result\":{{}}}}\n\ndata: {{\"id\":3}}"
            );
            let b = texto.as_bytes();
            for corte in 0..=b.len() {
                let r = response_payloads(200, Some("text/event-stream"), &[&b[..corte], &b[corte..]]).unwrap();
                assert_eq!(r, vec![json!({"id": 1, "result": {"text": "café😀"}}), json!({"id": 2, "result": {}})], "{sep:?} {linha:?} {corte}");
            }
        }
        let mut l = LeitorSse::default();
        assert_eq!(l.alimenta(format!("data: {{\"id\":4}}{sep}").as_bytes()), vec!["{\"id\":4}".to_owned()]);
    }
}

#[test]
fn sse_de_varios_megabytes_em_pedacos_pequenos_e_tipo_de_midia() {
    let texto = "x".repeat(2 * 1024 * 1024);
    let corpo = format!("data: {}\n\n", json!({"id": 1, "result": {"text": texto}}));
    let pedacos: Vec<&[u8]> = corpo.as_bytes().chunks(4096).collect();
    assert_eq!(response_payloads(200, Some("text/event-stream"), &pedacos).unwrap(), vec![json!({"id": 1, "result": {"text": texto}})]);
    assert_eq!(response_payloads(200, Some("Text/Event-Stream; charset=utf-8"), &[b"data: {\"id\":1}\n\n"]).unwrap(), vec![json!({"id": 1})]);
    let j = br#"{"jsonrpc":"2.0","id":1,"result":{}}"#;
    assert_eq!(
        response_payloads(200, Some("application/json; profile=\"https://example.com/Text/Event-Stream\""), &[j]).unwrap(),
        vec![json!({"jsonrpc": "2.0", "id": 1, "result": {}})]
    );
    assert_eq!(response_payloads(202, Some("application/json"), &[j]).unwrap(), Vec::<serde_json::Value>::new());
    assert_eq!(response_payloads(204, None, &[]).unwrap(), Vec::<serde_json::Value>::new());
    assert_eq!(response_payloads(200, Some("application/json"), &[b"  \n"]).unwrap(), Vec::<serde_json::Value>::new());
    assert!(response_payloads(200, Some("application/json"), &[b"{oops"]).is_err());
    assert!(response_payloads(200, Some("text/event-stream"), &[b"data: {oops\n\n"]).is_err());
}
