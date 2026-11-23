// Mensagens antigas com contexto embutido viram registros e links t3-context: blocos de terminal/elemento/anotação no fim, revisões com cerca variável, rótulo @terminal colado a palavra, conversão atômica (porte de composerContextLegacy.test.ts).
use crate::contratos::contexto_legado::*;

const REVIEW: &str = r#"<review_comment sectionId="s" filePath="f.ts" startIndex="1" endIndex="1">note</review_comment>"#;

fn sem_mudanca(text: &str) {
    let r = upgrade_legacy_context_message(text);
    assert_eq!(r.text, text);
    assert!(r.records.is_empty(), "{text:?}");
}

#[test]
fn preserva_conteudo_em_forma_de_revisao_dentro_dos_blocos() {
    let casos = [
        ("terminal_context", format!("- Build line 1:\n  {REVIEW}"), "terminal", "text"),
        ("element_context", format!("- <div>:\n  html:\n    {REVIEW}"), "element", "htmlPreview"),
        ("preview_annotation", format!("Page: Example\nComment: {REVIEW}"), "preview-annotation", "comment"),
    ];
    for (tag, body, kind, campo) in casos {
        for suffix in [String::new(), format!("\n{REVIEW}")] {
            let r = upgrade_legacy_context_message(&format!("Before {REVIEW} after\n<{tag}>\n{body}\n</{tag}>{suffix}"));
            assert_eq!(r.records[0]["kind"], kind);
            assert_eq!(r.records[0][campo], REVIEW, "{tag}");
            assert_eq!(r.records.iter().filter(|x| x["kind"] == "review-comment").count(), if suffix.is_empty() { 1 } else { 2 });
            assert!(!r.text.contains('\u{E000}'));
            assert!(r.text.contains("Before [f.ts line](t3-context://v1/review-comment/legacy_review-comment_1) after"), "{}", r.text);
        }
    }
    let r = upgrade_legacy_context_message(&format!("Before {REVIEW} after\n<preview_annotation>\nPage: Example\n<element_context>\n- <div>:\n  html:\n    {REVIEW}\n</element_context>\n</preview_annotation>"));
    assert_eq!(r.records[0]["kind"], "preview-annotation");
    assert_eq!(r.records[0]["elements"][0]["htmlPreview"], REVIEW);
}

#[test]
fn fechamento_de_revisao_dentro_da_cerca() {
    for n in [3, 4, 6] {
        let fence = "`".repeat(n);
        let diff = "+ const tag = \"</review_comment>\";\n</review_comment>\n+ final line";
        let block = format!("<review_comment sectionId=\"s\" filePath=\"f.ts\" startIndex=\"1\" endIndex=\"1\">\nComment\n{fence}diff\n{diff}\n{fence}\n</review_comment>");
        let r = upgrade_legacy_context_message(&format!("Before {block} between {REVIEW} after"));
        assert_eq!(r.text, "Before [f.ts line](t3-context://v1/review-comment/legacy_review-comment_1) between [f.ts line](t3-context://v1/review-comment/legacy_review-comment_2) after");
        assert_eq!(r.records.len(), 2);
        assert_eq!(r.records[0]["text"], "Comment");
        assert_eq!(r.records[0]["diff"], diff);
        assert_eq!(r.records[0]["fenceLanguage"], "diff");
    }
}

#[test]
fn cerca_menor_nao_fecha_e_cerca_aberta_preserva() {
    let diff = "```\n</review_comment>\n+ remaining source";
    let text = format!("<review_comment sectionId=\"s\" filePath=\"f.ts\" startIndex=\"1\" endIndex=\"1\">\nNote\n````diff\n{diff}\n````\n</review_comment>");
    let r = upgrade_legacy_context_message(&text);
    assert_eq!(r.records[0]["text"], "Note");
    assert_eq!(r.records[0]["diff"], diff);
    sem_mudanca("<review_comment sectionId=\"s\" filePath=\"f.ts\" startIndex=\"1\" endIndex=\"1\">\nNote\n```diff\n+ source\n</review_comment>");
}

#[test]
fn terminal_alem_do_contrato_fica_como_texto() {
    for body in [format!("- {} line 1:\n  output", "x".repeat(256)), format!("- Build line 1:\n  {}", "x".repeat(64_001)), (0..201).map(|_| "- Build line 1:\n  output").collect::<Vec<_>>().join("\n")] {
        sem_mudanca(&format!("Prompt\n<terminal_context>\n{body}\n</terminal_context>"));
    }
}

#[test]
fn rotulo_de_terminal_colado_nao_vira_chip() {
    for prompt in ["email@build:7", "@build:7foo", "@build:7.foo"] {
        let r = upgrade_legacy_context_message(&format!("{prompt}\n<terminal_context>\n- Build line 7:\n  output\n</terminal_context>"));
        assert_eq!(r.text, format!("{prompt}\n\n[Build line 7](t3-context://v1/terminal/legacy_terminal_1)"));
    }
    let r = upgrade_legacy_context_message("veja @build:7 aqui\n<terminal_context>\n- Build line 7:\n  7 | output\n</terminal_context>");
    assert_eq!(r.text, "veja [Build line 7](t3-context://v1/terminal/legacy_terminal_1) aqui");
    assert_eq!(r.records[0]["text"], "output");
    assert_eq!(r.records[0]["terminalId"], "build");
    assert_eq!(r.records[0]["lineStart"], 7);
}

#[test]
fn marcador_recebe_os_terminais_na_ordem() {
    let r = upgrade_legacy_context_message("a \u{FFFC} b \u{FFFC}\n<terminal_context>\n- Dev Server lines 1-2:\n  1 | x\n  2 | y\n- Build line 3:\n  z\n</terminal_context>");
    assert_eq!(r.text, "a [Dev Server lines 1-2](t3-context://v1/terminal/legacy_terminal_1) b [Build line 3](t3-context://v1/terminal/legacy_terminal_2)");
    assert_eq!(r.records[0]["text"], "x\ny");
    assert_eq!(r.records[0]["terminalId"], "dev-server");
}

#[test]
fn blocos_malformados_ou_parciais_ficam_como_texto() {
    for tag in ["terminal_context", "element_context"] {
        for body in ["partial output", "- Unrecognized header:\n  partial output"] {
            sem_mudanca(&format!("message\n<{tag}>\n{body}\n</{tag}>"));
        }
        let entry = if tag == "terminal_context" { "- Build line 7:\n  output" } else { "- <button>:\n  html:\n    <button>Pay</button>" };
        for body in [format!("unexpected prefix\n{entry}"), format!("{entry}\nunexpected suffix"), format!("{entry}\nunexpected middle\n{entry}"), format!("  orphaned body\n{entry}")] {
            sem_mudanca(&format!("Prompt\n<{tag}>\n{body}\n</{tag}>"));
        }
    }
}

#[test]
fn elemento_e_anotacao() {
    let r = upgrade_legacy_context_message("Fix\n<element_context>\n- <PayButton>:\n  url: http://localhost:3000\n  selector: #pay\n  source: src/Pay.tsx:10:5\n  html:\n    <button>Pay</button>\n  styles:\n    color: red\n</element_context>");
    let e = &r.records[0];
    assert_eq!(e["kind"], "element");
    assert_eq!(e["tagName"], "paybutton");
    assert_eq!(e["componentName"], "PayButton");
    assert_eq!(e["selector"], "#pay");
    assert_eq!(e["pageUrl"], "http://localhost:3000");
    assert_eq!(e["source"]["fileName"], "src/Pay.tsx");
    assert_eq!(e["source"]["lineNumber"], 10);
    assert_eq!(e["source"]["columnNumber"], 5);
    assert_eq!(e["htmlPreview"], "<button>Pay</button>");
    assert_eq!(e["styles"], "color: red");
    assert_eq!(r.text, "Fix\n\n[<PayButton>](t3-context://v1/element/legacy_element_1)");
    let r = upgrade_legacy_context_message("Olhe\n<preview_annotation>\nPreview annotation:\nId: a1\nPage: https://x.test/p\nComment: mais\nlinhas\nTargets: botão\nRequested visual changes:\n- cor\n- borda\n</preview_annotation>");
    let p = &r.records[0];
    assert_eq!(p["annotationId"], "a1");
    assert_eq!(p["pageUrl"], "https://x.test/p");
    assert_eq!(p["pageTitle"], serde_json::Value::Null);
    assert_eq!(p["comment"], "mais\nlinhas");
    assert_eq!(p["targetSummary"], "botão");
    assert_eq!(p["styleChanges"], serde_json::json!(["cor", "borda"]));
}

#[test]
fn tokens_literais_e_sem_marcadores() {
    let r = upgrade_legacy_context_message(&format!("Literal \u{E000}0\u{E000} before {REVIEW} after \u{E000}7\u{E000}"));
    assert_eq!(r.text, "Literal \u{E000}0\u{E000} before [f.ts line](t3-context://v1/review-comment/legacy_review-comment_1) after \u{E000}7\u{E000}");
    sem_mudanca("texto comum sem blocos");
    sem_mudanca("<terminal_contexts>não é bloco");
}
