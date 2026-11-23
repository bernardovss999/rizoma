// Editores externos: lista do T3, links locais por esquema, URL remota, pedido de abertura, erros e onde achar o executável no Windows (editor.ts).
use crate::contratos::editor_contrato::*;
use serde_json::json;

#[test]
fn lista_esquemas_e_links_locais() {
    assert_eq!(EDITORS.len(), 21);
    assert_eq!(editor("cursor").unwrap().base_args, &["--classic"]);
    assert_eq!(remote_scheme_for_editor("rider"), Some("jetbrains"));
    assert_eq!(remote_scheme_for_editor("trae"), None);
    assert!(remote_capable_editor_ids().contains(&"zed"));
    assert_eq!(local_file_link_schemes(), vec!["cursor", "vscode", "vscode-insiders", "vscodium"]);
    assert!(is_local_editor_file_url("vscode://file/C:/code/a.rs:3:1"));
    assert!(!is_local_editor_file_url("vscode://file/"));
    assert!(!is_local_editor_file_url("zed://file/a.rs"));
    assert!(!is_local_editor_file_url("vscode://extension/x"));
}

#[test]
fn url_de_abertura_remota() {
    assert_eq!(build_remote_open_url("vscode", "box", Some("me"), "/home/me/p", false).unwrap(), "vscode://vscode-remote/ssh-remote+me%40box/home/me/p");
    assert_eq!(build_remote_open_url("cursor", "box", None, r"C:\code\a b.rs", true).unwrap(), "cursor://vscode-remote/ssh-remote+box/C%3A/code/a%20b.rs:1:1");
    assert_eq!(build_remote_open_url("zed", "box", Some("me"), r"C:\code\p", false).unwrap(), "zed://ssh/me@box/code/p");
    let jb = build_remote_open_url("idea", "box", Some("me"), "/srv/p", false).unwrap();
    assert_eq!(jb, "jetbrains://gateway/ssh/environment?h=box&launchIde=true&ideHint=IU&projectHint=%2Fsrv%2Fp&u=me");
    let mais = build_remote_open_url("vscode", "a+b", None, "/p", false).unwrap();
    assert!(mais.starts_with("vscode://vscode-remote/ssh-remote+7b22"));
    assert_eq!(build_remote_open_url("trae", "box", None, "/p", false), None);
}

#[test]
fn pedido_de_abertura_e_erros() {
    let p = decode_launch_editor_input(&json!({"cwd": " /r/a.rs ", "editor": "zed", "position": {"line": 3}})).unwrap();
    assert_eq!((p.cwd.as_str(), p.position), ("/r/a.rs", Some((Some(3), None))));
    assert_eq!(decode_launch_editor_input(&json!({"cwd": "/r", "editor": "zed", "position": {}})).unwrap().position, Some((None, None)));
    assert!(decode_launch_editor_input(&json!({"cwd": "/r", "editor": "notepad"})).is_err());
    assert!(decode_launch_editor_input(&json!({"cwd": "/r", "editor": "zed", "position": {"line": 0}})).is_err());
    assert_eq!(ExternalLauncherError::UnknownEditor { editor: "x".into() }.message(), "Unknown editor: x");
    assert_eq!(ExternalLauncherError::UnsupportedTarget { editor: "zed".into() }.message(), "zed cannot open a path containing line breaks or double quotes");
    assert_eq!(
        ExternalLauncherError::EditorSpawn { command: "code".into(), args: vec!["-g".into(), "a.rs:1".into()], editor: "vscode".into(), target: "a.rs".into() }.message(),
        "Failed to launch 'a.rs' in vscode with 'code -g a.rs:1'"
    );
    assert_eq!(ExternalLauncherError::BrowserSpawn { command: "open".into(), args: vec![], target: "https://x".into() }.message(), "Failed to launch browser target 'https://x' with 'open'");
}

#[test]
fn candidatos_no_windows_e_canal_do_zed() {
    let env = |k: &str| match k {
        "LOCALAPPDATA" => Some(r"C:\Users\me\AppData\Local".to_string()),
        "ProgramFiles" => Some(r"C:\Program Files".to_string()),
        _ => None,
    };
    let vazio = |_: &str| Vec::<String>::new();
    let vs = windows_editor_candidates(editor("vscode").unwrap(), &env, &vazio);
    assert_eq!(vs[0], r"C:\Users\me\AppData\Local\Programs\Microsoft VS Code\resources\app\bin\code.cmd");
    assert!(vs.contains(&r"C:\Program Files\Microsoft VS Code\bin\code.cmd".to_string()));
    let pastas = |p: &str| match p {
        r"C:\Program Files\JetBrains" => vec!["IntelliJ IDEA 2026.2".to_string(), "Outro".to_string()],
        r"C:\Users\me\AppData\Local\JetBrains\Toolbox\scripts" => vec!["idea12.cmd".to_string(), "idea2.cmd".to_string(), "ideax.cmd".to_string()],
        _ => vec![],
    };
    let idea = windows_editor_candidates(editor("idea").unwrap(), &env, &pastas);
    assert_eq!(idea[0], r"C:\Users\me\AppData\Local\JetBrains\Toolbox\scripts\idea.cmd");
    assert!(idea.contains(&r"C:\Program Files\JetBrains\IntelliJ IDEA 2026.2\bin\idea64.exe".to_string()));
    let fim: Vec<&String> = idea.iter().rev().take(2).collect();
    assert!(fim[0].ends_with("idea12.cmd") && fim[1].ends_with("idea2.cmd"));
    assert!(windows_editor_candidates(editor("file-manager").unwrap(), &env, &vazio).is_empty());
    assert!(is_prerelease_zed_path(r"C:\Users\zedpreview\AppData\Local\Programs\Zed Nightly\bin\zed.exe"));
    assert!(!is_prerelease_zed_path(r"C:\Users\zedpreview\AppData\Local\Programs\Zed\bin\zed.exe"));
    assert!(base_args_for_resolved(editor("kiro").unwrap(), true, "win32").is_empty());
    assert_eq!(base_args_for_resolved(editor("kiro").unwrap(), false, "win32"), vec!["ide"]);
}
