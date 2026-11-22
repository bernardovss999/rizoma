// Utilitários do cliente T3: data ISO, URL, imagem anexada, idiomas, visões salvas, PR atrasado, preparo da worktree, bytes e atalhos.
use crate::contratos::alvos_estado::*;
use crate::contratos::data_iso::parse_iso_ms;
use crate::contratos::idiomas::*;
use crate::contratos::midia_anexo::*;
use crate::contratos::resposta_pr::*;
use crate::contratos::textos_copia::*;
use crate::contratos::url::parse_url;
use crate::contratos::utilitarios_web::*;
use crate::contratos::visoes_salvas::*;
use crate::contratos::worktree_instantaneo::*;
use std::collections::{BTreeSet, HashMap};

#[test]
fn data_iso_como_date_parse() {
    assert_eq!(parse_iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
    assert_eq!(parse_iso_ms("2026-01-01"), Some(1_767_225_600_000));
    assert_eq!(parse_iso_ms("2026-01-01T03:00:00+03:00"), Some(1_767_225_600_000));
    assert_eq!(parse_iso_ms("2026-01-01T00:00:00.5Z"), Some(1_767_225_600_500));
    assert_eq!(parse_iso_ms("ontem"), None);
    assert_eq!(parse_iso_ms("2026-13-01"), None);
}

#[test]
fn url_analisa_sem_lancar() {
    let u = parse_url("https://GitHub.com:443/a/./b/../c?x=1#f", None).unwrap();
    assert_eq!((u.protocolo.as_str(), u.host.as_str(), u.porta), ("https", "github.com", None));
    assert_eq!(u.caminho, "/a/c");
    assert_eq!(u.busca, "?x=1");
    assert_eq!(u.fragmento, "#f");
    assert_eq!(u.href(), "https://github.com/a/c?x=1#f");
    assert_eq!(parse_url("http://localhost:3000", None).unwrap().porta, Some(3000));
    assert!(parse_url("não é url", None).is_none());
    assert!(parse_url("https://", None).is_none());
    assert!(parse_url("http://x:99999", None).is_none());
    let rel = parse_url("../d?y", Some("https://h.com/a/b/c")).unwrap();
    assert_eq!(rel.href(), "https://h.com/a/d?y");
    assert_eq!(parse_url("/raiz", Some("https://h.com/a/b")).unwrap().href(), "https://h.com/raiz");
    assert!(parse_url("relativo", None).is_none());
    assert_eq!(parse_url("mailto:a@b.c", None).unwrap().caminho, "a@b.c");
}

#[test]
fn imagem_anexada_cabe_em_2000() {
    assert_eq!(fit_image_attachment_size(1999, 800), None);
    assert_eq!(fit_image_attachment_size(2000, 2000), None);
    assert_eq!(fit_image_attachment_size(4000, 3000), Some((2000, 1500)));
    assert_eq!(fit_image_attachment_size(3000, 4001), Some((1500, 2000)));
    assert_eq!(fit_image_attachment_size(100_000, 1), Some((2000, 1)));
    assert_eq!(downscalable_image_mime_type("IMAGE/JPG"), Some(MimeReduzivel::Jpeg));
    assert_eq!(downscalable_image_mime_type("image/png").map(|m| m.como_str()), Some("image/png"));
    assert_eq!(downscalable_image_mime_type("image/gif"), None);
}

#[test]
fn caminho_para_copiar_segue_o_host() {
    assert_eq!(format_file_path_for_clipboard("C:/repo/a.txt", None), "C:\\repo\\a.txt");
    assert_eq!(format_file_path_for_clipboard("/repo/a.txt", None), "/repo/a.txt");
    assert_eq!(format_file_path_for_clipboard("repo/a.txt", Some("D:\\x\\repo\\a.txt")), "repo\\a.txt");
    assert_eq!(MediaActionId::CopyRelativePath.id(), "copy-relative-path");
    assert_eq!(linguagem_de_assembly("s"), Some("asm"));
    assert_eq!(linguagem_de_assembly("rs"), None);
}

#[test]
fn idioma_escolhe_catalogo_e_formato() {
    let sup = ["en", "pt-BR", "zh", "ja"];
    assert_eq!(resolve_locale("pt-BR", &[], &sup, "en"), "pt-BR");
    let e = resolve_locale_selection(SYSTEM_LANGUAGE, &["pt-br", "en-US"], &sup, "en");
    assert_eq!(e, EscolhaDeIdioma { catalog_locale: "pt-BR".into(), formatting_locale: "pt-br".into() });
    // Como no T3, "pt_BR" não casa com "pt-BR" exato nem com um "pt" solto; segue para a próxima tag.
    let e = resolve_locale_selection(SYSTEM_LANGUAGE, &["pt_BR", "en_US"], &sup, "ja");
    assert_eq!(e, EscolhaDeIdioma { catalog_locale: "en".into(), formatting_locale: "en-US".into() });
    let e = resolve_locale_selection("system", &["en-GB"], &sup, "pt-BR");
    assert_eq!((e.catalog_locale.as_str(), e.formatting_locale.as_str()), ("en", "en-GB"));
    // Chinês tradicional só casa com o locale exato; o nosso `zh` é simplificado.
    assert_eq!(resolve_locale("system", &["zh-TW"], &sup, "en"), "en");
    assert_eq!(resolve_locale("system", &["zh-CN"], &sup, "en"), "zh");
    assert_eq!(resolve_locale("klingon", &["xx"], &sup, "en"), "en");
    assert_eq!(native_language_name("pt-BR"), "Português (Brasil)");
    assert_eq!(native_language_name("eo"), "eo");
}

#[test]
fn lista_com_conjuncao() {
    assert_eq!(format_conjunction_list(&[], "pt-BR"), "");
    assert_eq!(format_conjunction_list(&["A"], "pt-BR"), "A");
    assert_eq!(format_conjunction_list(&["A", "B"], "pt-BR"), "A e B");
    assert_eq!(format_conjunction_list(&["A", "B", "C"], "pt-BR"), "A, B e C");
    assert_eq!(format_conjunction_list(&["A", "B", "C"], "en"), "A, B, and C");
}

#[test]
fn nome_de_visao_salva() {
    let v = vec![SavedViewIdentity { id: "1".into(), name: "Minhas".into() }];
    assert_eq!(saved_view_name_error("  ", &v, None).as_deref(), Some("Dê um nome a esta visão."));
    assert!(saved_view_name_error(&"x".repeat(81), &v, None).unwrap().contains("80"));
    assert_eq!(saved_view_name_error(" minhas ", &v, None).as_deref(), Some("Já existe uma visão com este nome."));
    assert_eq!(saved_view_name_error("minhas", &v, Some("1")), None);
    assert_eq!(saved_view_name_error("Outras", &v, None), None);
    assert!(v[0].valida());
}

#[test]
fn resposta_de_pr_atrasada() {
    let pr = |e, u: Option<&str>, o: Option<i64>| PrObservado { estado: e, updated_at: u.map(Into::into), observed_at: o };
    // Merge desfeito por uma resposta velha.
    assert!(is_stale_pull_request_reply(&pr(EstadoPr::Merged, None, None), &pr(EstadoPr::Open, None, Some(9))));
    // A hora do host decide quando difere.
    let a = pr(EstadoPr::Open, Some("2026-01-02T00:00:00Z"), Some(5));
    assert!(is_stale_pull_request_reply(&a, &pr(EstadoPr::Open, Some("2026-01-01T00:00:00Z"), Some(99))));
    assert!(!is_stale_pull_request_reply(&a, &pr(EstadoPr::Closed, Some("2026-01-03T00:00:00Z"), Some(1))));
    // Mesma hora do host: vale a hora da leitura.
    assert!(is_stale_pull_request_reply(&a, &pr(EstadoPr::Open, Some("2026-01-02T00:00:00Z"), Some(4))));
    assert!(!is_stale_pull_request_reply(&a, &pr(EstadoPr::Open, Some("2026-01-02T00:00:00Z"), Some(5))));
    assert!(!is_stale_pull_request_reply(&pr(EstadoPr::Open, None, None), &pr(EstadoPr::Open, None, None)));
}

fn inst(fase: FasePreparo, seq: u64, etapas: &[(&str, StatusEtapa)]) -> InstantaneoPreparo {
    InstantaneoPreparo {
        thread_id: "t".into(),
        phase: fase,
        started_at: "2026-01-01T00:00:00Z".into(),
        ended_at: None,
        branch: Some("feat".into()),
        base_ref: None,
        worktree_path: None,
        setup_script: None,
        stages: etapas
            .iter()
            .map(|(id, s)| EtapaPreparo { id: id.to_string(), status: *s, started_at: None, ended_at: None, percent: None, detail: None, tail: vec![] })
            .collect(),
        error: None,
        sequence: seq,
    }
}

#[test]
fn preparo_da_worktree_visivel() {
    let rodando = inst(FasePreparo::Running, 2, &[("fetch", StatusEtapa::Running)]);
    let feito = inst(FasePreparo::Done, 1, &[("agent", StatusEtapa::Done)]);
    // O vivo mais novo vence o gravado; rodando sempre aparece.
    assert_eq!(resolve_visible_worktree_setup(Some(&rodando), Some(&feito), true, true), Some(&rodando));
    // O gravado mais novo vence o vivo velho.
    let velho = inst(FasePreparo::Running, 0, &[]);
    assert_eq!(resolve_visible_worktree_setup(Some(&velho), Some(&feito), false, false), Some(&feito));
    // Depois do seguimento enviado, some.
    assert_eq!(resolve_visible_worktree_setup(None, Some(&feito), false, true), None);
    // Concluído e com rodada iniciada: some, a não ser que alguma etapa falhou.
    assert_eq!(resolve_visible_worktree_setup(None, Some(&feito), true, false), None);
    let falhou = inst(FasePreparo::Done, 1, &[("setup-script", StatusEtapa::Failed)]);
    assert_eq!(resolve_visible_worktree_setup(None, Some(&falhou), true, false), Some(&falhou));
    let cancelado = inst(FasePreparo::Cancelled, 1, &[]);
    assert_eq!(resolve_visible_worktree_setup(None, Some(&cancelado), true, false), Some(&cancelado));
    assert!(worktree_setup_agent_started(&feito));
    assert!(!worktree_setup_agent_started(&rodando));
}

#[test]
fn preparo_da_worktree_valida_e_le_json() {
    let json = r#"{"threadId":"t1","phase":"failed","startedAt":"2026-01-01T00:00:00Z","endedAt":null,"branch":"b","baseRef":"main",
        "worktreePath":null,"setupScript":{"name":"setup","command":"npm i","terminalId":"term-1"},
        "stages":[{"id":"setup-script","status":"failed","startedAt":null,"endedAt":null,"percent":40,"detail":"x","tail":["l1"]}],
        "error":"falhou","sequence":3}"#;
    let i: InstantaneoPreparo = serde_json::from_str(json).unwrap();
    assert_eq!(i.phase, FasePreparo::Failed);
    assert_eq!(i.setup_script.as_ref().unwrap().terminal_id, "term-1");
    assert!(i.valida().is_ok());
    let mut ruim = i.clone();
    ruim.stages[0].id = "deploy".into();
    assert!(ruim.valida().is_err());
    let mut ruim = i.clone();
    ruim.stages[0].percent = Some(101);
    assert!(ruim.valida().is_err());
    let mut ruim = i;
    ruim.branch = Some(" b".into());
    assert!(ruim.valida().is_err());
}

#[test]
fn comandos_de_vcs_em_serie_por_pasta() {
    assert_eq!(vcs_command_key("C:\\r"), r#"["local","C:\\r"]"#);
    let mut a = AgendadorSerial::default();
    assert!(a.pedir("x", 1));
    assert!(!a.pedir("x", 2));
    assert!(a.pedir("y", 3));
    assert_eq!(a.terminar("x"), Some(2));
    assert_eq!(a.terminar("x"), None);
    assert!(a.pedir("x", 4));
    let e: ComposerPathSearchEntry = serde_json::from_str(r#"{"path":"src/a.rs","kind":"file","parentPath":"src"}"#).unwrap();
    assert_eq!(e.kind, TipoEntrada::File);
}

// Porte de apps/web/src/lib/formatBytes.test.ts.
#[test]
fn formata_bytes() {
    for (v, r) in [
        (0.0, "0 B"),
        (1023.0, "1023 B"),
        (1024.0, "1.00 KB"),
        (1536.0, "1.50 KB"),
        (1_047_552.0, "1023 KB"),
        (1_048_576.0, "1.00 MB"),
        (5.0 * 1024f64.powi(4), "5.00 TB"),
        (2048.0 * 1024f64.powi(4), "2048 TB"),
        (1023.6, "1.00 KB"),
        (1_048_100.0, "1.00 MB"),
        (1_073_217_536.0, "1.00 GB"),
    ] {
        assert_eq!(format_bytes(v), r, "{v}");
    }
}

// Porte de apps/web/src/lib/diffCollapse.test.ts.
#[test]
fn dobra_todos_os_arquivos_do_diff() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(toggle_all_diff_files(&["a", "b"], &s(&["a", "b", "hidden"])), s(&["hidden"]));
    assert_eq!(toggle_all_diff_files(&["a", "b"], &s(&["a", "hidden"])), s(&["a", "b", "hidden"]));
    assert!(!are_all_diff_files_collapsed(&[], &s(&["a"])));
}

#[test]
fn tecla_do_atalho() {
    let t = |key, code, alt_graph| surface_shortcut_key(&EventoTecla { key, code, alt_graph });
    assert_eq!(t("K", Some("KeyK"), false).as_deref(), Some("k"));
    assert_eq!(t("л", Some("KeyK"), false).as_deref(), Some("k"));
    assert_eq!(t("é", Some("Digit2"), false).as_deref(), Some("é"));
    assert_eq!(t("@", Some("KeyQ"), true), None);
    assert_eq!(t("q", Some("KeyQ"), true).as_deref(), Some("q"));
    assert_eq!(t("/", Some("Slash"), false).as_deref(), Some("/"));
}

#[test]
fn anexos_da_ultima_copia() {
    let mut a = AnexosCopiados::<u8>::default();
    a.lembrar(HashMap::from([("x".to_string(), 1)]));
    assert_eq!(a.arquivo("x"), Some(1));
    a.lembrar(HashMap::from([("y".to_string(), 2)]));
    assert_eq!(a.arquivo("x"), None);
    a.lembrar(HashMap::new());
    assert_eq!(a.arquivo("y"), None);
}

#[test]
fn textos_de_voz_e_busca() {
    assert!(cloud_speech_disclosure(ProvedorVozNuvem::OpenAi, "Rizoma").contains("à OpenAI"));
    assert!(cloud_speech_disclosure(ProvedorVozNuvem::OpenRouter, "Rizoma").contains("retenção zero"));
    assert_eq!(search_match_hint_label(CampoDaBusca::Reference), "ID ou link");
}
