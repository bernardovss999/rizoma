// `t3.json` aceita comentário, vírgula sobrando e URL dentro do bloco.
use crate::contratos::arquivo_t3::parse_t3_project_file;
use crate::contratos::json_leniente::extract_json_object;

#[test]
fn le_jsonc_do_projeto() {
    let decoded = parse_t3_project_file(
        "{\n      // team scripts\n      \"iconPath\": \"assets/logo.svg\",\n      \"scripts\": [\n        { \"name\": \"Dev\", \"command\": \"pnpm dev\", \"stopOnSettle\": true, },\n      ],\n    }",
    )
    .unwrap();
    assert_eq!(decoded["iconPath"], "assets/logo.svg");
    assert_eq!(decoded["scripts"][0]["name"], "Dev");
    assert_eq!(decoded["scripts"][0]["command"], "pnpm dev");
    assert_eq!(decoded["scripts"][0]["stopOnSettle"], true);
    assert_eq!(
        parse_t3_project_file("{\n        /* See https://t3.codes/schema/t3.json */\n        \"defaultThreadEnvMode\": \"worktree\"\n      }").unwrap()["defaultThreadEnvMode"],
        "worktree"
    );
    assert_eq!(extract_json_object("antes {\"a\": 1} depois"), "{\"a\": 1}");
    assert!(parse_t3_project_file("{ \"scripts\": [ { \"name\": \" \", \"command\": \"x\" } ] }").is_none());
}
