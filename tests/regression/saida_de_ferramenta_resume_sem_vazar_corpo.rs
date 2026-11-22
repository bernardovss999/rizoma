// Saída de ferramenta: o resumo guarda só ids, contagens e falha; texto de falha, imagens raster e teto de blocos seguem o T3.
use crate::contratos::saida_ferramenta::*;
use serde_json::{Value, json};

fn compact(v: Value) -> Option<Value> {
    compact_dynamic_tool_output(&v).map(Value::Object)
}

#[test]
fn ids_atravessam_os_envelopes_do_mcp() {
    let meta = json!({"threadId": "thread-1", "messageId": "message-1"});
    let text = json!({"threadId": "thread-1", "messageId": "message-1", "response": "Private response body"}).to_string();
    for value in [
        json!({"threadId": "thread-1", "messageId": "message-1", "response": "Private response body"}),
        json!({"structuredContent": serde_json::from_str::<Value>(&text).unwrap(), "content": "Ignored alternative body"}),
        json!([{"type": "text", "text": text}]),
        json!({"content": [{"text": {"text": text}}], "isError": false}),
        json!(text),
    ] {
        assert_eq!(compact(value), Some(meta.clone()));
    }
}

#[test]
fn send_to_user_respeita_o_limite_em_caracteres_de_3_bytes() {
    let longest = "界".repeat(SEND_TO_USER_MAX_LENGTH);
    for sent in ["Draft:\n\n> Hi Sam,".to_string(), longest.clone()] {
        let text = json!({"sentMessage": sent, "message": "Shown to the user."}).to_string();
        assert_eq!(compact(json!([{"type": "text", "text": text}])), Some(json!({"sentMessage": sent})));
    }
    assert_eq!(compact(json!({"sentMessage": format!("{longest}界")})), None);
    let output = json!(json!({"sentMessage": "Draft", "message": "Shown to the user."}).to_string());
    assert_eq!(sent_message_from_tool_item(Some("execute"), &output), Some("Draft".into()));
    assert_eq!(sent_message_from_tool_item(Some("outra"), &output), None);
}

#[test]
fn thread_aninhada_e_ids_escalares_sem_corpo() {
    let out = json!({
        "thread": {"threadId": "thread-1", "messages": ["Private message"]},
        "taskId": "task-1", "scheduledTaskId": "scheduled-1", "status": "failed",
        "summary": "A child failed; the tool itself succeeded.",
        "unlinked": [{"repository": "acme/app"}], "unlinkedCount": 1, "linkedCount": 2
    });
    assert_eq!(
        compact(out),
        Some(json!({"thread": {"threadId": "thread-1"}, "taskId": "task-1", "scheduledTaskId": "scheduled-1", "linkedCount": 2, "unlinkedCount": 1}))
    );
}

#[test]
fn falha_explicita_fica_sem_o_texto_do_erro() {
    for failure in [json!({"isError": true}), json!({"is_error": true}), json!({"_tag": "OrchestratorMcpFailure"}), json!({"error": {"message": "Private error"}})] {
        let mut v = failure;
        v["structuredContent"] = json!({"threadId": "thread-1", "error": "Private details"});
        assert_eq!(compact(v), Some(json!({"isError": true, "threadId": "thread-1"})));
    }
    assert_eq!(compact(json!("Private plain text")), None);
    assert_eq!(compact(json!({"result": {"body": "Private result"}})), None);
}

#[test]
fn primeiro_dado_vale_e_as_falhas_se_combinam() {
    let first = json!({"threadId": "first"}).to_string();
    let second = json!({"threadId": "second", "isError": true, "error": "Private error"}).to_string();
    assert_eq!(compact(json!([{"text": first}, {"text": second}])), Some(json!({"threadId": "first", "isError": true})));
    assert_eq!(compact(json!([{"text": "{}"}, {"text": json!({"threadId": "second"}).to_string()}])), None);
}

#[test]
fn lote_de_threads_completo_ou_nada() {
    assert_eq!(
        compact(json!({"threads": [
            {"threadId": "created", "status": "running", "messages": ["Private message"]},
            {"threadId": "reverted", "status": "rolled_back", "error": "Private error"},
            {"status": "rolled_back"}
        ]})),
        Some(json!({"threads": [{"threadId": "created"}, {"threadId": "reverted", "status": "rolled_back"}, {"status": "rolled_back"}]}))
    );
    assert_eq!(compact(json!({"threadId": "reverted", "status": "rolled_back"})), Some(json!({"threadId": "reverted", "status": "rolled_back"})));
    assert_eq!(compact(json!({"threads": []})), Some(json!({"threads": []})));
    let many: Vec<Value> = (0..101).map(|i| json!({"threadId": format!("thread-{i}")})).collect();
    let long_ids: Vec<Value> = (0..100).map(|i| json!({"threadId": format!("{i}").chars().chain(std::iter::repeat('x')).take(256).collect::<String>()})).collect();
    for threads in [json!([{"threadId": "known"}, {"title": "No confirmed ID"}]), json!(many), json!(long_ids), json!([{"threadId": "x".repeat(257)}])] {
        let out = compact(json!({"threadId": "must-not-be-counted-as-one", "status": "rolled_back", "taskId": "task-1", "threads": threads}));
        assert_eq!(out, Some(json!({"taskId": "task-1"})));
    }
    let batch = json!({"threads": (0..100).map(|i| json!({"threadId": format!("00000000-0000-4000-8000-{i:012}")})).collect::<Vec<_>>()});
    let out = compact(batch.clone()).unwrap();
    assert_eq!(out, batch);
    assert!(serde_json::to_string(&out).unwrap().len() <= 8_192);
}

#[test]
fn leitura_tem_orcamento_e_preserva_a_marca_de_falha_externa() {
    let oversized = json!({"threadId": "hidden", "body": "😄".repeat(5_000)}).to_string();
    let many: Vec<Value> = (0..33).map(|_| json!({"text": json!({"threadId": "hidden"}).to_string()})).collect();
    for content in [json!("x".repeat(1_000_000)), json!(oversized), json!(many), json!({"content": {"content": {"content": {"content": {"threadId": "too-deep"}}}}})] {
        assert_eq!(compact(json!({"isError": true, "content": content})), Some(json!({"isError": true})));
    }
    assert_eq!(compact(json!({"threadId": "known", "body": "x".repeat(1_000_000)})), Some(json!({"threadId": "known"})));
}

#[test]
fn frases_de_falha_de_comando() {
    for text in [
        "FILE NOT FOUND", "No files found", "ENOENT", "No such file or directory", "CommandNotFoundException", "command not found",
        "Cannot find path 'a' because it does not exist", "The term 'example' is not recognized", "is not recognized as the name of a cmdlet",
        "A parameter cannot be found that matches parameter name", "<exited with exit code 2>", "Exited with exit code 1", "exit code: 127",
        "clean exit first, then ExIt CoDe: 3",
    ] {
        assert!(tool_output_indicates_failure(text), "{text}");
    }
    for text in ["Done", "exit code: 0", "Exited with exit code 0", "cannot find path", "is not recognized", "exit", "not found", "the path cannot be found"] {
        assert!(!tool_output_indicates_failure(text), "{text}");
    }
}

#[test]
fn codigo_de_saida_vence_o_texto() {
    assert!(!command_indicates_failure(Some(0), Some(true), Some("ENOENT")));
    assert!(command_indicates_failure(Some(2), None, Some("ok")));
    assert!(command_indicates_failure(None, Some(true), None));
    assert!(command_indicates_failure(None, None, Some("ENOENT")));
    assert!(!command_indicates_failure(None, None, Some("ok")));
}

#[test]
fn imagens_raster_em_cada_lugar_e_em_ordem() {
    let mcp = json!({"type": "image", "data": "AAAA", "mimeType": "image/png"});
    let claude = json!({"type": "image", "source": {"type": "base64", "media_type": "image/JPEG", "data": "BBBB"}});
    let text = json!({"type": "text", "text": "{}"});
    let img = |m: &str, d: &str| ToolOutputImage { mime_type: m.into(), data: Some(d.into()) };
    assert_eq!(tool_output_images(&json!({"content": [text.clone(), claude, mcp.clone()]})), vec![img("image/jpeg", "BBBB"), img("image/png", "AAAA")]);
    assert_eq!(tool_output_images(&json!([mcp.clone()])), vec![img("image/png", "AAAA")]);
    assert_eq!(tool_output_images(&mcp), vec![img("image/png", "AAAA")]);
    let structured = json!({"screenshot": {"mimeType": "image/png", "width": 728, "height": 354}});
    let content = json!([text.clone(), mcp.clone()]);
    let out = mcp_tool_result_output(Some(&content), Some(&structured)).unwrap();
    assert_eq!(tool_output_images(&out), vec![img("image/png", "AAAA")]);
    assert_eq!(out, json!({"content": content, "structuredContent": structured}));
    let only_text = json!([text.clone()]);
    assert_eq!(mcp_tool_result_output(Some(&only_text), Some(&structured)), Some(structured.clone()));
    assert_eq!(mcp_tool_result_output(Some(&content), None), Some(content.clone()));
    assert_eq!(mcp_tool_result_output(Some(&only_text), Some(&json!({}))), Some(only_text.clone()));
    assert_eq!(mcp_tool_result_output(Some(&only_text), Some(&json!([]))), Some(only_text));
}

#[test]
fn tipos_que_o_servidor_nao_serve_inline_ficam_de_fora() {
    let mcp = json!({"type": "image", "data": "AAAA", "mimeType": "image/png"});
    let mut svg = mcp.clone();
    svg["mimeType"] = json!("image/svg+xml");
    let mut html = mcp.clone();
    html["mimeType"] = json!("text/html");
    let url = json!({"type": "image", "source": {"type": "url", "url": "https://example.com/a.png"}});
    assert!(tool_output_images(&json!([svg, html, url])).is_empty());
}

#[test]
fn para_nas_primeiras_imagens_e_tira_os_dados() {
    let mcp = json!({"type": "image", "data": "AAAA", "mimeType": "image/png"});
    let many = Value::Array((0..10_000).map(|_| mcp.clone()).collect());
    assert_eq!(tool_output_images(&many).len(), MAX_TOOL_OUTPUT_IMAGES);
    assert_eq!(omit_tool_output_image_data(&json!([mcp])), json!([{"type": "image", "mimeType": "image/png"}]));
    assert_eq!(MAX_TOOL_OUTPUT_IMAGE_BASE64_LENGTH, 13_981_016);
}
