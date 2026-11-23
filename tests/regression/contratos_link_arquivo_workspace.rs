// Link de arquivo no chat acha o arquivo real: nome solto, prefixo repetido, sufixo, várias raízes e pastas do `cd` do agente.
use crate::contratos::link_arquivo_workspace::*;

fn a(p: &str) -> EntradaWorkspace {
    EntradaWorkspace { path: p.into(), arquivo: true }
}
fn d(p: &str) -> EntradaWorkspace {
    EntradaWorkspace { path: p.into(), arquivo: false }
}

#[test]
fn nome_solto_e_caminho_qualificado() {
    let es = [a("src/cloud/http.ts"), a("src/Readme.md"), d("src/http.ts"), a("docs/readme.MD"), a("lib/x/y.rs")];
    assert!(needs_workspace_basename_lookup(" http.ts "));
    assert!(!needs_workspace_basename_lookup("cloud/http.ts"));
    assert!(!needs_workspace_basename_lookup(".."));
    assert_eq!(pick_workspace_basename_match("http.ts", &es).as_deref(), Some("src/cloud/http.ts"));
    // ignorando a caixa, só quando há um único
    assert_eq!(pick_workspace_basename_match("README.md", &es), None);
    assert_eq!(pick_workspace_basename_match("Y.RS", &es).as_deref(), Some("lib/x/y.rs"));
    assert_eq!(pick_workspace_link_match("cloud/http.ts", "/repo", &es).as_deref(), Some("src/cloud/http.ts"));
    // prefixo repetido do workspace
    assert_eq!(pick_workspace_link_match("repo/lib/x/y.rs", "/home/u/repo", &es).as_deref(), Some("lib/x/y.rs"));
    assert_eq!(pick_workspace_link_match(r"REPO\lib\x\y.rs", r"C:\u\repo", &es).as_deref(), Some("lib/x/y.rs"));
    assert_eq!(workspace_link_lookup_query("repo/lib/x/y.rs", "/home/u/repo").as_deref(), Some("lib/x/y.rs"));
    assert_eq!(workspace_link_lookup_query("http.ts", "/r").as_deref(), Some("http.ts"));
    for exato in ["/abs/x.ts", "./x.ts", "../x.ts", "~/x.ts", "dir/"] {
        assert_eq!(workspace_link_lookup_query(exato, "/r"), None, "{exato}");
    }
}

#[test]
fn varias_raizes_e_raizes_aninhadas() {
    let buscas = vec![
        ("/w/app".to_owned(), vec![a("src/main.rs"), a("README.md")]),
        ("/w/app/src".to_owned(), vec![a("main.rs")]),
        ("/w/lib".to_owned(), vec![a("README.md")]),
    ];
    assert_eq!(pick_project_link_match("main.rs", &buscas).as_deref(), Some("/w/app/src/main.rs"));
    assert_eq!(pick_project_link_match("README.md", &buscas), None);
    assert_eq!(pick_project_link_match("src/main.rs", &buscas).as_deref(), Some("/w/app/src/main.rs"));
    let mut pedidas = Vec::new();
    let achado = find_agent_directory_match("y.rs", &["/t/a".into(), "/t/b".into()], |r| {
        pedidas.push(r.to_owned());
        (r.to_owned(), if r == "/t/b" { vec![a("x/y.rs")] } else { vec![] })
    });
    assert_eq!(achado.as_deref(), Some("/t/b/x/y.rs"));
    assert_eq!(pedidas, ["/t/a", "/t/b"]);
}

#[test]
fn pastas_do_agente_pelos_cd_acima_da_resposta() {
    let l = |item: &str, tipo: &str, cmd: Option<&str>| LinhaComando { conversa: "c".into(), item: item.into(), tipo: tipo.into(), entrada: cmd.map(Into::into) };
    let linhas = vec![
        l("1", "command_execution", Some("cd /srv/old && ls")),
        l("2", "command_execution", Some("cd -P /srv/a; bash -lc \"cd /srv/b && make\" # cd /comentado")),
        l("3", "command_execution", Some("cd $HOME/x && cd 'relativo' && cd \"/srv/c\"")),
        l("4", "assistant_message", None),
        l("5", "command_execution", Some("cd /depois")),
    ];
    assert_eq!(agent_working_directories(&linhas, "c", "4"), ["/srv/c", "/srv/b", "/srv/a", "/srv/old"]);
    assert!(agent_working_directories(&linhas, "c", "nada").is_empty());
    let heredoc = vec![l("1", "command_execution", Some("cat <<EOF\ncd /nao\nEOF")), l("2", "x", None)];
    assert!(agent_working_directories(&heredoc, "c", "2").is_empty());
}
