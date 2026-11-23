// JSON leniente (comentários, vírgula final, objeto no meio do texto), arquivo t3.json e marca de tarefa do markdown (porte do schemaJson.test.ts, t3ProjectFile.test.ts e markdownTaskList.test.ts).
use crate::contratos::arquivo_t3::parse_t3_project_file;
use crate::contratos::json_leniente::{extract_json_object, lenient_json};
use crate::contratos::tarefa_markdown::{set_markdown_task_checked, task_list_marker_offset};
use serde_json::json;

#[test]
fn extrai_objeto_equilibrado_do_texto() {
    let texto = "Sure, here is the JSON:\n```json\n{\n  \"subject\": \"Update README\",\n  \"body\": \"\"\n}\n```\nDone.";
    assert_eq!(extract_json_object(texto), "{\n  \"subject\": \"Update README\",\n  \"body\": \"\"\n}");
    assert_eq!(extract_json_object("prefix {\"message\":\"literal } brace\",\"nested\":{\"ok\":true}} suffix"), "{\"message\":\"literal } brace\",\"nested\":{\"ok\":true}}");
}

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

#[test]
fn marca_de_tarefa_alterna_e_ignora_deslocamento_velho() {
    let md = "- [ ] First\n- [x] Second\n";
    assert_eq!(set_markdown_task_checked(md, 2, true), "- [x] First\n- [x] Second\n");
    assert_eq!(set_markdown_task_checked(md, 14, false), "- [ ] First\n- [ ] Second\n");
    assert_eq!(set_markdown_task_checked("1. [X] Ordered\n", 3, false), "1. [ ] Ordered\n");
    assert_eq!(set_markdown_task_checked(md, 0, true), md);
    assert_eq!(set_markdown_task_checked(md, 200, true), md);
    assert_eq!(task_list_marker_offset(md, 12), Some(14));
    assert_eq!(task_list_marker_offset("  1) [ ] x", 0), Some(5));
    assert_eq!(task_list_marker_offset("texto [ ]", 0), None);
}

#[test]
fn trampolim_do_env_e_sonda_do_chdir() {
    use crate::contratos::trampolim_env::*;
    assert_eq!(env_trampoline("git", &["status"], Some("/repo")), Some((ENV_BIN.to_string(), vec!["-C".into(), "/repo".into(), "--".into(), "git".into(), "status".into()])));
    assert_eq!(env_trampoline("A=1", &[], None), None);
    assert_eq!(env_trampoline("-", &[], None), None);
    let a = supports_env_chdir();
    assert_eq!(a, supports_env_chdir());
    if !std::path::Path::new(ENV_BIN).exists() {
        assert!(!a);
    }
}
