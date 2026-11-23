// Seletor de pastas: navegação por caminho digitado, Tab como no shell, filtro com ponto e nomes decompostos, só a navegação mais nova confirma (porte do filesystem.test.ts e dos ajudantes de projects.ts).
use crate::contratos::navegacao_pastas::*;

fn e(name: &str) -> BrowseEntry {
    BrowseEntry { name: name.into(), full_path: format!("/Users/me/{name}") }
}

#[test]
fn deriva_alvo_e_estado_da_navegacao() {
    assert_eq!(
        get_filesystem_browse_path("~/projects/t3", "", true),
        BrowsePath { is_browsing: true, directory_path: "~/projects/".into(), filter_query: "t3".into(), parent_path: Some("~/".into()), can_browse_up: true }
    );
    assert!(!get_filesystem_browse_path("C:\\Users\\test", "MacIntel", true).is_browsing);
    assert!(!get_filesystem_browse_path("~/projects/", "", false).is_browsing);
    let w = get_filesystem_browse_path("C:\\Users\\test", "Win32", true);
    assert_eq!((w.directory_path.as_str(), w.filter_query.as_str(), w.parent_path.as_deref()), ("C:\\Users\\", "test", Some("C:\\")));
    assert!(get_filesystem_browse_path("C:\\", "Win32", true).parent_path.is_none());
}

#[test]
fn ajudantes_de_caminho_do_projeto() {
    assert_eq!(get_browse_parent_path("/a/b/c"), Some("/a/b/".into()));
    assert_eq!(get_browse_parent_path("/a"), Some("/".into()));
    assert_eq!(get_browse_parent_path("/"), None);
    assert_eq!(get_browse_parent_path("\\\\srv\\share\\x\\y"), Some("\\\\srv\\share\\x\\".into()));
    assert!(can_navigate_up("~/a/"));
    assert!(!can_navigate_up("~/a"));
    assert_eq!(append_browse_path_segment("C:\\Users\\", "me"), "C:\\Users\\me\\");
    assert_eq!(append_browse_path_segment("/home/x", "y"), "/home/y/");
    assert_eq!(ensure_browse_directory_path(" /tmp "), "/tmp/");
    assert_eq!(resolve_project_path_for_dispatch("../outro/./p", Some("C:\\code\\atual")), "C:\\code\\outro\\p");
    assert_eq!(resolve_project_path_for_dispatch("./x", Some("/home/me")), "/home/me/x");
    assert_eq!(resolve_project_path_for_dispatch(" /abs/ ", Some("/home")), "/abs");
    assert_eq!(infer_project_title_from_path("C:\\code\\rizoma\\"), "rizoma");
    assert_eq!(infer_project_title_from_path("~/proj/t3"), "t3");
    assert!(is_unsupported_windows_project_path("C:\\x", "MacIntel"));
    let projetos = vec![("a", "C:\\Code\\Rizoma"), ("b", "/home/x")];
    assert_eq!(find_project_by_path(&projetos, "c:/code/rizoma/", |p| Some(p.1)).map(|p| p.0), Some("a"));
    assert_eq!(find_project_by_path(&projetos, "", |p| Some(p.1)), None);
}

#[test]
fn tab_completa_como_o_shell() {
    let t = |name: &str, c: bool| Some(TabCompletion { name: name.into(), is_complete: c });
    assert_eq!(get_filesystem_browse_tab_completion(&[e("Creations")], "Creation"), t("Creations", true));
    assert_eq!(get_filesystem_browse_tab_completion(&[e("OpenSourced"), e("OpenAI")], "op"), t("Open", false));
    assert_eq!(get_filesystem_browse_tab_completion(&[e("Open"), e("Opal")], "Op"), None);
    assert_eq!(get_filesystem_browse_tab_completion(&[e("openAI"), e("OpenSource")], "o"), t("open", false));
    assert_eq!(get_filesystem_browse_tab_completion(&[e("😀one"), e("😁two")], ""), None);
    assert_eq!(get_filesystem_browse_tab_completion(&[e("ΟΣα"), e("οσβ")], "ο"), None);
    assert_eq!(get_filesystem_browse_tab_completion(&[e("İfoo"), e("İfar")], "i\u{307}"), t("İf", false));
    assert_eq!(get_filesystem_browse_tab_completion(&[e("😀one"), e("😀other")], "😀"), t("😀o", false));
    assert_eq!(get_filesystem_browse_tab_completion(&[], "x"), None);
    assert_eq!(get_filesystem_browse_tab_completion(&[e("t3code"), e("my-t3code")], "t3"), t("t3code", true));
    assert_eq!(get_filesystem_browse_tab_completion(&[e("OpenSourced"), e("OpenAI"), e("reopen"), e("photos")], "op"), t("Open", false));
    assert_eq!(get_filesystem_browse_tab_completion(&[e("t3code")], "tcd"), None);
}

#[test]
fn nomes_decompostos_casam_a_busca_composta() {
    let d = BrowseEntry { name: "De\u{301}veloppement".into(), full_path: "/Users/me/De\u{301}veloppement".into() };
    assert_eq!(filter_filesystem_browse_entries(&[d.clone()], "d\u{e9}v"), BrowseFilter { visible_entries: vec![d.clone()], exact_entry: None });
    assert_eq!(filter_filesystem_browse_entries(&[d.clone()], "De").visible_entries, vec![d.clone()]);
    assert_eq!(filter_filesystem_browse_entries(&[d.clone()], "dévpt").visible_entries, vec![d.clone()]);
    assert_eq!(filter_filesystem_browse_entries(&[d.clone()], "D\u{e9}veloppement").exact_entry, Some(d.clone()));
    let composta = BrowseEntry { name: "D\u{e9}veloppement".into(), full_path: "/home/me/D\u{e9}veloppement".into() };
    assert_eq!(filter_filesystem_browse_entries(&[d, composta.clone()], "D\u{e9}veloppement").exact_entry, Some(composta));
    let angstroms = [BrowseEntry { name: "\u{212B}".into(), full_path: "/home/me/a".into() }, BrowseEntry { name: "A\u{30A}".into(), full_path: "/home/me/b".into() }];
    assert_eq!(filter_filesystem_browse_entries(&angstroms, "\u{C5}").exact_entry, None);
}

#[test]
fn so_a_navegacao_mais_nova_confirma() {
    let mut nav = CoordenadorNavegacao::new();
    let mut commits: Vec<&str> = Vec::new();
    let primeira = nav.comecar();
    let segunda = nav.comecar();
    assert!(nav.confirmar(segunda, || commits.push("second")));
    assert!(!nav.confirmar(primeira, || commits.push("first")));
    let velha = nav.comecar();
    nav.invalidate();
    assert!(!nav.confirmar(velha, || commits.push("stale")));
    assert_eq!(commits, vec!["second"]);
    assert!(can_preload_browse_path(Some("connected")));
    assert!(!can_preload_browse_path(Some("offline")));
}

#[test]
fn filtro_de_entradas_ordem_ponto_e_nome_longo() {
    let entries: Vec<BrowseEntry> = ["my-t3code", "t3code", "cotton", "T3Code-old", ".t3", "docs"].iter().map(|n| BrowseEntry { name: (*n).into(), full_path: format!("~/code/{n}") }).collect();
    let nomes = |q: &str| filter_filesystem_browse_entries(&entries, q).visible_entries.into_iter().map(|e| e.name).collect::<Vec<_>>();
    assert_eq!(nomes(""), vec!["my-t3code", "t3code", "cotton", "T3Code-old", "docs"]);
    assert_eq!(nomes("code"), vec!["t3code", "T3Code-old", "my-t3code"]);
    assert_eq!(nomes("t3c"), vec!["t3code", "T3Code-old", "my-t3code"]);
    assert_eq!(nomes("tcd"), vec!["t3code", "T3Code-old", "my-t3code"]);
    assert!(nomes("xyz").is_empty());
    let longo = format!("{}-foo", "a".repeat(240));
    let pastas = [BrowseEntry { name: "xfoo".into(), full_path: "~/xfoo".into() }, BrowseEntry { name: longo.clone(), full_path: "~/long".into() }];
    assert_eq!(filter_filesystem_browse_entries(&pastas, "foo").visible_entries.into_iter().map(|e| e.name).collect::<Vec<_>>(), vec![longo, "xfoo".to_string()]);
    assert!(!nomes("t3").contains(&".t3".to_string()));
    assert_eq!(filter_filesystem_browse_entries(&entries, ".t3"), BrowseFilter { visible_entries: vec![entries[4].clone()], exact_entry: Some(entries[4].clone()) });
}
