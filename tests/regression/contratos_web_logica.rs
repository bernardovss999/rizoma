// Lógica de tela do T3 sem React: retorno à janela, ícone Lucide pelo nome, descartar rascunho com Desfazer, citação no hash da URL e conversa lateral, e realce incremental que guarda as linhas prontas (portes de documentActivity, lucideIconByName, discardComposerDraft, assistantCitationNavigation e incrementalHighlighting).
use crate::contratos::citacoes::AssistantCitation;
use crate::contratos::web_logica::*;
use std::rc::Rc;

#[test]
fn retorno_dispara_a_cada_foco_e_a_cada_aba_visivel() {
    let mut a = AtividadeDocumento::default();
    let wake = a.inscrever_retorno();
    let conta = |v: &Vec<u64>| v.iter().filter(|x| **x == wake).count();
    let mut n = 0;
    n += conta(&a.evento(EventoJanela::Foco));
    n += conta(&a.evento(EventoJanela::Visibilidade { visivel: true }));
    assert_eq!(n, 2);
    n += conta(&a.evento(EventoJanela::Visibilidade { visivel: false }));
    n += conta(&a.evento(EventoJanela::PerdeFoco));
    assert_eq!(n, 2);
    n += conta(&a.evento(EventoJanela::Foco));
    assert_eq!(n, 3);
    a.desinscrever_retorno(wake);
    n += conta(&a.evento(EventoJanela::Foco));
    assert_eq!(n, 3);
}

#[test]
fn atividade_so_avisa_quando_muda() {
    let mut a = AtividadeDocumento::default();
    let id = a.inscrever();
    assert!(a.evento(EventoJanela::Foco).is_empty());
    assert_eq!(a.evento(EventoJanela::PerdeFoco), vec![id]);
    assert_eq!(a.atual(), Atividade { visible: true, focused: false });
    assert_eq!(a.evento(EventoJanela::Visibilidade { visivel: false }), vec![id]);
    a.desinscrever(id);
    a.evento(EventoJanela::Foco);
    assert_eq!(a.atual(), Atividade { visible: false, focused: true });
}

#[test]
fn icone_lucide_pelo_nome_salvo_inclusive_alias_antigo() {
    assert_eq!(to_pascal_name("arrow-up-right"), "ArrowUpRight");
    assert_eq!(to_kebab_name("ArrowUpRight"), "arrow-up-right");
    // O inverso do T3 (`[A-Z][a-z]*|[0-9]+[a-z]*`) pode diferir do nome do Lucide; os dois resolvem.
    assert_eq!(to_kebab_name("Grid2x2Check"), "grid-2x-2-check");
    assert_eq!(to_kebab_name("Building2"), "building-2");
    let conhecidos = ["ArrowUpRight", "Building2", "FolderGit2"];
    assert_eq!(lucide_icon_by_name("arrow-up-right", &conhecidos), Some("ArrowUpRight"));
    assert_eq!(lucide_icon_by_name("folder-git2", &conhecidos), Some("FolderGit2"));
    assert_eq!(lucide_icon_by_name("nao-existe", &conhecidos), None);
}

fn armazem_com(key: &str, prompt: &str) -> (ArmazemRascunhos, String) {
    let mut a = ArmazemRascunhos::default();
    let url = a.cria_blob(b"image bytes");
    a.drafts.insert(key.into(), Rascunho { prompt: prompt.into(), images: vec![ImagemRascunho { preview_url: url.clone(), bytes: b"image bytes".to_vec() }], files: vec![] });
    (a, url)
}

#[test]
fn desfazer_devolve_o_rascunho_da_conversa_nova_com_projeto_e_previa_utilizavel() {
    let (mut a, url) = armazem_com("draft-1", "half-written prompt");
    a.sessoes.insert("draft-1".into(), "sessao".into());
    a.projeto_logico.insert("proj".into(), "draft-1".into());
    let d = discard_composer_draft(&mut a, "draft-1", true).unwrap();
    assert!(a.sessoes.get("draft-1").is_none());
    assert!(a.le_blob(&url).is_none());
    desfazer_descarte(&mut a, &d).unwrap();
    assert_eq!(a.sessoes.get("draft-1").map(String::as_str), Some("sessao"));
    assert_eq!(a.drafts["draft-1"].prompt, "half-written prompt");
    assert_eq!(a.projeto_logico.get("proj").map(String::as_str), Some("draft-1"));
    let nova = &a.drafts["draft-1"].images[0].preview_url;
    assert_ne!(nova, &url);
    assert_eq!(a.le_blob(nova).map(Vec::as_slice), Some(&b"image bytes"[..]));
}

#[test]
fn confirmar_libera_a_previa_da_conversa_existente() {
    let (mut a, url) = armazem_com("thread-1", "x");
    let d = discard_composer_draft(&mut a, "thread-1", false).unwrap();
    assert!(a.drafts.get("thread-1").is_none());
    assert!(a.le_blob(&url).is_some());
    confirmar_descarte(&mut a, &d);
    assert!(a.le_blob(&url).is_none());
}

#[test]
fn desfazer_recusado_mantem_o_novo_e_libera_o_descartado() {
    let (mut a, velha) = armazem_com("thread-1", "old");
    let d = discard_composer_draft(&mut a, "thread-1", false).unwrap();
    let nova = a.cria_blob(b"image bytes");
    a.drafts.insert("thread-1".into(), Rascunho { prompt: "new reply".into(), images: vec![ImagemRascunho { preview_url: nova.clone(), bytes: vec![] }], files: vec![] });
    assert_eq!(desfazer_descarte(&mut a, &d), Err("The draft has new content.".to_string()));
    assert_eq!(a.drafts["thread-1"].prompt, "new reply");
    assert!(a.le_blob(&velha).is_none());
    assert!(a.le_blob(&nova).is_some());
}

#[test]
fn previa_da_conversa_existente_continua_depois_do_desfazer() {
    let (mut a, url) = armazem_com("thread-1", "x");
    let d = discard_composer_draft(&mut a, "thread-1", false).unwrap();
    assert!(desfazer_descarte(&mut a, &d).is_ok());
    assert_eq!(a.drafts["thread-1"].images[0].preview_url, url);
    assert!(a.le_blob(&url).is_some());
    assert!(discard_composer_draft(&mut a, "nada", false).is_none());
}

fn citacao(thread: &str) -> AssistantCitation {
    AssistantCitation {
        environment_id: "environment-one".into(),
        thread_id: thread.into(),
        message_id: "assistant-one".into(),
        text: "first line\n\tsecond line (with a #hash & spaces) 🚀".into(),
        comment: None,
        start: 12,
        end: 59,
        prefix: "Before:\n".into(),
        suffix: "\nAfter.".into(),
    }
}

#[test]
fn citacao_atravessa_a_url_com_espacos_e_quebras_intactos() {
    let c = citacao("thread-one");
    let rota = assistant_citation_navigation(&c, None, "a1");
    let href = format!("/{}/{}#{}", rota.environment_id, rota.thread_id, rota.hash);
    assert_eq!(assistant_citation_from_location(&href), Some(c.clone()));
    assert!(!rota.hash.contains(' ') && !rota.hash.contains('%'));
    assert_eq!(without_assistant_citation_hash(&href), "/environment-one/thread-one");
    assert_eq!(without_assistant_citation_hash("/a/b#outro"), "/a/b#outro");
    // A mesma citação com outra ativação revela de novo.
    assert_ne!(assistant_citation_navigation(&c, None, "a2").activation, rota.activation);
    assert_eq!(assistant_citation_from_location(&format!("/x#assistant-citation={}", "A".repeat(140_001))), None);
    assert_eq!(assistant_citation_from_location("/x#assistant-citation=!!"), None);
}

#[test]
fn citacao_da_lateral_abre_como_aba_da_mae() {
    let c = citacao("thread-side");
    let rota = assistant_citation_route(&c, Some("thread-parent"));
    assert_eq!(rota.thread_id, "thread-parent");
    let href = format!("/environment-one/thread-side#{}", rota.hash);
    assert_eq!(
        reveal_side_chat_citation(&href, "environment-one", "thread-side", "thread-side", "thread-parent"),
        Some(RevelarLateral::Abrir { env: "environment-one".into(), mae: "thread-parent".into(), lateral: "thread-side".into(), navegar_para_mae: true })
    );
    assert!(matches!(reveal_side_chat_citation(&href, "environment-one", "thread-parent", "thread-side", "thread-parent"), Some(RevelarLateral::Abrir { navegar_para_mae: false, .. })));
    assert_eq!(reveal_side_chat_citation(&href, "outro-env", "thread-parent", "thread-side", "thread-parent"), None);
    assert_eq!(reveal_side_chat_citation(&href, "environment-one", "thread-x", "thread-side", "thread-parent"), None);
}

fn realca(l: &str) -> Vec<(String, Option<String>)> {
    l.split_inclusive(' ').map(|p| (p.to_string(), Some(if p.trim().chars().all(|c| c.is_ascii_digit()) { "num".into() } else { "txt".into() }))).collect()
}

#[test]
fn realce_incremental_guarda_as_linhas_prontas() {
    let mut d = DocumentoIncremental::novo("rust");
    let a = d.atualiza("let a = 1;\nlet b", &realca);
    let b = d.atualiza("let a = 1;\nlet b = 2;\nlet", &realca);
    assert!(Rc::ptr_eq(&a[0], &b[0]));
    assert_eq!(b.len(), 3);
    assert_eq!(b[1][3].0, "2;");
    assert_eq!(d.reinicios, 0);
    // Edição numa linha pronta refaz tudo.
    let c = d.atualiza("let x = 1;\nlet b = 2;\nlet", &realca);
    assert!(!Rc::ptr_eq(&b[0], &c[0]));
    assert_eq!(d.reinicios, 1);
    // Truncamento também.
    d.atualiza("let x", &realca);
    assert_eq!(d.reinicios, 2);
}

#[test]
fn realce_preserva_crlf_e_cr_refazendo_tudo() {
    let mut d = DocumentoIncremental::novo("rust");
    let r = d.atualiza("a\r\nb\rc", &realca);
    assert_eq!(r.iter().map(|l| l.iter().map(|t| t.0.clone()).collect::<String>()).collect::<Vec<_>>(), ["a", "b", "c"]);
    let mut ansi = DocumentoIncremental::novo("ansi");
    ansi.atualiza("x", &realca);
    ansi.atualiza("xy", &realca);
    assert_eq!(ansi.reinicios, 2);
}

fn linha(id: &str, parent: Option<&str>, expanded: Option<bool>) -> LinhaLateral {
    LinhaLateral { id: id.into(), parent: parent.map(str::to_string), expanded, visible: true }
}

#[test]
fn setas_movem_o_foco_entre_linhas_sem_abrir() {
    let mut ls = vec![linha("p1", None, Some(true)), linha("t1", Some("p1"), None), linha("t2", Some("p1"), None), linha("p2", None, Some(false))];
    let m = Mods::default();
    assert_eq!(tecla_lateral(&ls, "p1", "ArrowDown", m), AcaoLateral::Focar("t1".into()));
    assert_eq!(tecla_lateral(&ls, "p2", "ArrowDown", m), AcaoLateral::Focar("p2".into()));
    assert_eq!(tecla_lateral(&ls, "p1", "ArrowUp", m), AcaoLateral::Focar("p1".into()));
    assert_eq!(tecla_lateral(&ls, "t2", "Home", m), AcaoLateral::Focar("p1".into()));
    assert_eq!(tecla_lateral(&ls, "t1", "End", m), AcaoLateral::Focar("p2".into()));
    assert_eq!(tecla_lateral(&ls, "p1", "ArrowRight", m), AcaoLateral::Focar("t1".into()));
    assert_eq!(tecla_lateral(&ls, "p2", "ArrowRight", m), AcaoLateral::Alternar("p2".into()));
    assert_eq!(tecla_lateral(&ls, "p1", "ArrowLeft", m), AcaoLateral::Alternar("p1".into()));
    assert_eq!(tecla_lateral(&ls, "t2", "ArrowLeft", m), AcaoLateral::Focar("p1".into()));
    assert_eq!(tecla_lateral(&ls, "t1", "Enter", m), AcaoLateral::Nada);
    assert_eq!(tecla_lateral(&ls, "t1", "ArrowDown", Mods { shift: true, ..m }), AcaoLateral::Nada);
    assert_eq!(tecla_lateral(&ls, "t1", "F10", Mods { shift: true, ..m }), AcaoLateral::MenuAoSoltar("t1".into()));
    assert_eq!(tecla_lateral(&ls, "t1", "ContextMenu", m), AcaoLateral::MenuAoSoltar("t1".into()));
    // Linhas escondidas não contam.
    ls[1].visible = false;
    assert_eq!(tecla_lateral(&ls, "p1", "ArrowDown", m), AcaoLateral::Focar("t2".into()));
    assert_eq!(restaurar_foco_lateral(&ls, "t1", Some("p1"), 1), Some("p1".into()));
    assert_eq!(restaurar_foco_lateral(&ls, "x", None, 9), Some("p2".into()));
    assert_eq!(restaurar_foco_lateral(&ls, "t2", None, 0), Some("t2".into()));
}

#[test]
fn link_de_issue_abre_no_painel_ou_na_pagina_de_issues() {
    use crate::contratos::clientes_controle::ProjetoIssue;
    use crate::contratos::registro_controle::Identidade;
    let ps = vec![ProjetoIssue { id: "p1".into(), repository_identity: Some(Identidade { canonical_key: Some("github.com/acme/web".into()), provider: Some("github".into()), display_name: Some("acme/web".into()), ..Default::default() }) }];
    let url = "https://github.com/acme/web/issues/7";
    let m = Mods::default();
    match abrir_link_issue(m, url, Some("env"), false, Some("env"), None, true, &ps, None, false) {
        Some(AbrirIssue::Painel { ref_issue, environment_id, .. }) => {
            assert_eq!((ref_issue.project_id.as_str(), ref_issue.key.as_str()), ("p1", "7"));
            assert_eq!(environment_id, None);
        }
        outro => panic!("{outro:?}"),
    }
    assert!(matches!(abrir_link_issue(m, url, Some("lista"), true, None, Some("env"), true, &ps, None, true), Some(AbrirIssue::PaginaIssues { mantem_filtros: true, .. })));
    assert_eq!(abrir_link_issue(Mods { ctrl: true, ..m }, url, Some("env"), false, Some("env"), None, true, &ps, None, false), None);
    assert_eq!(abrir_link_issue(m, url, Some("env"), false, Some("env"), None, false, &ps, None, false), None);
    assert_eq!(abrir_link_issue(m, "https://example.com/x", Some("env"), false, Some("env"), None, true, &ps, None, false), None);
    assert_eq!(abrir_link_issue(m, url, None, false, Some("env"), None, true, &ps, None, false), None);
}

#[test]
fn menu_da_selecao_fica_dentro_da_area_e_da_janela() {
    let area = (100.0, 50.0, 400.0, 300.0);
    let janela = (1000.0, 800.0);
    assert_eq!(resolve_selection_action_position(area, None, Some((250.0, 120.0)), janela), (250.0, 120.0));
    assert_eq!(resolve_selection_action_position(area, Some((300.0, 90.0)), None, janela), (300.0, 94.0));
    assert_eq!(resolve_selection_action_position(area, None, None, janela), (360.0, 62.0));
    // Fora da área: puxa para a borda; fora da janela: margem de 8.
    assert_eq!(resolve_selection_action_position(area, None, Some((900.0, 10.0)), janela), (500.0, 50.0));
    assert_eq!(resolve_selection_action_position((0.0, 0.0, 2000.0, 2000.0), None, Some((1500.0, 1500.0)), janela), (992.0, 792.0));
    let r = Retangulo { left: 10.0, top: 10.0, right: 50.0, bottom: 20.0 };
    assert!(is_selection_rect_visible(r, &[Retangulo { left: 0.0, top: 0.0, right: 100.0, bottom: 100.0 }]));
    assert!(!is_selection_rect_visible(r, &[Retangulo { left: 0.0, top: 30.0, right: 100.0, bottom: 100.0 }]));
    assert!(!is_selection_rect_visible(r, &[Retangulo { left: 0.0, top: 0.0, right: 100.0, bottom: 100.0 }, Retangulo { left: 60.0, top: 0.0, right: 90.0, bottom: 100.0 }]));
    assert_eq!(SELECTION_MULTI_CLICK_INTERVAL_MS, 500);
}
