// Busca da paleta: palavra inteira > começo > juntas/erro > meio, recência e escolhas reordenam, mensagens e realce (porte do paletteSearch.test.ts).
use crate::contratos::busca_paleta::*;

const DAY: i64 = 86_400_000;
const NOW: i64 = 1_792_713_600_000; // 2026-10-23T00:00:00Z

fn th(title: &str) -> ThreadSearchSubject {
    ThreadSearchSubject { title: title.into(), activity_at: Some(NOW - 30 * DAY), ..Default::default() }
}

fn opens(opened_at: i64, score: f64, picks: &[(&str, i64)]) -> Option<ThreadOpenStats> {
    Some(ThreadOpenStats { opened_at, score, picks: picks.iter().map(|(q, at)| ThreadPick { query: (*q).into(), at: *at }).collect() })
}

fn rank_titles(query: &str, threads: &[ThreadSearchSubject]) -> Vec<String> {
    let q = fold_search_query(query);
    rank_search_items(threads, |s, typos| score_thread_search(&q, s, NOW, ThreadSearchOptions { typos, no_picks: false })).into_iter().map(|(t, _)| t.title).collect()
}

fn score(q: &str, t: &ThreadSearchSubject) -> Option<ThreadSearchMatch> {
    score_thread_search(q, t, NOW, ThreadSearchOptions::default())
}

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|x| x.to_string()).collect()
}

#[test]
fn palavra_inteira_vence_comeco_que_vence_meio_mais_novo() {
    let auth = [ThreadSearchSubject { activity_at: Some(NOW), ..th("Fix oauth redirect") }, th("Authentication cleanup"), th("Share auth across worktrees")];
    assert_eq!(rank_titles("auth", &auth), v(&["Share auth across worktrees", "Authentication cleanup", "Fix oauth redirect"]));
    let share = [
        ThreadSearchSubject { activity_at: Some(NOW), opens: opens(NOW, 12.0, &[]), ..th("Share authentication cleanup") },
        ThreadSearchSubject { activity_at: Some(NOW - 90 * DAY), ..th("Auth across worktrees to share") },
    ];
    assert_eq!(rank_titles("share auth", &share), v(&["Auth across worktrees to share", "Share authentication cleanup"]));
    let fix = [
        ThreadSearchSubject { activity_at: Some(NOW - 200 * DAY), ..th("Fix sidebar") },
        ThreadSearchSubject { activity_at: Some(NOW), opens: opens(NOW, 12.0, &[]), ..th("Fix crash in sidebar") },
        ThreadSearchSubject { activity_at: Some(NOW), opens: opens(NOW, 6.0, &[]), ..th("Fix sidebar input focus") },
    ];
    assert_eq!(rank_titles("fix in sidebar", &fix), v(&["Fix crash in sidebar", "Fix sidebar input focus", "Fix sidebar"]));
    let and = [ThreadSearchSubject { activity_at: Some(NOW - 200 * DAY), ..th("Fix auth and sync") }, ThreadSearchSubject { activity_at: Some(NOW), opens: opens(NOW, 12.0, &[]), ..th("Android build") }];
    assert_eq!(rank_titles("and", &and), v(&["Android build", "Fix auth and sync"]));
}

#[test]
fn camelcase_hifen_caminho_e_digito_comecam_palavra() {
    let starts = |t: &str, q: &str| score(q, &th(t)).map(|m| m.ranges);
    assert_eq!(starts("useThreadSearch hook", "search"), Some(vec![SearchRange { start: 9, end: 15 }]));
    assert_eq!(starts("fix/sidebar-perf", "perf"), Some(vec![SearchRange { start: 12, end: 16 }]));
    assert_eq!(starts("Upgrade to pnpm12", "12"), Some(vec![SearchRange { start: 15, end: 17 }]));
    assert_eq!(starts("Fix JSONSchema parsing", "sch"), Some(vec![SearchRange { start: 8, end: 11 }]));
    assert_eq!(starts("Fix HTTPServer crash", "ser"), Some(vec![SearchRange { start: 8, end: 11 }]));
    assert_eq!(starts("Rename index.ts", ".ts"), Some(vec![SearchRange { start: 12, end: 15 }]));
    assert!(score("githuba", &th("GitHubActions setup")).unwrap().quality < 1.0);
    assert_eq!(rank_titles(".ts", &[th("Fix parser.tsx"), th("Rename index.ts")]), v(&["Rename index.ts", "Fix parser.tsx"]));
    assert!(score("ci", &th("Decision log")).is_none());
}

#[test]
fn recencia_e_aberturas_desempatam() {
    let a = [ThreadSearchSubject { activity_at: Some(NOW - 20 * DAY), ..th("Goldbug epilogue") }, ThreadSearchSubject { activity_at: Some(NOW - DAY), ..th("Goldbug processes") }];
    assert_eq!(rank_titles("goldbug", &a), v(&["Goldbug processes", "Goldbug epilogue"]));
    let b = [ThreadSearchSubject { activity_at: Some(NOW - DAY), ..th("Goldbug processes") }, ThreadSearchSubject { activity_at: Some(NOW - 40 * DAY), opens: opens(NOW - DAY, 12.0, &[]), ..th("Goldbug notes") }];
    assert_eq!(rank_titles("goldbug", &b), v(&["Goldbug notes", "Goldbug processes"]));
}

#[test]
fn escolha_para_a_busca_sobe_a_conversa() {
    let threads = [ThreadSearchSubject { opens: opens(NOW - 5 * DAY, 1.0, &[("rel", NOW - 5 * DAY)]), ..th("Release checklist") }, ThreadSearchSubject { activity_at: Some(NOW), ..th("Relay pairing") }];
    assert_eq!(rank_titles("rel", &threads), v(&["Release checklist", "Relay pairing"]));
    let oauth = [ThreadSearchSubject { opens: opens(NOW - DAY, 1.0, &[("auth", NOW - DAY)]), ..th("Fix oauth redirect") }, th("Share auth across worktrees")];
    assert_eq!(rank_titles("auth", &oauth), v(&["Share auth across worktrees", "Fix oauth redirect"]));
    assert_eq!(rank_titles("re", &threads), v(&["Relay pairing", "Release checklist"]));
    assert_eq!(rank_titles("rela", &threads), v(&["Relay pairing"]));
    let stale = [ThreadSearchSubject { opens: opens(NOW - 90 * DAY, 1.0, &[("rel", NOW - 90 * DAY)]), ..th("Release checklist") }, ThreadSearchSubject { activity_at: Some(NOW), ..th("Relay pairing") }];
    assert_eq!(rank_titles("rel", &stale), v(&["Relay pairing", "Release checklist"]));
    let reopened = [ThreadSearchSubject { opens: opens(NOW - DAY, 2.0, &[("rel", NOW - 30 * DAY)]), ..th("Release checklist") }, ThreadSearchSubject { opens: opens(NOW - DAY, 1.0, &[("rel", NOW - DAY)]), ..th("Relay pairing") }];
    assert_eq!(rank_titles("rel", &reopened), v(&["Relay pairing", "Release checklist"]));
    let repicked = [ThreadSearchSubject { opens: opens(NOW - DAY, 1.0, &[("deploy", NOW - DAY)]), ..th("Deploy") }, ThreadSearchSubject { opens: opens(NOW, 1.0, &[("deploy", NOW)]), ..th("Deploy timeout on Railway") }];
    assert_eq!(rank_titles("deploy", &repicked), v(&["Deploy timeout on Railway", "Deploy"]));
    let exact = [ThreadSearchSubject { opens: opens(NOW, 2.0, &[("fix browser", NOW), ("fix", NOW - 2 * DAY)]), ..th("Fix browser") }, ThreadSearchSubject { opens: opens(NOW - DAY, 1.0, &[("fix", NOW - DAY)]), ..th("Fix sidebar") }];
    assert_eq!(rank_titles("fix", &exact), v(&["Fix sidebar", "Fix browser"]));
    let named = [ThreadSearchSubject { opens: opens(NOW, 1.0, &[("lakebed perf", NOW)]), ..th("Lakebed perf audit") }, th("Lakebed")];
    assert_eq!(rank_titles("lakebed", &named), v(&["Lakebed", "Lakebed perf audit"]));
}

#[test]
fn ramo_com_prefixo_de_worktree_e_titulo_acima_do_prefixo() {
    let s = ThreadSearchSubject { branch: Some("t3/cmdk-search-v2".into()), ..th("Cmd+K search") };
    assert!(score(&fold_search_query("t3/cmdk-search-v2"), &s).is_some());
    assert!(score(&fold_search_query("t3/cmdk"), &s).is_some());
    let busy = |t: &str| ThreadSearchSubject { activity_at: Some(NOW), opens: opens(NOW, 6.0, &[]), ..th(t) };
    let a = [
        ThreadSearchSubject { branch: Some("t3/diagnose-connect".into()), project_title: Some("t3code".into()), ..busy("Diagnose Connect provisioning failures") },
        ThreadSearchSubject { project_title: Some("t3code".into()), ..th("T3 Connect Tunnel Lifecycle Review") },
    ];
    assert_eq!(rank_titles("t3 connect", &a)[0], "T3 Connect Tunnel Lifecycle Review");
    let b = [
        ThreadSearchSubject { project_title: Some("t3code".into()), branch: Some("t3code/sidebar".into()), ..busy("Fix sidebar lag") },
        ThreadSearchSubject { project_title: Some("slophouse".into()), ..th("T3 Code vs Gemini Token Volume") },
    ];
    assert_eq!(rank_titles("t3code", &b)[0], "T3 Code vs Gemini Token Volume");
}

#[test]
fn numero_de_pr_ramo_e_projeto_com_todo_token_em_algum_lugar() {
    let s = ThreadSearchSubject {
        branch: Some("t3/trim-mcp-models".into()),
        project_title: Some("t3code".into()),
        pull_requests: vec![PullRequestSubject { number: 22889, title: Some("Smaller MCP payloads".into()), references: vec![] }],
        ..th("Trim model lists")
    };
    for q in ["#22889", "22889", "trim mcp", "payloads t3code", "models trim"] {
        assert!(score(&fold_search_query(q), &s).is_some(), "{q}");
    }
    assert!(score("trim lakebed", &s).is_none());
}

#[test]
fn perdoa_um_erro_so_quando_nada_casa_exato() {
    let threads = [th("Hosting alternatives to Railway"), th("Trim MCP model lists")];
    assert_eq!(rank_titles("railwya", &threads), v(&["Hosting alternatives to Railway"]));
    assert_eq!(rank_titles("trim mpc", &threads), v(&["Trim MCP model lists"]));
    assert_eq!(rank_titles("drga", &[th("Restore drag handles"), th("Organize indicators")]), v(&["Restore drag handles"]));
    let stats = ThreadSearchSubject { pull_requests: vec![PullRequestSubject { number: 22189, ..Default::default() }], ..th("Stats") };
    assert!(rank_titles("22889", &[stats]).is_empty());
    assert_eq!(rank_titles("t3coed", &[th("t3code perf audit"), th("Other")]), v(&["t3code perf audit"]));
    assert_eq!(rank_titles("oath2", &[th("Fix oauth2 redirect")]), v(&["Fix oauth2 redirect"]));
    assert_eq!(rank_titles("ilde", &[th("Typesafe App Builder"), th("De-risk idle tunnel cleanup")]), v(&["De-risk idle tunnel cleanup", "Typesafe App Builder"]));
    assert!(rank_titles("ing", &[th("Nightly build fix")]).is_empty());
    assert_eq!(rank_titles("srv", &[th("Server restart"), th("Other")]), v(&["Server restart"]));
    assert_eq!(rank_titles("sidb", &[th("Fix sidebar lag")]), v(&["Fix sidebar lag"]));
    assert!(rank_titles("cron", &[th("Config cleanup")]).is_empty());
    assert_eq!(rank_titles("fix the sidebar", &[th("Fix Sidebar Lag")]), v(&["Fix Sidebar Lag"]));
    assert!(rank_titles("the", &[th("Fix sidebar lag")]).is_empty());
    assert_eq!(rank_titles("don't", &[th("Don\u{2019}t merge yet")]), v(&["Don\u{2019}t merge yet"]));
    assert_eq!(rank_titles("githbu", &[th("GitHub API usage"), th("Other")]), v(&["GitHub API usage"]));
    assert_eq!(rank_titles("macso", &[th("Fix macOS window"), th("Other")]), v(&["Fix macOS window"]));
    assert_eq!(rank_titles("cmd enter", &[th("Fix Cmd+Enter"), th("Open links external")]), v(&["Fix Cmd+Enter"]));
}

#[test]
fn buscas_que_dobram_para_vazio() {
    assert_eq!(rank_titles("# fix", &[th("Fix sidebar lag")]), v(&["Fix sidebar lag"]));
    assert!(rank_titles("#", &[th("Fix sidebar lag")]).is_empty());
    assert!(rank_titles("\u{B4}\u{B4}\u{B4}", &[th("Fix sidebar lag")]).is_empty());
    assert!(score_search_terms("# fix", &["Fix sidebar"], false).is_none());
    assert!(find_search_token_ranges("Fix sidebar", "\u{B4}\u{B4}\u{B4}").is_empty());
    assert!(message_matcher("\u{B4}\u{B4}\u{B4}")("Fix sidebar").is_none());
}

#[test]
fn dica_diz_qual_campo_casou_quando_o_titulo_nao_mostra() {
    let espalhado = ThreadSearchSubject {
        pull_requests: vec![
            PullRequestSubject { number: 22645, title: Some("fix model picker".into()), references: vec![] },
            PullRequestSubject { number: 22649, title: Some("CI speedups".into()), references: vec![] },
        ],
        ..th("eMudhra certificate update request")
    };
    assert!(score("fix ci", &espalhado).is_none());
    let lakebed = ThreadSearchSubject {
        project_title: Some("lakebed".into()),
        pull_requests: vec![PullRequestSubject { number: 243, title: Some("perf: faster cold starts".into()), references: vec![] }],
        ..th("Weekly notes")
    };
    assert_eq!(
        score("lakebed perf", &lakebed).unwrap().explain,
        Some(SearchMatchHint { field: SearchMatchHintField::PullRequest, label: "PR".into(), text: "#243 perf: faster cold starts".into(), ranges: vec![SearchRange { start: 5, end: 9 }] })
    );
    let s = ThreadSearchSubject {
        branch: Some("t3/cleanup-payloads".into()),
        pull_requests: vec![PullRequestSubject { number: 22889, title: Some("Smaller MCP payloads".into()), references: vec![] }],
        ..th("Trim model lists")
    };
    for q in ["#22889", "pr 22889", "pr22889", "pull request #22889"] {
        assert_eq!(
            score(&fold_search_query(q), &s).unwrap().explain,
            Some(SearchMatchHint { field: SearchMatchHintField::PullRequest, label: "PR".into(), text: "#22889 Smaller MCP payloads".into(), ranges: vec![SearchRange { start: 1, end: 6 }] }),
            "{q}"
        );
    }
    assert_eq!(
        score("cleanup", &s).unwrap().explain,
        Some(SearchMatchHint { field: SearchMatchHintField::Branch, label: "Branch".into(), text: "cleanup-payloads".into(), ranges: vec![SearchRange { start: 0, end: 7 }] })
    );
    assert_eq!(score("trim", &s).unwrap().explain, None);
    let flat = ThreadSearchSubject { branch: Some("t3-abcd1234".into()), ..th("Add search") };
    assert!(score("t3", &flat).is_none());
    assert!(score("t3 connect", &flat).is_none());
    assert!(score("abcd1234", &flat).is_some());
    let flat_c = ThreadSearchSubject { project_title: Some("connect".into()), ..flat.clone() };
    for q in ["t3-abcd", "t3-abcd1234 connect", "connect t3-abcd1234"] {
        assert!(score(q, &flat_c).is_some(), "{q}");
    }
}

#[test]
fn letras_e_numeros_juntos_e_palavras_juntas() {
    let threads = [th("Upgrade to pnpm 12"), th("GPT-5 eval"), th("iOS 26 support"), th("Other")];
    assert_eq!(rank_titles("pnpm12", &threads), v(&["Upgrade to pnpm 12"]));
    assert_eq!(rank_titles("gpt5", &threads), v(&["GPT-5 eval"]));
    assert_eq!(rank_titles("ios26", &threads), v(&["iOS 26 support"]));
    assert!(rank_titles("pnpm13", &threads).is_empty());
    let t = [th("VS Code extension settings"), th("Fix UI bug in sidebar"), th("I plan to open source all of lakebed in the next few weeks")];
    assert_eq!(rank_titles("vscode", &t), v(&["VS Code extension settings"]));
    assert_eq!(rank_titles("fixuibug", &t), v(&["Fix UI bug in sidebar"]));
    assert!(rank_titles("lint", &t).is_empty());
    assert!(rank_titles("inth", &[th("Show skill names in thread overview")]).is_empty());
    assert!(rank_titles("tos", &[th("Move Client State to Server")]).is_empty());
    assert_eq!(rank_titles("t3co", &[th("T3 Code vs Gemini")]), v(&["T3 Code vs Gemini"]));
    assert_eq!(rank_titles("\"sidebar lag\"", &[th("Fix sidebar lag")]), v(&["Fix sidebar lag"]));
    assert_eq!(rank_titles("cafe\u{301}", &[th("Café menu")]), v(&["Café menu"]));
    assert_eq!(rank_titles("gomod", &[th("Migrate to Go modules")]), v(&["Migrate to Go modules"]));
    assert_eq!(score("vscode", &th("Fixvscode and VS Code")).unwrap().quality, 0.6);
    let r = rank_titles("vscode", &[th("VS Code remote support"), ThreadSearchSubject { branch: Some("vscode".into()), activity_at: Some(NOW - 400 * DAY), ..th("Old work") }]);
    assert!(r.contains(&"VS Code remote support".to_string()));
    assert_eq!(rank_titles("fixsid", &[th("Fix sidebar lag"), th("Unrelated work")]), v(&["Fix sidebar lag"]));
    assert_eq!(rank_titles("fixsid", &[th("Feature: Fix sidebar lag")]), v(&["Feature: Fix sidebar lag"]));
    assert_eq!(score("fixsid", &th("Fix sidebar lag")).unwrap().ranges, vec![SearchRange { start: 0, end: 3 }, SearchRange { start: 4, end: 7 }]);
    assert!(rank_titles("fsl", &[th("Fix sidebar lag")]).is_empty());
}

#[test]
fn emoji_cjk_e_escolha_guardada() {
    assert_eq!(picked_query(&format!("{}🚀", "a".repeat(31))), "a".repeat(31));
    assert_eq!(picked_query("  Upl "), "upl");
    let spaced = "investigate    workspace thread reset bug";
    assert_eq!(picked_query(spaced), picked_query(&fold_search_query(spaced)));
    assert_eq!(rank_titles("🚀", &[th("🚀 Launch checklist"), th("Launch notes")]), v(&["🚀 Launch checklist"]));
    assert!(score("搜索", &th("实现全文搜索")).is_some());
    assert!(score("検索", &th("新しい検索機能")).is_some());
}

#[test]
fn nada_em_vez_de_conversa_sem_relacao_e_referencias_com_numero() {
    let threads = [
        th("Projectless threads without Git"),
        th("Concern about connection setup"),
        th("Simplify worktree thread creation"),
        th("Start a new conversation"),
        th("Setting up the sentinel"),
        th("I plan to open source all of lakebed in the next few weeks"),
        th("Design notes"),
        th("Link pull request to thread"),
    ];
    for q in ["posthog", "cron", "stripe", "gpu", "fxsb", "lint", "deno"] {
        assert!(rank_titles(q, &threads).is_empty(), "{q}");
    }
    let s = ThreadSearchSubject {
        id: Some("thread-5fe6f59c-4976".into()),
        environment_label: Some("BeeBox".into()),
        pull_requests: vec![PullRequestSubject { number: 22889, title: None, references: v(&["pingdotgg/t3code#22889", "https://github.com/pingdotgg/t3code/pull/22889"]) }],
        ..th("Trim model lists")
    };
    for q in ["t3code#22889", "github.com/pingdotgg/t3code/pull/22889", "https://github.com/pingdotgg/t3code/pull/22889/files", "5fe6f59c", "beebox"] {
        assert!(score(&fold_search_query(q), &s).is_some(), "{q}");
    }
    assert!(score("github.com", &s).is_none());
    for q in ["github.com/pingdotgg/t3code/pull/2288", "t3code#2288"] {
        assert!(score(&fold_search_query(q), &s).is_none(), "{q}");
    }
}

#[test]
fn palavra_inteira_em_conversa_quieta_acima_de_meio_em_conversa_aberta_todo_dia() {
    let mut o = record_thread_open(None, NOW - 60 * DAY, None);
    for d in (1..=59).rev() {
        o = record_thread_open(Some(&o), NOW - d * DAY, None);
    }
    let t = [ThreadSearchSubject { activity_at: Some(NOW), opens: Some(o), ..th("Fix oauth redirect") }, ThreadSearchSubject { activity_at: Some(NOW - 90 * DAY), ..th("Share auth across worktrees") }];
    assert_eq!(rank_titles("auth", &t), v(&["Share auth across worktrees", "Fix oauth redirect"]));
}

#[derive(Clone)]
struct Msg {
    key: &'static str,
    quality: Option<f64>,
    hits: Option<u64>,
}
impl MensagemCasada for Msg {
    fn quality(&self) -> Option<f64> {
        self.quality
    }
    fn hits(&self) -> Option<u64> {
        self.hits
    }
    fn message_created_at(&self) -> Option<&str> {
        None
    }
}

#[test]
fn mensagens_por_palavra_depois_escolha_qualidade_e_uso() {
    let subjects: Vec<(&str, ThreadSearchSubject)> = vec![
        ("a-word", th("A word")),
        ("a-word-2", th("A word too")),
        ("b-prefix", th("B prefix")),
        ("b-recent", ThreadSearchSubject { activity_at: Some(NOW), ..th("B recent") }),
        ("b-picked", ThreadSearchSubject { opens: opens(NOW - DAY, 1.0, &[("needle", NOW - DAY)]), ..th("B picked") }),
        ("c-titled", th("Needle cleanup")),
    ];
    let get = |m: &Msg| subjects.iter().find(|(k, _)| *k == m.key).map(|(_, s)| s);
    let m = |key, q| Msg { key, quality: Some(q), hits: None };
    let matches = vec![m("a-word", 1.0), m("a-word-2", 1.0), m("b-prefix", 0.8), m("b-recent", 1.0), m("b-picked", 0.8)];
    let keys: Vec<&str> = rank_message_matches(&matches, get, "needle", NOW, false, false).iter().map(|x| x.key).collect();
    assert_eq!(keys, vec!["b-picked", "b-recent", "a-word", "a-word-2", "b-prefix"]);
    let mut com_titulo = vec![m("c-titled", 1.0)];
    com_titulo.extend(matches);
    let keys: Vec<&str> = rank_message_matches(&com_titulo, get, "needle", NOW, false, true).iter().map(|x| x.key).collect();
    assert!(!keys.contains(&"c-titled"));

    let s2: Vec<(&str, ThreadSearchSubject)> = vec![
        ("mention", ThreadSearchSubject { activity_at: Some(NOW - 3 * DAY), opens: opens(NOW, 1.0, &[]), ..th("Mention") }),
        ("about", ThreadSearchSubject { activity_at: Some(NOW - 48 * DAY), ..th("About it") }),
    ];
    let get2 = |m: &Msg| s2.iter().find(|(k, _)| *k == m.key).map(|(_, s)| s);
    let mm = vec![Msg { key: "mention", quality: Some(1.0), hits: Some(1) }, Msg { key: "about", quality: Some(1.0), hits: Some(21) }];
    assert_eq!(rank_message_matches(&mm, get2, "tailscale", NOW, false, false).iter().map(|x| x.key).collect::<Vec<_>>(), vec!["about", "mention"]);

    let s3: Vec<(&str, ThreadSearchSubject)> = vec![("busy", ThreadSearchSubject { activity_at: Some(NOW), opens: opens(NOW, 20.0, &[]), ..th("Busy") }), ("quiet", th("Quiet"))];
    let get3 = |m: &Msg| s3.iter().find(|(k, _)| *k == m.key).map(|(_, s)| s);
    let m3 = vec![m("busy", 0.3), m("quiet", 1.0)];
    assert_eq!(rank_message_matches(&m3, get3, "rust", NOW, false, false).iter().map(|x| x.key).collect::<Vec<_>>(), vec!["quiet", "busy"]);
}

#[test]
fn grupos_pela_melhor_e_palavras_chave_sem_erro() {
    let groups = vec![("actions", v(&["Open settings", "New thread"])), ("threads", v(&["Settings sync rewrite", "Thread settings"])), ("projects", v(&["Settings app"]))];
    let r = rank_search_groups(&groups, |item, typos, _| score_search_terms("settings", &[item.as_str()], typos));
    let got: Vec<(&str, Vec<String>)> = r.into_iter().map(|(g, v)| (g, v.into_iter().map(|(i, _)| i).collect())).collect();
    assert_eq!(got, vec![("actions", v(&["Open settings"])), ("threads", v(&["Settings sync rewrite", "Thread settings"])), ("projects", v(&["Settings app"]))]);

    assert!(score_search_terms("arch", &["Search project contents"], false).is_none());
    assert!(score("arch", &ThreadSearchSubject { branch: Some("research-extension-system".into()), ..th("Notes") }).is_none());
    assert_eq!(score("arch", &th("Research notes")).unwrap().quality, 0.3);

    let g2 = vec![("actions", vec![v(&["Open settings", "preferences", "keybindings"])]), ("settings", vec![v(&["Keybindings", "General"])])];
    let r2 = rank_search_groups(&g2, |terms, typos, _| {
        let t: Vec<&str> = terms.iter().map(String::as_str).collect();
        score_search_terms("keybindngs", &t, typos)
    });
    assert_eq!(r2.iter().map(|(g, _)| *g).collect::<Vec<_>>(), vec!["settings"]);
    assert!(score_search_terms("duckdb", &["Search engine", "duckduckgo"], true).is_none());
    assert!(score_search_terms("rust", &["GitHub sharing", "trusted"], false).is_none());
    assert!(score_search_terms("the ci", &["Context window indicator", "circle"], false).is_none());
}

#[test]
fn registrar_abertura_decai_junta_reaberturas_e_guarda_escolhas() {
    let first = record_thread_open(None, NOW, Some("  Upl "));
    assert_eq!(first, ThreadOpenStats { opened_at: NOW, score: 1.0, picks: vec![ThreadPick { query: "upl".into(), at: NOW }] });
    let reopened = record_thread_open(Some(&first), NOW + 60_000, Some("uploadthing"));
    assert_eq!(reopened, ThreadOpenStats { opened_at: NOW, score: 1.0, picks: vec![ThreadPick { query: "uploadthing".into(), at: NOW + 60_000 }, ThreadPick { query: "upl".into(), at: NOW }] });
    let later = record_thread_open(Some(&reopened), NOW + SEARCH_RECENCY_HALF_LIFE_MS, Some(&"x".repeat(50)));
    assert_eq!(later.score, 1.5);
    assert_eq!(later.picks.iter().map(|p| p.query.clone()).collect::<Vec<_>>(), vec!["x".repeat(32), "uploadthing".into(), "upl".into()]);
    let repicked = record_thread_open(Some(&later), later.opened_at + DAY, Some("upl"));
    assert_eq!(
        repicked.picks,
        vec![ThreadPick { query: "upl".into(), at: later.opened_at + DAY }, ThreadPick { query: "x".repeat(32), at: later.opened_at }, ThreadPick { query: "uploadthing".into(), at: NOW + 60_000 }]
    );
    let velho = ThreadOpenStats { opened_at: NOW - 30 * DAY, score: 1.0, picks: vec![ThreadPick { query: "old".into(), at: NOW - 30 * DAY }] };
    assert_eq!(record_thread_open(Some(&velho), NOW, Some("new")).picks, vec![ThreadPick { query: "new".into(), at: NOW }]);
    let deploy = [
        ThreadSearchSubject { opens: opens(NOW, 2.0, &[("scripts", NOW), ("deploy", NOW - 60 * DAY)]), ..th("Deploy notes") },
        ThreadSearchSubject { opens: opens(NOW - DAY, 1.0, &[("deploy", NOW - DAY)]), ..th("Deploy timeout") },
    ];
    assert_eq!(rank_titles("deploy", &deploy), v(&["Deploy timeout", "Deploy notes"]));
}

#[test]
fn realce_volta_ao_texto_original_e_pula_tokens_curtos() {
    assert_eq!(find_search_token_ranges("Le Café résumé ci", "CAFE resume ci"), vec![SearchRange { start: 3, end: 7 }, SearchRange { start: 8, end: 14 }]);
    assert_eq!(find_search_token_ranges("drafts, enableFTS", "fts"), vec![SearchRange { start: 14, end: 17 }]);
    assert_eq!(find_search_token_ranges("Open handlers.ts", ".ts"), vec![SearchRange { start: 13, end: 16 }]);
    let partes = split_search_text("Le Café", &[SearchRange { start: 3, end: 7 }]);
    assert_eq!(partes, vec![SearchTextPart { text: "Le ".into(), highlighted: false, start: 0 }, SearchTextPart { text: "Café".into(), highlighted: true, start: 3 }]);
    assert_eq!(split_search_text("", &[]), vec![SearchTextPart { text: "".into(), highlighted: false, start: 0 }]);
}

fn mm(text: &str, q: &str) -> Option<MessageMatch> {
    message_matcher(q)(text)
}
fn mq(text: &str, q: &str) -> Option<f64> {
    mm(text, q).map(|m| m.quality)
}
fn off(text: &str, at: &str) -> usize {
    text[..text.find(at).unwrap()].chars().count()
}

#[test]
fn mensagens_palavras_curtas_no_inicio_e_frases_juntas() {
    let text = format!("Saved the drafts. {}Then enableFTS and Enable FTS.", "More notes. ".repeat(40));
    let fts = mm(&text, "fts").unwrap();
    assert_eq!(fts.quality, 1.0);
    assert!(text.chars().skip(fts.offset).collect::<String>().starts_with("FTS and"));
    assert!(mm("saved two drafts", "fts").is_none());
    assert_eq!(mm("We trust the build", "rust"), Some(MessageMatch { quality: 0.3, offset: 4 }));
    assert_eq!(mm("Rust and trust", "rust"), Some(MessageMatch { quality: 1.0, offset: 0 }));
    assert_eq!(mm("Use the sidebar", "\"sidebar\""), Some(MessageMatch { quality: 1.0, offset: 8 }));
    let casos: &[(&str, &str, Option<(f64, usize)>)] = &[
        ("model mode mode", "mode", Some((1.0, 6))),
        ("xmode model models", "mode", Some((0.8, 6))),
        ("model models", "mode", Some((0.8, 0))),
        ("xmode ymode", "mode", Some((0.3, 1))),
        ("mode mode", "mode", Some((1.0, 0))),
        ("fts fts", "fts", Some((1.0, 0))),
        ("the theme", "he", None),
        ("he theme", "he", Some((1.0, 0))),
        ("notes", "", Some((1.0, 0))),
        ("", "notes", None),
        ("same same same", "same same", Some((1.25, 0))),
        ("7cafe52bb8 cafe cafe", "cafe", Some((1.0, 11))),
        ("7cafe52bb8 7cafe52bb8", "7cafe52", Some((1.0, 0))),
        ("明天部署部署到生产环境", "部署", Some((1.0, 2))),
        ("gannet\u{2019}s gannet's", "gannet's", Some((1.0, 9))),
        ("gannet's gannet\u{2019}s", "gannet\u{2019}s", Some((1.0, 0))),
    ];
    for (t, q, e) in casos {
        assert_eq!(mm(t, q), e.map(|(quality, offset)| MessageMatch { quality, offset }), "{q} em {t}");
    }
    let together = "Run the tests, then vp run dev to check";
    assert_eq!(mm(together, "vp run dev"), Some(MessageMatch { quality: 1.25, offset: off(together, "vp run dev") }));
    assert_eq!(mq("dev notes: vp is slow, run it", "vp run dev"), Some(1.1));
    let far = format!("run the tests. {}Then dev mode, then vp", "More notes. ".repeat(10));
    assert_eq!(mq(&far, "vp run dev"), Some(1.0));
    assert_eq!(mq("I don\u{2019}t know why", "don't know"), Some(1.25));
    assert_eq!(mq("Le Café open late", "cafe open"), Some(1.25));
    assert_eq!(mq("The cafe open late", "café open"), Some(1.25));
    let phrase = format!("The plan. {}Since the last fix, the sidebar works", "More notes. ".repeat(10));
    assert_eq!(mm(&phrase, "fix the sidebar").unwrap().offset, off(&phrase, "fix,"));
    let apart = format!("The lakebed app. {}Lakebed page perf is slow", "Notes. ".repeat(30));
    assert!(apart.chars().skip(mm(&apart, "lakebed perf").unwrap().offset).collect::<String>().starts_with("Lakebed page"));
    let prefix = format!("fix {}prefix has CI", "unrelated words ".repeat(40));
    assert_eq!(mm(&prefix, "fix ci").unwrap().offset, 0);
    assert!(mm("see commit 7cafe52bb8", "cafe").is_none());
    assert_eq!(mm("see commit 7cafe52bb8", "7cafe52"), Some(MessageMatch { quality: 1.0, offset: 11 }));
    assert_eq!(mq("7cafe52bb8, then the cafe", "cafe"), Some(1.0));
    assert_eq!(mq("model settings", "mode"), Some(0.8));
    assert_eq!(mm("The model and the mode switch", "mode"), Some(MessageMatch { quality: 1.0, offset: 18 }));
    assert_eq!(mq("v12rc build", "rc"), Some(1.0));
    assert_eq!(mq("Fix the CLIAdapter state", "ada"), Some(0.8));
    assert!(mm("Switch off the connection", "switch on").is_none());
    assert!(mm("Upgrade pnpm 512 today", "pnpm 12").is_none());
    assert_eq!(mq("Upgrade to pnpm12 today", "pnpm 12"), Some(1.0));
    assert_eq!(mq("Fix circle rendering", "fix ci"), Some(1.0));
    assert_eq!(mq("Fix CI failures", "fix ci"), Some(1.25));
    assert_eq!(mq("Upgrade pnpm 123 today", "pnpm 12"), Some(1.0));
    assert_eq!(mq("Rename the file to index.ts", ".ts"), Some(1.0));
}

#[test]
fn mensagens_acham_palavras_por_caixa_e_acento() {
    assert_eq!(mm("This addresses Résumé indexing", "res").unwrap().offset, 15);
    assert_eq!(mm("Le CAFÉ ouvert", "cafe"), Some(MessageMatch { quality: 1.0, offset: 3 }));
    assert_eq!(mm("The cafeteria, then the Café", "cafe"), Some(MessageMatch { quality: 1.0, offset: 24 }));
    assert_eq!(mm("I presume this. Résumé indexing", "resume"), Some(MessageMatch { quality: 1.0, offset: 16 }));
    assert_eq!(mm("明天部署到生产环境", "部署").unwrap().offset, 2);
    assert_eq!(mm("Properties: tiếng Việt support", "tie").unwrap().offset, 12);
    assert_eq!(mm("Properties: tie\u{301}ng support", "tie").unwrap().offset, 12);
    assert_eq!(mm("İ Enable fts and model", "fts").unwrap().offset, 9);
    assert_eq!(mq("İ Enable fts and model", "model"), Some(1.0));
    assert_eq!(mm("Trip to İstanbul", "İstanbul"), Some(MessageMatch { quality: 1.0, offset: 8 }));
    for (t, q, (quality, offset)) in [
        ("İ cafeteria Café CAFÉ", "cafe", (1.0, 12)),
        ("Café cafe", "cafe", (1.0, 5)),
        ("İ Café Café", "café", (1.0, 2)),
        ("İ Résumé Résumé", "resume", (1.0, 2)),
        ("İ résuméprefix résumé", "resume", (1.0, 15)),
    ] {
        assert_eq!(mm(t, q), Some(MessageMatch { quality, offset }), "{q} em {t}");
    }
}
