// O modelo de artefato aceita pasta absoluta e não cola o mesmo pedido duas vezes.
use crate::contratos::modelos_artefato::{
    append_codex_artifact_template_use_prompt, codex_artifact_template_presentation_label, resolve_codex_artifact_template, CodexArtifactTemplate,
};

fn hello() -> CodexArtifactTemplate {
    CodexArtifactTemplate {
        artifact_kind: "document".into(),
        display_name: "Hello World".into(),
        gallery_kind: None,
        skill_directory: "/Users/test/.codex/skills/artifact-template-hello-world".into(),
        skill_name: "artifact-template-hello-world".into(),
    }
}

#[test]
fn aceita_o_metadado_e_nao_repete_o_pedido() {
    let resolved = resolve_codex_artifact_template(&[
        ("artifact_kind", Some("document")),
        ("display_name", Some("  Hello World  ")),
        ("skill_directory", Some("/Users/test/.codex/skills/artifact-template-hello-world")),
        ("skill_name", Some("artifact-template-hello-world")),
    ])
    .unwrap();
    assert_eq!(resolved, hello());
    for directory in [r"C:\Users\test\.codex\skills\artifact-template-hello-world", r"\\server\share\artifact-template-hello-world", "//server/share/artifact-template-hello-world"] {
        let image = resolve_codex_artifact_template(&[
            ("artifact_kind", Some("image")),
            ("display_name", Some("Reference image")),
            ("gallery_kind", Some("product-design")),
            ("skill_directory", Some(directory)),
            ("skill_name", Some("artifact-template-reference-image")),
        ])
        .unwrap();
        assert_eq!(image.artifact_kind, "image");
        assert_eq!(image.gallery_kind.as_deref(), Some("product-design"));
        assert_eq!(image.skill_directory, directory);
    }
    assert!(resolve_codex_artifact_template(&[
        ("artifact_kind", Some("document")),
        ("display_name", Some(" ")),
        ("skill_directory", Some("relative/skills")),
        ("skill_name", Some("artifact-template-hello-world")),
    ]).is_none());
    assert_eq!(codex_artifact_template_presentation_label("slack"), Some("Slack template"));

    let prompt = "Create a document using this $artifact-template-hello-world about…";
    assert_eq!(append_codex_artifact_template_use_prompt("Write about otters", &hello()), format!("Write about otters {prompt}"));
    for draft in [prompt, &format!("{prompt}\n"), &format!("Notes\n\n{prompt}")] {
        assert_eq!(append_codex_artifact_template_use_prompt(draft, &hello()), draft);
    }
    let draft = format!("{prompt}\nAdditional instructions");
    assert_eq!(append_codex_artifact_template_use_prompt(&draft, &hello()), format!("{draft} {prompt}"));
}
