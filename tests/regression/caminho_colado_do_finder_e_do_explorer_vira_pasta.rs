// Caminhos: WSL, drive solto, nome de pasta de projeto, caminho colado com aspas e relativo ao projeto não escapam da raiz.
use crate::contratos::caminhos::*;

#[test]
fn reconhece_wsl_e_mais_nada() {
    for v in ["\\\\wsl.localhost\\Ubuntu\\home", "\\\\wsl$\\Ubuntu", " //WSL.LOCALHOST/Ubuntu/home", "\\\\?\\UNC\\wsl.localhost\\Ubuntu\\repo", "\\\\.\\UNC\\wsl$\\Ubuntu\\repo"] {
        assert!(is_wsl_share_path(v), "{v}");
    }
    for v in ["\\\\?\\C:\\work\\repo", "\\\\wslserver\\share", "\\\\fileserver\\wsl.localhost", "C:\\work\\repo"] {
        assert!(!is_wsl_share_path(v), "{v}");
    }
}

#[test]
fn dois_pontos_literais_ficam_no_nome() {
    assert_eq!(resolve_workspace_file_path("report:123", "/workspace"), "/workspace/report:123");
    assert_eq!(resolve_workspace_file_path("src/file", "C:\\Workspace\\"), "C:\\Workspace\\src\\file");
    assert_eq!(resolve_workspace_file_path("~/report:123", "/workspace"), "~/report:123");
}

#[test]
fn drive_sem_barra_e_raiz() {
    assert_eq!(normalize_project_path_for_dispatch("C:"), "C:\\");
    assert_eq!(normalize_project_path_for_comparison("C:"), "c:\\");
    assert_eq!(normalize_project_path_for_comparison("C:"), normalize_project_path_for_comparison("C:\\"));
    assert_eq!(normalize_project_path_for_comparison("C:"), normalize_project_path_for_comparison("C:/"));
    assert_eq!(normalize_project_path_for_dispatch("C:\\repo\\"), "C:\\repo");
}

#[test]
fn nome_da_pasta_do_projeto() {
    let aaa = "a".repeat(63);
    let casos = [
        ("Pinball Stats", "pinball-stats".to_string()), ("  Café & Crème!  ", "cafe-creme".into()),
        ("Đặt tên dự án", "dat-ten-du-an".into()), ("Straßenbahn GROẞ", "strassenbahn-gross".into()),
        ("Łódź sklep", "lodz-sklep".into()), ("Øl på Þingvellir ı", "ol-pa-thingvellir-i".into()),
        ("Aŉa", "ana".into()), ("../../etc", "etc".into()), ("🎱🎱", "project".into()),
        (&format!("{aaa} b"), aaa.clone()), ("Con", "con-project".into()), ("LPT1", "lpt1-project".into()),
        ("console", "console".into()),
    ];
    for (nome, esperado) in casos {
        assert_eq!(new_project_folder_name(nome), esperado, "{nome}");
    }
}

#[test]
fn le_o_caminho_copiado() {
    let casos = [
        ("", "'/Users/me/Monarch Money'", "/Users/me/Monarch Money"),
        ("", "/Users/me/Bob\\'s\\ Stuff", "/Users/me/Bob's Stuff"),
        ("", "/Users/me/a\\\\\\ b", "/Users/me/a\\ b"),
        ("", "/Users/me/\\'My\\ Folder\\'", "/Users/me/'My Folder'"),
        ("", "\"C:\\Users\\me\\My Code\"", "C:\\Users\\me\\My Code"),
        ("", "\"\\\\host\\share\\My Code\"", "\\\\host\\share\\My Code"),
        ("", "\"/Users/me/Bob's Stuff\"", "/Users/me/Bob's Stuff"),
        ("", "~/Bob\\'s\\ Stuff", "~/Bob's Stuff"),
        ("", "  '/Users/me/My Code'\n", "/Users/me/My Code"),
        ("/Users/me/old", "'/Users/me/My Code'", "/Users/me/My Code"),
        ("~/", "~/'/Users/me/My Code'", "/Users/me/My Code"),
        ("~/", "~//Users/me/code", "/Users/me/code"),
        ("~/", "~/~\\folder\\ child", "~/~\\folder\\ child"),
        ("C:\\Users\\", "C:\\Users\\\"D:\\My Code\"", "D:\\My Code"),
        ("", "'/Users/me/Bob'\\''s Work'", "/Users/me/Bob's Work"),
        ("~/code/repo", "~/code/repo'/a b'", "/a b"),
        ("~/code/old", "~/code/'/a b'", "/a b"),
    ];
    for (prev, next, esperado) in casos {
        assert_eq!(resolve_pasted_path(prev, next), esperado, "{next:?}");
    }
}

#[test]
fn mantem_o_que_nao_e_colagem() {
    let casos = [
        ("/Users/me", "/Users/me/"), ("~/", "~//"), ("/Users/My", "/Users/My "), ("/Users/me/", "/Users/me"),
        ("~/", "~/Documents/code"), ("/Users/me", "/Users/me/code"), ("/Users/me/", "/Users/me/code"),
        ("", "'hello world'"), ("", "'code/my app'"), ("", "find '/tmp/repo'"), ("", "'/Users/me/My Code"),
        ("", "'/Users/me/it's here'"), ("", "C:\\Users\\me\\code"), ("", "C:\\Users\\me\\.config"),
        ("", "~/code\\.vscode"), ("", "\\\\host\\share\\code"), ("", "/Users/me/a\\b"),
    ];
    for (prev, next) in casos {
        assert_eq!(resolve_pasted_path(prev, next), next, "{next:?}");
    }
    for typed in ["/Users/me/a\\ b", "~/code\\.vscode", "'/Users/me/My Code'"] {
        let mut caixa = String::new();
        for c in typed.chars() {
            let proximo = format!("{caixa}{c}");
            caixa = resolve_pasted_path(&caixa, &proximo);
        }
        assert_eq!(caixa, typed);
    }
}

#[test]
fn relativo_ao_projeto_nao_sai_da_raiz() {
    let casos: [(&str, &str, Option<&str>); 21] = [
        ("/Repo/Project/src/main.ts", "/repo/project", None),
        ("C:/USERS/mike/t3code/main.ts", "c:/users/MIKE/t3code", Some("main.ts")),
        ("/repo/project-two/a.ts", "/repo/project", None),
        ("/repo/project/../other/notes.md", "/repo/project", None),
        ("C:\\repo\\project\\src\\..\\..\\notes.md", "C:\\repo\\project", None),
        ("/repo/project/docs/a/../b.md", "/repo/project", Some("docs/a/../b.md")),
        ("/repo/a\\b.txt", "/repo", Some("a\\b.txt")),
        ("/repo/a/b.txt", "/repo", Some("a/b.txt")),
        ("/repo/a\\", "/repo", Some("a\\")),
        ("/repo/..\\notes.md", "/repo", Some("..\\notes.md")),
        ("/repo/a\\/../../notes.md", "/repo", None),
        ("/repo\\project/a.txt", "/repo\\project/", Some("a.txt")),
        ("/repo/project/a.txt", "/repo\\project", None),
        ("/repo\\project/a.txt", "/repo/project", None),
        ("C:\\Repo\\src\\main.ts", "c:/repo/", Some("src/main.ts")),
        ("/C:/Repo/src/main.ts", "c:\\repo", Some("src/main.ts")),
        ("C:\\Repo\\src\\main.ts", "/c:/repo", Some("src/main.ts")),
        ("\\\\SERVER\\Share\\Repo\\src\\main.ts", "\\\\server\\share\\repo", Some("src/main.ts")),
        ("\\\\SERVER\\Share\\Repo\\src\\main.ts", "//server/share/repo", Some("src/main.ts")),
        ("//server/share/a\\b.txt", "//server/share", Some("a\\b.txt")),
        ("\\\\server\\share\\repo\\..\\notes.md", "\\\\server\\share\\repo", None),
    ];
    for (path, root, esperado) in casos {
        assert_eq!(workspace_relative_file_path(path, Some(root)).as_deref(), esperado, "{path} em {root}");
    }
}
