// Porte de linkedThreads.test.ts e IssueService.test.ts do T3: conversas ligadas só da issue exata, rastreador só leitura recusa escrita e espaço diferente do Linear não é a mesma issue.
use crate::contratos::issues::{self, Category, ListState};
use crate::contratos::issues_servico::*;

fn chave(tracker: &str, host: &str, scope: &str, key: &str) -> IssueKey {
    IssueKey { tracker: tracker.into(), host: host.into(), scope: scope.into(), key: key.into() }
}

fn conversa(id: &str, day: u32, issues: Vec<IssueKey>) -> ConversaRef {
    ConversaRef { id: id.into(), project: "project-1".into(), title: id.into(), archived: false, updated: format!("2026-11-0{day}T00:00:00.000Z"), deleted: false, side_chat: false, settled: false, issues }
}

#[test]
fn acha_cada_conversa_ligada_a_exatamente_uma_issue_mais_recente_primeiro() {
    let issue = chave("linear", "linear.app", "eng", "ENG-7");
    let fixtures = vec![
        conversa("older", 1, vec![issue.clone()]),
        conversa("newer", 2, vec![IssueKey { key: "ENG-8".into(), ..issue.clone() }, issue.clone()]),
        ConversaRef { settled: true, ..conversa("settled", 3, vec![issue.clone()]) },
        ConversaRef { archived: true, ..conversa("archived", 4, vec![issue.clone()]) },
        ConversaRef { deleted: true, ..conversa("deleted", 5, vec![issue.clone()]) },
        ConversaRef { side_chat: true, ..conversa("side-chat", 5, vec![issue.clone()]) },
        conversa("other-key", 5, vec![IssueKey { key: "ENG-70".into(), ..issue.clone() }]),
        conversa("other-scope", 5, vec![IssueKey { scope: "design".into(), ..issue.clone() }]),
        conversa("other-tracker", 5, vec![IssueKey { tracker: "github".into(), ..issue.clone() }]),
        conversa("unlinked", 5, vec![]),
    ];
    let achadas = conversas_ligadas(&chave("linear", "Linear.app", "ENG", "ENG-7"), &fixtures);
    let resumo: Vec<(&str, bool, bool)> = achadas.iter().map(|c| (c.id.as_str(), c.settled, c.archived)).collect();
    assert_eq!(resumo, [("archived", false, true), ("settled", true, false), ("newer", false, false), ("older", false, false)]);
}

#[test]
fn ligacao_grava_uma_vez_e_soma_a_conversa_de_origem_da_ficha() {
    let mut list = Vec::new();
    let key = issues::create(&mut list, "Menu não fecha", "", "", "t-origem", "site", 1).unwrap();
    let k = key_of_issue(&list[0]);
    let mut links = Vec::new();
    assert!(ligar(&mut links, "t2", &k, 5));
    assert!(!ligar(&mut links, "t2", &IssueKey { host: "RIZOMA".into(), ..k.clone() }, 6));
    assert_eq!(issues_da_conversa("t-origem", &links, &list), [k.clone()]);
    assert_eq!(issues_da_conversa("t2", &links, &list), [k.clone()]);
    assert!(desligar(&mut links, "t2", &k));
    assert!(issues_da_conversa("t2", &links, &list).is_empty());
    assert_eq!(key, "RZ-1");
}

#[test]
fn registro_sem_o_tipo_responde_nao_suportado_e_o_ultimo_do_tipo_vence() {
    let registro = registro_padrao();
    assert_eq!(registro.kinds(), ["local", "github", "linear"]);
    assert_eq!(registro.standalone().iter().map(|t| t.kind).collect::<Vec<_>>(), ["linear"]);
    assert!(registro.get("jira").is_none());
    let trocado = Registro::from_trackers(vec![
        Rastreador { kind: "local", nome: "A", host: "a", standalone: false, caps: Capacidades::default() },
        Rastreador { kind: "local", nome: "B", host: "b", standalone: false, caps: Capacidades { edit: true, ..Default::default() } },
    ]);
    assert_eq!(trocado.kinds(), ["local"]);
    assert_eq!(trocado.get("local").unwrap().nome, "B");
}

#[test]
fn recusa_o_que_o_rastreador_nao_declarou_antes_de_mexer_na_ficha() {
    let registro = registro_padrao();
    let mut list = Vec::new();
    let local = issues::create(&mut list, "Local", "", "", "", "", 1).unwrap();
    assert_eq!(importar_github(&mut list, "o/r", &[(4, "Do GitHub".into(), "https://github.com/o/r/issues/4".into(), "corpo".into())], 2), 1);
    let gh = github_key("o/r", 4);

    let nada = atualizar(&mut list, &registro, &local, Mudanca::default(), 3).unwrap_err();
    assert_eq!(nada.to_string(), "Nada para mudar.");
    // O quadro local passou a ter etiquetas (issues_extras); a recusa vale para rastreador que não as declarou.
    let sem_etiquetas = Registro::from_trackers(vec![Rastreador { kind: "local", nome: "Rizoma", host: LOCAL_HOST, standalone: false, caps: Capacidades { create: true, comment: true, edit: true, set_state: true, ..Default::default() } }]);
    let etiquetas = atualizar(&mut list, &sem_etiquetas, &local, Mudanca { labels: Some(vec!["bug".into()]), ..Default::default() }, 3).unwrap_err();
    assert!(matches!(etiquetas, ErroIssue::NaoSuportado { oque: "etiquetas", .. }));
    assert!(atualizar(&mut list, &registro, &local, Mudanca { title: Some("  ".into()), ..Default::default() }, 3).is_err());
    atualizar(&mut list, &registro, &local, Mudanca { title: Some(" Novo título ".into()), ..Default::default() }, 4).unwrap();
    assert_eq!(list[0].title, "Novo título");

    // Um rastreador que não declarou nada recusa tudo sem tocar na ficha.
    let so_leitura = Registro::from_trackers(vec![Rastreador { kind: "github", nome: "GitHub", host: GITHUB_HOST, standalone: false, caps: Capacidades::default() }]);
    let antes = list.clone();
    assert!(matches!(atualizar(&mut list, &so_leitura, &gh, Mudanca { body: Some("x".into()), ..Default::default() }, 5), Err(ErroIssue::NaoSuportado { .. })));
    assert!(matches!(mudar_estado(&mut list, &so_leitura, &gh, Category::Closed, 5), Err(ErroIssue::NaoSuportado { .. })));
    assert!(matches!(comentar(&mut list, &so_leitura, &gh, "oi", 5), Err(ErroIssue::NaoSuportado { .. })));
    assert!(matches!(atualizar(&mut list, &so_leitura, &local, Mudanca { body: Some("x".into()), ..Default::default() }, 5), Err(ErroIssue::RastreadorDesconhecido)));
    assert_eq!(list, antes, "a recusa não pode tocar na ficha");
    assert!(!writable(&so_leitura, &list[1]));
    assert!(writable(&registro, &list[1]));
    assert!(!registro.get("github").unwrap().caps.create, "issue nova do GitHub fica no GitHub");
    assert_eq!(comentar(&mut list, &registro, &local, " ", 5).unwrap_err().to_string(), "Escreva o comentário.");
    mudar_estado(&mut list, &registro, &local, Category::Closed, 6).unwrap();
    assert_eq!(issues::list_filtered(&list, ListState::Closed).len(), 1);
}

#[test]
fn url_de_outro_espaco_com_a_mesma_equipe_e_chave_nao_e_a_mesma_issue() {
    let registro = registro_padrao();
    let mut list = Vec::new();
    issues::create(&mut list, "", "", "https://linear.app/acme/issue/ENG-1/old-title", "", "", 1).unwrap();
    let mesma = resolver_url("https://linear.app/acme/issue/ENG-1/old-title", &registro, &list).unwrap();
    assert_eq!((mesma.key.key.as_str(), mesma.existente.as_deref()), ("ENG-1", Some("ENG-1")));
    let outra = resolver_url("https://linear.app/other-workspace/issue/ENG-1/old-title", &registro, &list).unwrap();
    assert_eq!(outra.existente, None);
    let gh = resolver_url("https://github.com/O/R/issues/12#issuecomment-1", &registro, &list).unwrap();
    assert_eq!((gh.key.key.as_str(), gh.numero), ("O/R#12", 12));
    assert!(resolver_url("https://example.com/x", &registro, &list).is_err());
    assert!(parse_github_url("https://github.com/o/r/pull/3").is_none());
    assert!(parse_github_url("https://github.com/o/r/issues/0").is_none());
}

#[test]
fn lista_pagina_com_cursor_busca_e_detalhe_que_nunca_fica_vazio() {
    let mut list = Vec::new();
    for n in 0..(DEFAULT_LIST_LIMIT + 3) {
        issues::create(&mut list, &format!("Item {n}"), "", "", "", "", n as i64).unwrap();
    }
    let (primeira, cursor) = pagina(&list, ListState::All, "", 0, DEFAULT_LIST_LIMIT);
    assert_eq!(primeira.len(), DEFAULT_LIST_LIMIT);
    assert_eq!(primeira[0].title, format!("Item {}", DEFAULT_LIST_LIMIT + 2));
    let (resto, fim) = pagina(&list, ListState::All, "", cursor.unwrap(), DEFAULT_LIST_LIMIT);
    assert_eq!((resto.len(), fim), (3, None));
    assert_eq!(pagina(&list, ListState::Open, "item 7", 0, 10).0.len(), 1);
    assert_eq!(tracker_detail("  "), "O rastreador de issues falhou.");
    assert_eq!(tracker_detail(" limite "), "limite");
    assert_eq!(list_cursor_key("github.com", "Owner/Repo"), "github.com owner/repo");
    assert_eq!(repo_do_remoto("git@github.com:o/r.git").as_deref(), Some("o/r"));
    assert_eq!(repo_do_remoto("https://github.com/o/r").as_deref(), Some("o/r"));
    assert_eq!(repo_do_remoto("https://gitlab.com/o/r"), None);
}

#[test]
fn escrita_no_github_vai_pela_gh_com_o_texto_na_entrada_padrao() {
    let (args, stdin) = gh_issue_args("o/r#12", &OperacaoGh::Comentar(" Reproduzi; \"aspas\" ".into())).unwrap();
    assert_eq!(args, ["issue", "comment", "12", "--repo", "o/r", "--body-file", "-"]);
    assert_eq!(stdin.as_deref(), Some("Reproduzi; \"aspas\""));
    assert_eq!(gh_issue_args("o/r#12", &OperacaoGh::Fechar).unwrap().0, ["issue", "close", "12", "--repo", "o/r"]);
    assert_eq!(gh_issue_args("o/r#12", &OperacaoGh::Reabrir).unwrap().0[1], "reopen");
    let (edit, corpo) = gh_issue_args("o/r#3", &OperacaoGh::Editar { title: " T ".into(), body: "B".into() }).unwrap();
    assert_eq!(edit, ["issue", "edit", "3", "--repo", "o/r", "--title", "T", "--body-file", "-"]);
    assert_eq!(corpo.as_deref(), Some("B"));
    assert!(gh_issue_args("RZ-1", &OperacaoGh::Fechar).is_none());
    assert!(gh_issue_args("o/r#0", &OperacaoGh::Fechar).is_none());
    assert!(gh_issue_args("a/b/c#1", &OperacaoGh::Fechar).is_none());

    let registro = registro_padrao();
    let mut list = Vec::new();
    importar_github(&mut list, "o/r", &[(12, "Bug".into(), String::new(), String::new())], 1);
    aplicar_gh(&mut list, &registro, "o/r#12", &OperacaoGh::Comentar("ok".into()), 2).unwrap();
    aplicar_gh(&mut list, &registro, "o/r#12", &OperacaoGh::Fechar, 3).unwrap();
    assert_eq!((list[0].comments.len(), list[0].category), (1, Category::Closed));
}
