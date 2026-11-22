// Diretivas do Codex: citação vira link, follow-up vira o rótulo e exemplos em código/link/escape ficam literais.
use crate::contratos::diretivas_markdown::*;
use crate::contratos::modelos_artefato::CodexArtifactTemplate;

const CITATION: &str = r#":codex-file-citation{path="outputs/report.xlsx" purpose="output"}"#;
const FOLLOW_UP: &str = r#":codex-followup[Prepare print version]{prompt="Prepare the document for printing."}"#;
const TEMPLATE: &str = r#"::artifact-template{skill_name="artifact-template-hello-world" skill_directory="/Users/test/.codex/skills/artifact-template-hello-world" display_name="Hello World" artifact_kind="document"}"#;

#[test]
fn followup_vira_rotulo_markdown() {
    let md = format!("- {FOLLOW_UP}\n- :codex-followup[Review **document**]{{prompt=\"Review it.\"}}");
    assert_eq!(render_codex_inline_directives_as_markdown(&md), "- Prepare print version\n- Review **document**");
}

#[test]
fn sintaxe_excluida_fica_literal() {
    for md in [
        format!("\\{CITATION}"),
        format!("`{CITATION}`"),
        format!("[See {CITATION}](https://example.com)"),
        format!("```\n{CITATION}\n```"),
        r#":codex-file-citation-extra{path="a"}"#.to_owned(),
        r#":codex-file-citation{purpose="output"}"#.to_owned(),
        ":codex-followup[Prepare print version]".to_owned(),
        r#":codex-followup[ ]{prompt="x"}"#.to_owned(),
        "Meeting at 10:30".to_owned(),
    ] {
        assert_eq!(render_codex_inline_directives_as_markdown(&md), md, "{md}");
    }
}

#[test]
fn caminho_literal_e_entidade_decodificada_uma_vez() {
    let r = render_codex_inline_directives_as_markdown(r#":codex-file-citation{path="C:\Users\test\[draft]\report.md" line_range_start="7"}"#);
    assert!(r.contains("%5C") && r.contains("#L7"), "{r}");
    let r = render_codex_inline_directives_as_markdown(r#":codex-file-citation{path="/tmp/a&amp;copy;.txt"}"#);
    assert!(r.contains("%26copy;"), "{r}");
}

#[test]
fn copia_traz_citacao_e_cartao() {
    let md = format!("Created {CITATION}.\n\n{TEMPLATE}\n\n- {FOLLOW_UP}");
    assert_eq!(
        render_codex_directives_for_copy(&md),
        "Created [report.xlsx](<outputs/report.xlsx>).\n\nHello World (Document template)\n\n- Prepare print version"
    );
}

#[test]
fn cartao_separa_markdown_ao_redor() {
    let segs = split_codex_artifact_template_markdown(&format!("Before\n\n{TEMPLATE}\n\nAfter"));
    let esperado = CodexArtifactTemplate {
        artifact_kind: "document".into(),
        display_name: "Hello World".into(),
        gallery_kind: None,
        skill_directory: "/Users/test/.codex/skills/artifact-template-hello-world".into(),
        skill_name: "artifact-template-hello-world".into(),
    };
    assert_eq!(segs, vec![
        ArtifactTemplateSegment::Markdown { markdown: "Before\n\n".into(), source_offset: 0 },
        ArtifactTemplateSegment::ArtifactTemplate { source_offset: 8, template: esperado },
        ArtifactTemplateSegment::Markdown { markdown: "\n\nAfter".into(), source_offset: 8 + TEMPLATE.len() },
    ]);
}

#[test]
fn cartao_malformado_ou_em_codigo_fica_no_markdown() {
    for md in [r#"::artifact-template{display_name="Hello World"}"#.to_owned(), format!("`{TEMPLATE}`")] {
        assert_eq!(
            split_codex_artifact_template_markdown(&md),
            vec![ArtifactTemplateSegment::Markdown { markdown: md.clone(), source_offset: 0 }]
        );
    }
}
