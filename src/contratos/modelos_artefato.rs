//! Modelos de artefato do Codex (`codexArtifactTemplates.ts` e o rótulo de `codexArtifactTemplatesCopy.ts`).

const KINDS: &[&str] = &[
    "document",
    "presentation",
    "spreadsheet",
    "site",
    "google-docs",
    "google-slides",
    "google-sheets",
    "image",
    "email",
    "slack",
];

const GALLERIES: &[&str] = &["imagegen", "product-design"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodexArtifactTemplate {
    pub artifact_kind: String,
    pub display_name: String,
    pub gallery_kind: Option<String>,
    pub skill_directory: String,
    pub skill_name: String,
}

pub fn resolve_codex_artifact_template(attributes: &[(&str, Option<&str>)]) -> Option<CodexArtifactTemplate> {
    let get = |key: &str| attributes.iter().find(|(name, _)| *name == key).and_then(|(_, value)| *value);
    let artifact_kind = get("artifact_kind")?;
    if !KINDS.contains(&artifact_kind) {
        return None;
    }
    let display_name = get("display_name")?.trim();
    if display_name.is_empty() {
        return None;
    }
    let skill_directory = get("skill_directory")?;
    if !is_absolute_skill_directory(skill_directory) {
        return None;
    }
    let skill_name = get("skill_name")?;
    if !skill_name.starts_with("artifact-template-") {
        return None;
    }
    let gallery = attributes.iter().find(|(name, _)| *name == "gallery_kind").map(|(_, value)| *value);
    let gallery_kind = match gallery {
        None => None,
        Some(None) => return None,
        Some(Some(kind)) if GALLERIES.contains(&kind) => Some(kind.to_owned()),
        Some(Some(_)) => return None,
    };
    Some(CodexArtifactTemplate {
        artifact_kind: artifact_kind.to_owned(),
        display_name: display_name.to_owned(),
        gallery_kind,
        skill_directory: skill_directory.to_owned(),
        skill_name: skill_name.to_owned(),
    })
}

pub fn codex_artifact_template_use_prompt(template: &CodexArtifactTemplate) -> String {
    let skill = format!("${}", template.skill_name);
    match template.artifact_kind.as_str() {
        "document" => format!("Create a document using this {skill} about…"),
        "presentation" => format!("Create a presentation using the {skill} template about…"),
        "spreadsheet" => format!("Create a spreadsheet using this {skill} about…"),
        "site" => format!("Create a Site using this {skill} about…"),
        "google-docs" => format!("Create a Google Doc using this {skill} about…"),
        "google-slides" => format!("Create a Google Slides presentation using this {skill} about…"),
        "google-sheets" => format!("Create a Google Sheet using this {skill} about…"),
        "image" => format!("Create an image using this {skill} of…"),
        "email" => format!("Draft an email using this {skill} about…"),
        "slack" => format!("Draft a Slack message using this {skill} about…"),
        _ => String::new(),
    }
}

pub fn codex_artifact_template_presentation_label(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "document" => "Document template",
        "presentation" => "Presentation template",
        "spreadsheet" => "Spreadsheet template",
        "site" => "Site template",
        "google-docs" => "Google Doc template",
        "google-slides" => "Google Slides template",
        "google-sheets" => "Google Sheet template",
        "image" => "Image template",
        "email" => "Email template",
        "slack" => "Slack template",
        _ => return None,
    })
}

pub fn append_codex_artifact_template_use_prompt(draft: &str, template: &CodexArtifactTemplate) -> String {
    let prompt = codex_artifact_template_use_prompt(template);
    let trimmed = draft.trim_end();
    if trimmed.len() >= prompt.len() {
        let start = trimmed.len() - prompt.len();
        let boundary_ok = start == 0 || trimmed[..start].chars().next_back().is_some_and(char::is_whitespace);
        if boundary_ok && trimmed[start..] == prompt {
            return draft.to_owned();
        }
    }
    let needs_space = !draft.is_empty() && !draft.ends_with(char::is_whitespace);
    let mut out = draft.to_owned();
    if needs_space {
        out.push(' ');
    }
    out.push_str(&prompt);
    out
}

fn is_absolute_skill_directory(value: &str) -> bool {
    (value.starts_with('/') && !value.starts_with("//"))
        || is_windows_drive(value)
        || is_unc(value)
}

fn is_windows_drive(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/')
}

fn is_unc(value: &str) -> bool {
    value.starts_with("\\\\") || value.starts_with("//")
}
