// Apresentação guardada da ferramenta: superfície, origem "Computer Use", ícone e imagem vista (porte do toolPresentation.test.ts).
use crate::contratos::apresentacao_ferramenta::*;
use serde_json::json;

#[test]
fn apresentacao_guardada_da_ferramenta() {
    let item = json!({"type": "dynamic_tool", "toolName": "js", "input": {"code": "await sky.get_app_state(app);"}});
    let cu = json!({"key": "computer-use", "name": "Computer Use", "kind": "computer"});
    assert_eq!(extract_tool_activity_presentation(&item), json!({"toolSurface": "computer", "toolSource": cu}));
    let mut b = item.clone();
    b["toolSurface"] = json!("browser");
    assert_eq!(extract_tool_activity_presentation(&b), json!({"toolSurface": "browser"}));
    let mut f = item.clone();
    f["input"] = json!({"code": "await fs.readFile(path);"});
    assert_eq!(extract_tool_activity_presentation(&f), json!({}));
    let fonte = json!({"key": "mcp:node_repl", "name": "node repl", "kind": "integration"});
    let falhou = json!({"type": "dynamic_tool", "toolName": "node_repl.js", "title": "js", "status": "failed", "toolSource": fonte,
        "input": {"title": "Restrict", "code": "await sky.type_text({app:'T3',text:'x'});"}});
    assert_eq!(extract_tool_activity_presentation(&falhou), json!({"toolSurface": "computer", "toolSource": cu}));
    let mut sem = falhou.clone();
    sem["input"] = json!({"code": "await fetch('http://127.0.0.1/json/list');"});
    assert_eq!(extract_tool_activity_presentation(&sem), json!({"toolSource": fonte}));
}

#[test]
fn imagem_vista_e_icones_validados() {
    assert_eq!(
        extract_tool_activity_presentation(&json!({"viewedImagePath": " /workspace/reference.webp "})),
        json!({"viewedImagePath": "/workspace/reference.webp"})
    );
    for p in ["/workspace/README.md".to_owned(), "/workspace/a.png\nother".to_owned(), "x".repeat(4097) + ".png"] {
        assert_eq!(extract_tool_activity_presentation(&json!({ "viewedImagePath": p })), json!({}));
    }
    assert_eq!(extract_tool_activity_presentation(&json!({"data": {"item": {"arguments": {"code": "await sky.click({})"}}}})), json!({}));
    let icone = json!({"toolIcon": {"_tag": "website", "pageUrl": "https://example.com/a", "faviconUrl": "javascript:x"}});
    assert_eq!(extract_tool_activity_presentation(&icone), json!({"toolIcon": {"_tag": "website", "pageUrl": "https://example.com/a"}}));
    let app = json!({"toolIcon": {"_tag": "native-app", "app": {"_tag": "app-id", "appId": "com.apple/x"}}});
    assert_eq!(extract_tool_activity_presentation(&app), json!({}));
    let app = json!({"toolIcon": {"_tag": "native-app", "app": {"_tag": "display-name", "displayName": " Finder "}}});
    assert_eq!(extract_tool_activity_presentation(&app), json!({"toolIcon": {"_tag": "native-app", "app": {"_tag": "display-name", "displayName": "Finder"}}}));
}
