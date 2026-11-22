// O clipboard do compositor guarda o HTML e descarta registro que não decodifica.
use serde_json::json;

use crate::contratos::area_transferencia::{
    decode_composer_context_clipboard_html, decode_composer_context_fragment, encode_composer_context_clipboard_html,
    encode_composer_context_fragment, CLIPBOARD_MIME,
};

#[test]
fn html_rico_e_registro_quebrado() {
    let fragment = encode_composer_context_fragment(&json!({
        "version": 1,
        "source": { "environmentId": "env" },
        "records": []
    }))
    .unwrap();
    let rich = "<p><strong>Important</strong> <a href=\"https://example.com\">link</a></p>";
    let html = encode_composer_context_clipboard_html("Important link", &fragment, Some(rich));
    assert!(html.contains(rich));
    assert_eq!(decode_composer_context_clipboard_html(Some(&html)).unwrap()["source"]["environmentId"], "env");

    let raw = json!({
        "version": 1,
        "source": { "environmentId": "env-1" },
        "records": [{
            "version": 1,
            "kind": "terminal",
            "contextId": "terminal",
            "label": "Build \"failure\"",
            "terminalId": "main",
            "terminalLabel": "Main",
            "lineStart": 1,
            "lineEnd": 1,
            "text": "<script> & café"
        }]
    });
    let raw_text = serde_json::to_string(&raw).unwrap();
    let html = encode_composer_context_clipboard_html("<script> & café", &raw_text, None);
    assert!(html.contains("&lt;script&gt; &amp; café"));
    assert!(!html.contains("<script>"));
    assert_eq!(decode_composer_context_clipboard_html(Some(&html)).unwrap()["records"][0]["text"], "<script> & café");
    assert!(decode_composer_context_clipboard_html(Some("<pre data-t3-context-fragment=\"%ZZ\">bad</pre>")).is_none());
    assert!(decode_composer_context_clipboard_html(Some("<p>Ordinary clipboard</p>")).is_none());

    let encoded = encode_composer_context_fragment(&json!({
        "version": 1,
        "source": { "environmentId": "env-1", "threadId": "thread-1" },
        "records": [
            { "version": 1, "contextId": "ctx-1", "kind": "skill", "label": "$x", "name": "x" },
            { "version": 1, "contextId": "ctx-2", "kind": "image", "label": "bad" }
        ]
    }))
    .unwrap();
    let decoded = decode_composer_context_fragment(Some(&encoded)).unwrap();
    assert_eq!(decoded["source"]["threadId"], "thread-1");
    assert_eq!(decoded["records"][0]["contextId"], "ctx-1");
    assert_eq!(decoded["records"].as_array().unwrap().len(), 1);
    assert!(decode_composer_context_fragment(None).is_none());
    assert!(decode_composer_context_fragment(Some("not json")).is_none());
    assert!(decode_composer_context_fragment(Some(r#"{"version":2,"source":{"environmentId":"e"},"records":[]}"#)).is_none());
    assert!(CLIPBOARD_MIME.starts_with("web application/"));
}
