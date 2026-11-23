// Ações de conversa, elemento da prévia, cor legível e caminhos do Windows no markdown.
// Porte de chatThreadActions, sideChatPane, revealThreadTerminal, paginatedBranches, elementContext,
// readableSyntaxTheme e markdownWindowsPaths (*.test.ts do T3 v0.1.11).
use crate::contratos::acoes_conversa::*;
use crate::contratos::caminhos_windows_markdown::*;
use crate::contratos::contexto_elemento::*;
use crate::contratos::modelos::ModelSelection;
use serde_json::json;

fn sel(m: &str) -> ModelSelection {
    ModelSelection { instance_id: "codex".into(), model: m.into(), options: vec![] }
}

#[test]
fn selecao_carregada_nao_volta_ao_mesmo_rascunho() {
    let c = sel("carried-model");
    assert_eq!(resolve_new_thread_model_selection_override(None, Some(&c), Some("draft-a"), "draft-a"), None);
    let p = sel("project-default");
    assert_eq!(resolve_new_thread_model_selection_override(Some(&p), Some(&c), Some("draft-a"), "draft-b"), Some(p));
    assert_eq!(resolve_new_thread_model_selection_override(None, Some(&c), Some("draft-a"), "draft-b"), Some(c));
}

#[test]
fn conversa_comecada_e_selecao_explicita() {
    assert!(!thread_has_started(false, 0, false));
    assert!(thread_has_started(false, 1, false) && thread_has_started(true, 0, false) && thread_has_started(false, 0, true));
    assert!(draft_model_selection_applies(None, false));
    assert!(!draft_model_selection_applies(Some(false), true));
    assert!(draft_model_selection_applies(Some(true), true));
    let mut r = SelecaoRascunho { provedor_ativo: Some("codex".into()), selecao_por_provedor: vec![("codex".into(), sel("m"))], explicita: true };
    assert!(has_explicit_composer_model_selection(Some(&r)));
    r.provedor_ativo = Some("claude".into());
    assert!(!has_explicit_composer_model_selection(Some(&r)));
    assert!(!has_explicit_composer_model_selection(None));
    assert!(resolve_new_draft_start_from_origin(true, true));
    assert!(!resolve_new_draft_start_from_origin(false, true));
}

#[test]
fn nova_conversa_pelo_contexto() {
    let a = RefProjeto { ambiente: "local".into(), projeto: "ativo".into() };
    let d = RefProjeto { ambiente: "local".into(), projeto: "rascunho".into() };
    let p = RefProjeto { ambiente: "local".into(), projeto: "padrao".into() };
    assert_eq!(resolve_thread_action_project_ref(Some(&a), Some(&d), Some(&p)), Some(a.clone()));
    assert_eq!(resolve_thread_action_project_ref(None, Some(&d), Some(&p)), Some(d));
    let mut aberto = None;
    assert!(start_new_thread_from_context(None, None, Some(&p), |r| aberto = Some(r)));
    assert_eq!(aberto, Some(p));
    assert!(!start_new_thread_from_context(None, None, None, |_| panic!("sem projeto não abre")));
}

#[test]
fn conversa_lateral_abre_como_aba_da_mae() {
    let lateral = RefConversa { ambiente: "environment:test".into(), conversa: "side-chat".into() };
    let r = resolve_thread_open_route(&lateral, true, Some("main"));
    assert_eq!(r.rota, RefConversa { ambiente: "environment:test".into(), conversa: "main".into() });
    assert_eq!(r.aba_lateral.as_deref(), Some("side-chat:side-chat"));
    let principal = RefConversa { ambiente: "environment:test".into(), conversa: "main".into() };
    assert_eq!(resolve_thread_open_route(&principal, false, None), RotaAbertura { rota: principal.clone(), aba_lateral: None });
}

#[test]
fn revelar_terminal_reabre_o_painel_na_divisao() {
    let mut painel = PainelTerminais {
        aberto: false,
        aba_ativa: Some("terminal:1".into()),
        abas: vec![AbaTerminal { id: "terminal:1".into(), terminais: vec!["terminal-1".into(), "setup-install".into()], ativo: Some("terminal-1".into()) }],
    };
    let mut gaveta = GavetaTerminais::default();
    assert_eq!(reveal_thread_terminal(&mut painel, &mut gaveta, "setup-install"), "setup-install");
    assert!(painel.aberto);
    assert_eq!(painel.abas[0].ativo.as_deref(), Some("setup-install"));
    assert!(gaveta.terminais.is_empty(), "a gaveta não ganha terminal que já está no painel");
    // Em outro ambiente (estado separado), vai para a gaveta.
    let mut outro = PainelTerminais::default();
    let mut gaveta2 = GavetaTerminais::default();
    reveal_thread_terminal(&mut outro, &mut gaveta2, "default");
    reveal_thread_terminal(&mut outro, &mut gaveta2, "default");
    assert_eq!(gaveta2.terminais, ["default"]);
    assert!(gaveta2.aberta && gaveta2.ativo.as_deref() == Some("default"));
}

#[test]
fn carregando_mais_ramos_so_com_cursor_novo() {
    let ok = PaginaRamos { aguardando: false, tem_valor: true };
    assert!(!is_paginated_branches_next_page_pending(&[PaginaRamos { aguardando: true, tem_valor: true }]));
    assert!(is_paginated_branches_next_page_pending(&[ok, PaginaRamos { aguardando: true, tem_valor: false }]));
    assert!(!is_paginated_branches_next_page_pending(&[ok, ok]));
}

fn payload() -> serde_json::Value {
    json!({
        "pageUrl": " https://example.com/dashboard ", "pageTitle": "Dashboard", "tagName": "BUTTON",
        "selector": "button.submit", "htmlPreview": "<button class=\"submit\">Save</button>",
        "componentName": "SubmitButton",
        "source": null,
        "stack": [{ "functionName": " SubmitButton ", "fileName": "/repo/src/Button.tsx", "lineNumber": 12, "columnNumber": 5 }],
        "styles": ".submit { color: white; }", "pickedAt": "2026-05-03T18:00:00.000Z"
    })
}

#[test]
fn elemento_corta_html_e_estilos_grandes() {
    let mut p = payload();
    let enorme = "x".repeat(10_000);
    p["htmlPreview"] = json!(enorme);
    p["styles"] = json!(format!("\r\n{enorme}"));
    let r = normalize_element_context_selection(&p).unwrap();
    let html = r["htmlPreview"].as_str().unwrap();
    let estilos = r["styles"].as_str().unwrap();
    assert!(html.encode_utf16().count() <= 4000 && html.ends_with('…'));
    assert!(estilos.encode_utf16().count() <= 4000 && estilos.ends_with('…') && estilos.starts_with('x'));
    assert_eq!(r["tagName"], "button");
    assert_eq!(r["pageUrl"], "https://example.com/dashboard");
    assert_eq!(r["source"]["functionName"], "SubmitButton", "sem source, usa o topo da pilha");
    p["tagName"] = json!("  ");
    assert!(normalize_element_context_selection(&p).is_none());
    let a = element_context_to_preview_annotation(&r, "a1", "2026-05-03T18:00:00.000Z");
    assert_eq!(a["elements"][0]["element"]["stack"], json!([]));
    assert_eq!(a["comment"], "");
}

fn lum(hex: &str) -> f64 {
    let c = |i: usize| {
        let v = u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f64 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * c(1) + 0.7152 * c(3) + 0.0722 * c(5)
}

#[test]
fn cor_legivel_no_codigo_claro() {
    for cor in ["#d5a910", "#08c0ef", "#d5901c", "#1ca1c7", "#199f43", "#d32a61"] {
        for sup in ["#fcfcfc", "#ecf9f4", "#fef0f0", "#ccecdf", "#f8d3d4"] {
            let f = readable_on_light_code_default(cor);
            assert!((lum(sup) + 0.05) / (lum(&f) + 0.05) >= 4.5, "{cor} em {sup}");
        }
    }
    for (claro, escuro) in [("#737373", "#636363"), ("#08c0ef", "#1ca1c7"), ("#009fff", "#1a85d4")] {
        assert!(lum(&readable_syntax_color(claro)) > lum(&readable_syntax_color(escuro)) + 0.02);
    }
    assert_eq!(readable_on_light_code_default("#693acf"), "#693acf");
    assert_eq!(readable_on_light_code_default("#0a0a0a"), "#0a0a0a");
    assert!(readable_on_light_code_default("#d5a91080").ends_with("80"));
    assert_eq!(readable_on_light_code_default("var(--x)"), "var(--x)");
}

#[test]
fn caminhos_do_windows_na_prosa() {
    for manter in [true, false] {
        let ids: Vec<String> = (0..20).map(|i| format!("metric_name_{i}")).collect();
        let md = format!("Supported metrics: {}.", ids.iter().map(|n| n.replace('_', "\\_")).collect::<Vec<_>>().join(", "));
        assert_eq!(resolve_prose_escapes(&md, manter), format!("Supported metrics: {}.", ids.join(", ")));
    }
    for ws in [" ", "\t", "\u{a0}", "\u{2003}", "\u{202f}", "\u{feff}"] {
        let md = format!("Before{ws}C:\\Users\\me\\_build{ws}\\*literal\\*");
        assert_eq!(resolve_prose_escapes(&md, true), format!("Before{ws}C:\\Users\\me\\_build{ws}*literal*"));
    }
    let md = r"one\_two C:\a\_b \*x\* three\_four&#x20;D:\c\_d \*y\*";
    assert_eq!(resolve_prose_escapes(md, true), r"one_two C:\a\_b *x* three_four D:\c\_d *y*");
    assert!(unfinished_drive_path("C:") && unfinished_drive_path("C:/work") && unfinished_drive_path("(C:\\x"));
    assert!(!unfinished_drive_path("abC:\\x") && !unfinished_drive_path("C:x"));
}

#[test]
fn destinos_de_link_mantem_separadores() {
    for (escrito, esperado) in [
        (r"C:\R&D folder\.t3\shot.png", r"C:\R&D folder\.t3\shot.png"),
        (r"C:\R&amp;D folder\.t3\shot.png", r"C:\R&D folder\.t3\shot.png"),
        (r"C:\work\&stuff\.t3\shot.png", r"C:\work\&stuff\.t3\shot.png"),
        (r"C:\work\&amp;lt;\.t3\shot.png", r"C:\work\&lt;\.t3\shot.png"),
    ] {
        assert_eq!(link_destination(escrito), esperado);
    }
    assert_eq!(link_destination(r"docs/a\_b.md"), "docs/a_b.md");
}
