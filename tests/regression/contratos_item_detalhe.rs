// Detalhe do item do registro de trabalho: texto JSON, imagens com e sem prévia, campos estruturados, números que não podem ser reformatados, embrulho de app MCP, linhas da chamada e se o item tem detalhe (porte de itemDetail.test.ts e JSON do JS).
use crate::contratos::item_detalhe::*;
use crate::contratos::json_js;
use serde_json::{json, Value};

fn tool_item(output: Value) -> Value {
    json!({
        "id": "images", "threadId": "thread", "status": "completed", "updatedAt": "2026-10-01T00:00:00.000Z",
        "type": "dynamic_tool", "toolName": "screenshots", "input": {}, "output": output
    })
}

#[test]
fn classifica_texto_json() {
    for (t, esperado) in [
        (r#"{"screenshot":{"mimeType":"image/png"}}"#, true),
        (r#"[{"threadId":"thread-1"}]"#, true),
        ("{\n\n  \"status\": \"completed\"\n}", true),
        ("{\n  \"count\": 1\n}\n\n{\n  \"count\": 2\n}", true),
        ("false", true),
        ("null", true),
        ("42", true),
        (r#""completed""#, true),
        (r#"{"partial":"#, false),
        ("{\"count\":1}\n\nFinished.", false),
        ("No output.", false),
        ("", false),
    ] {
        assert_eq!(is_json_tool_text(t), esperado, "{t:?}");
    }
}

#[test]
fn campos_estruturados_ao_lado_do_conteudo() {
    for shape in ["image-only", "summary", "json"] {
        let mut content = vec![json!({"type": "image", "mimeType": "image/png"})];
        if shape != "image-only" {
            content.push(json!({"type": "text", "text": if shape == "summary" { "Sunny" } else { "{\"temp\":21}" }}));
        }
        // Chaves em ordem alfabética: o serde_json do projeto não preserva a ordem do texto.
        for structured in [json!({"temp": 21}), json!({"temp": 21, "text": "Sunny", "type": "text"}), json!({"content": [{"type": "text", "text": "Sunny"}], "temp": 21})] {
            let item = tool_item(json!({"structuredContent": structured, "content": content}));
            assert_eq!(turn_item_output_text(&item), Some(json_js::stringify_value_pretty(&structured)), "{shape}");
            assert_eq!(turn_item_output_images(&item).len(), 1);
        }
        for structured in [Value::Null, json!({}), json!([]), json!("")] {
            let item = tool_item(json!({"structuredContent": structured, "content": [{"type": "text", "text": "Sunny"}]}));
            assert_eq!(turn_item_output_text(&item).as_deref(), Some("Sunny"));
        }
        let item = tool_item(json!({"content": [{"type": "text", "text": "File contents"}], "structuredContent": {"path": "read.ts", "ready": true}}));
        assert_eq!(turn_item_output_text(&item).as_deref(), Some("File contents"));
    }
}

#[test]
fn marcadores_para_imagens_alem_das_servidas() {
    for shape in ["array", "content", "structured"] {
        let image = json!({"type": "image", "mimeType": "image/png"});
        let wrap = |content: Vec<Value>| match shape {
            "array" => Value::Array(content),
            "structured" => json!({"content": content, "structuredContent": {"temp": 21}}),
            _ => json!({"content": content}),
        };
        let blocks: Vec<Value> = (0..8).map(|_| image.clone()).collect();
        let within = tool_item(wrap(blocks.clone()));
        assert_eq!(turn_item_output_text(&within), if shape == "structured" { Some("{\n  \"temp\": 21\n}".to_string()) } else { None }, "{shape}");
        assert_eq!(turn_item_output_images(&within).len(), 8);
        let mut mais = blocks.clone();
        mais.push(json!({"type": "text", "text": "Two additional screenshots:"}));
        mais.push(json!({"type": "image", "mimeType": "image/png", "sizeBytes": 100}));
        mais.push(json!({"type": "image", "source": {"type": "base64", "media_type": "image/jpeg"}}));
        let overflow = tool_item(wrap(mais));
        assert_eq!(turn_item_output_images(&overflow).len(), 8);
        let cabeca = if shape == "structured" { "{\n  \"temp\": 21\n}" } else { "Two additional screenshots:" };
        assert_eq!(turn_item_output_text(&overflow), Some(format!("{cabeca}\n[image]\n[image]")), "{shape}");
    }
}

#[test]
fn numero_que_mudaria_fica_como_veio() {
    for t in [r#"{"id":1234567890123456789,"name":"x"}"#, "{\"id\":1}\n{\"id\":-9007199254740993}", r#"{"id":9.007199254740993e15}"#, r#"{"id":1e309}"#] {
        assert_eq!(turn_item_output_text(&tool_item(json!({"content": [{"type": "text", "text": t}]}))).as_deref(), Some(t));
    }
    assert_eq!(
        turn_item_output_text(&tool_item(json!({"content": [{"type": "text", "text": r#"{"id":42,"note":"12345678901234567890"}"#}]}))).as_deref(),
        Some("{\n  \"id\": 42,\n  \"note\": \"12345678901234567890\"\n}")
    );
    assert_eq!(
        turn_item_output_text(&tool_item(json!({"content": [{"type": "text", "text": r#"{"ratio":0.1234567890123456789}"#}]}))).as_deref(),
        Some("{\n  \"ratio\": 0.12345678901234568\n}")
    );
    // Várias linhas JSON viram documentos separados por linha em branco, na ordem do texto.
    assert_eq!(
        turn_item_output_text(&tool_item(json!({"content": [{"type": "text", "text": "{\"b\":1,\"a\":2}\n{\"2\":0,\"1\":0}"}]}))).as_deref(),
        Some("{\n  \"b\": 1,\n  \"a\": 2\n}\n\n{\n  \"1\": 0,\n  \"2\": 0\n}")
    );
}

#[test]
fn app_mcp_mostra_o_resultado_e_marca_imagens() {
    let text = "Notice\nview\tcount\n/home\t42";
    let app = json!({"attachmentId": "app-html", "server": "repro", "tool": "x", "resourceUri": "ui://repro/x"});
    let item = tool_item(json!({"t3McpApp": app, "result": {"content": [{"type": "text", "text": text}]}}));
    assert_eq!(turn_item_output_text(&item).as_deref(), Some(text));
    let item = tool_item(json!({"t3McpApp": app, "result": {
        "content": [{"type": "text", "text": "chart"}, {"type": "image", "mimeType": "image/png", "data": "iVBORw0KGgo="}],
        "_meta": {"ui/resourceUri": "ui://repro/chart"}
    }}));
    assert_eq!(turn_item_output_text(&item).as_deref(), Some("chart\n[image]"));
    let item = tool_item(json!({"t3McpApp": app, "result": [{"type": "text", "text": "chart"}, {"type": "image", "mimeType": "image/png"}]}));
    assert_eq!(turn_item_output_text(&item).as_deref(), Some("chart\n[image]"));
}

#[test]
fn linhas_da_chamada_e_busca_de_detalhe() {
    assert_eq!(tool_call_lines(Some("  ls -la "), None).command.as_deref(), Some("ls -la"));
    assert_eq!(tool_call_lines(Some("  "), None).command, None);
    let l = tool_call_lines(None, Some(&json!({"path": "a.rs", "clear": "", "n": 3, "x": null})));
    let args = l.args.unwrap();
    assert!(args.contains(&("path".into(), "a.rs".into())));
    assert!(args.contains(&("clear".into(), "\"\"".into())));
    assert!(args.contains(&("n".into(), "3".into())));
    assert!(args.contains(&("x".into(), "null".into())));
    let resumo = json!({"truncated": true, "summary": "grande"});
    assert_eq!(tool_call_lines(None, Some(&resumo)).args, None);
    assert!(turn_item_needs_detail_fetch(&json!({"type": "dynamic_tool", "input": resumo})));
    assert!(turn_item_needs_detail_fetch(&json!({"type": "command_execution", "outputOmitted": true})));
    assert!(!turn_item_needs_detail_fetch(&json!({"type": "reasoning", "outputOmitted": true})));
    assert_eq!(turn_item_detail_revision(&json!({"status": "running", "updatedAt": "t"})), "live");
    assert_eq!(turn_item_detail_revision(&json!({"status": "completed", "updatedAt": "2026-10-01T00:00:00.000Z"})), "2026-10-01T00:00:00.000Z");
}

#[test]
fn saida_de_busca_e_comando() {
    let fs = json!({"type": "file_search", "results": [{"fileName": "a.rs", "line": 3, "preview": " fn a() "}, {"fileName": "b.rs"}]});
    assert_eq!(turn_item_output_text(&fs).as_deref(), Some("a.rs:3\nfn a()\nb.rs"));
    let ws = json!({"type": "web_search", "results": [{"title": "T", "url": "https://x", "snippet": "s"}, {"url": "https://y"}]});
    assert_eq!(turn_item_output_text(&ws).as_deref(), Some("T\nhttps://x\ns\n\nhttps://y"));
    let cmd = json!({"type": "command_execution", "input": "ls", "output": "  ", "updatedAt": "2026-11-01T00:00:00Z"});
    assert_eq!(turn_item_output_text(&cmd), None);
    let cmd = json!({"type": "command_execution", "input": "ls", "output": "a\n", "updatedAt": "2026-11-01T00:00:00Z"});
    assert_eq!(turn_item_output_text(&cmd).as_deref(), Some("a\n"));
}

#[test]
fn tem_detalhe_por_tipo() {
    assert!(turn_item_has_detail(&json!({"type": "reasoning", "text": "x"})));
    assert!(!turn_item_has_detail(&json!({"type": "reasoning", "text": " "})));
    assert!(turn_item_has_detail(&json!({"type": "command_execution", "input": "", "exitCode": 1})));
    assert!(!turn_item_has_detail(&json!({"type": "command_execution", "input": "", "exitCode": 0})));
    assert!(turn_item_has_detail(&json!({"type": "checkpoint"})));
    assert!(turn_item_has_detail(&json!({"type": "dynamic_tool", "input": {"a": 1}})));
    assert!(!turn_item_has_detail(&json!({"type": "dynamic_tool", "input": {}})));
    assert!(turn_item_has_detail(&json!({"type": "error", "failure": {"message": "boom"}})));
    assert!(turn_item_has_detail(&json!({"type": "subagent", "childThreadId": "c"})));
    assert!(!turn_item_has_detail(&json!({"type": "subagent", "childThreadId": null})));
    assert!(!turn_item_has_detail(&json!({"type": "outro"})));
}

#[test]
fn numeros_e_texto_como_no_javascript() {
    for (v, t) in [(1e21, "1e+21"), (1e-7, "1e-7"), (0.1, "0.1"), (100.0, "100"), (123456789012.5, "123456789012.5"), (1.5e-10, "1.5e-10"), (-2.0, "-2"), (0.000001, "0.000001")] {
        assert_eq!(json_js::js_number_to_string(v), t);
    }
    let v = json_js::parse("{\"z\":1,\"10\":2,\"a\":[1.50,1E2,\"\\u00e9\\n\"],\"z\":3}").unwrap();
    assert_eq!(json_js::stringify_pretty(&v), "{\n  \"10\": 2,\n  \"z\": 3,\n  \"a\": [\n    1.5,\n    100,\n    \"é\\n\"\n  ]\n}");
    assert!(json_js::parse("[1,]").is_none());
    assert!(json_js::parse("01").is_none());
}
