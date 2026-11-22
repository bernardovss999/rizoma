//! Marcador `[!NOTE]` no começo de um blockquote (`markdownGithubAlerts.ts`).

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MdNode {
    pub kind: String,
    pub value: Option<String>,
    pub children: Vec<MdNode>,
    pub alert: Option<String>,
}

const KINDS: &[&str] = &["note", "tip", "important", "warning", "caution"];

fn marker(value: &str) -> Option<(&str, usize, bool)> {
    let rest = value.strip_prefix("[!")?;
    let close = rest.find(']')?;
    let kind = &rest[..close];
    if !KINDS.iter().any(|known| known.eq_ignore_ascii_case(kind)) {
        return None;
    }
    let after = &rest[close + 1..];
    let (used, ends_line) = if after.is_empty() {
        (0, false)
    } else if let Some(_stripped) = after.strip_prefix("\r\n") {
        (2, true)
    } else if let Some(stripped) = after.strip_prefix('\n') {
        let _ = stripped;
        (1, true)
    } else {
        return None;
    };
    let consumed = 2 + close + 1 + used;
    Some((kind, consumed, ends_line))
}

fn read_alert(node: &mut MdNode) {
    if node.kind != "blockquote" {
        return;
    }
    let Some(paragraph) = node.children.first() else { return };
    if paragraph.kind != "paragraph" {
        return;
    }
    let Some(text) = paragraph.children.first() else { return };
    if text.kind != "text" {
        return;
    }
    let Some(value) = text.value.clone() else { return };
    let Some((kind, consumed, ends_line)) = marker(&value) else { return };
    let remainder = value[consumed..].to_owned();
    let only_text = node.children[0].children.len() == 1;
    if !remainder.is_empty() {
        node.children[0].children[0].value = Some(remainder);
    } else if ends_line || only_text {
        node.children[0].children.remove(0);
        if node.children[0].children.is_empty() {
            node.children.remove(0);
        }
    } else {
        return;
    }
    node.alert = Some(kind.to_lowercase());
}

pub fn apply_github_alerts(node: &mut MdNode) {
    for child in &mut node.children {
        apply_github_alerts(child);
    }
    read_alert(node);
}
