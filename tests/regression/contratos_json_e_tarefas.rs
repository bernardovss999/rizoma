// JSON leniente (comentários, vírgula final, objeto no meio do texto), arquivo t3.json e marca de tarefa do markdown (porte do schemaJson.test.ts, t3ProjectFile.test.ts e markdownTaskList.test.ts).
use crate::contratos::arquivo_t3::parse_t3_project_file;
use crate::contratos::json_leniente::lenient_json;
use serde_json::json;

#[test]
fn comentarios_e_virgula_final_com_qualquer_fim_de_linha() {
    let base = "{\n        // Comments are valid in settings files.\n        \"enabled\": /* See \"https://example.com/config\" // still in the block */ true,\n        \"values\": [1, 2,],\n      }";
    for eol in ["\n", "\r\n", "\r"] {
        assert_eq!(lenient_json(&base.replace('\n', eol)).unwrap(), json!({"enabled": true, "values": [1, 2]}), "{eol:?}");
    }
    assert_eq!(lenient_json("\"1/* https://example.com */2\"").unwrap(), json!("1/* https://example.com */2"));
    assert_eq!(lenient_json("{\"note\":\"a,]\"}").unwrap(), json!({"note": "a,]"}));
    assert_eq!(lenient_json("{\"list\":[\"x,}\"]}").unwrap(), json!({"list": ["x,}"]}));
    assert_eq!(lenient_json("{\"values\":[1, 2,],}").unwrap(), json!({"values": [1, 2]}));
    assert_eq!(lenient_json("{\n\"enabled\":true,// comment\r\"values\":[1,2],\n}").unwrap(), json!({"enabled": true, "values": [1, 2]}));
}

#[test]
fn arquivo_t3_json_leniente() {
    let d = parse_t3_project_file("{\n      // team scripts\n      \"iconPath\": \"assets/logo.svg\",\n      \"scripts\": [\n        { \"name\": \"Dev\", \"command\": \"pnpm dev\", \"stopOnSettle\": true, },\n      ],\n    }").unwrap();
    assert_eq!(d["iconPath"], "assets/logo.svg");
    assert_eq!(d["scripts"][0], json!({"name": "Dev", "command": "pnpm dev", "stopOnSettle": true}));
    let w = parse_t3_project_file("{\n        /* See https://t3.codes/schema/t3.json */\n        \"defaultThreadEnvMode\": \"worktree\"\n      }").unwrap();
    assert_eq!(w, json!({"defaultThreadEnvMode": "worktree"}));
}

