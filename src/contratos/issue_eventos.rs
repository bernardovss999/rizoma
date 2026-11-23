//! Frases dos eventos de issue e o que o usuário pode fazer nela (T3
//! `packages/client-runtime/src/issuePresentation.ts`). A apresentação do estado fica em `issue_apresentacao.rs`.

/// "completed" → "Completed"; traço e sublinhado viram espaço.
fn rotulo_motivo(motivo: &str) -> String {
    let palavras: String = motivo.chars().map(|c| if c == '-' || c == '_' { ' ' } else { c }).collect();
    let palavras = palavras.split(' ').filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let mut cs = palavras.chars();
    match cs.next() {
        Some(p) => p.to_uppercase().collect::<String>() + cs.as_str(),
        None => String::new(),
    }
}

/// `issueEventSentence`.
pub fn issue_event_sentence(kind: &str, detail: Option<&str>) -> String {
    let d = detail.filter(|d| !d.is_empty());
    match (kind, d) {
        ("closed", Some(r)) => format!("closed this as {}", rotulo_motivo(r).to_lowercase()),
        ("closed", None) => "closed this".into(),
        ("reopened", _) => "reopened this".into(),
        ("labeled", Some(l)) => format!("added the {l} label"),
        ("labeled", None) => "added a label".into(),
        ("unlabeled", Some(l)) => format!("removed the {l} label"),
        ("unlabeled", None) => "removed a label".into(),
        ("assigned", Some(p)) => format!("assigned {p}"),
        ("assigned", None) => "assigned someone".into(),
        ("unassigned", Some(p)) => format!("unassigned {p}"),
        ("unassigned", None) => "unassigned someone".into(),
        ("renamed", Some(t)) => format!("renamed this to \u{201C}{t}\u{201D}"),
        ("renamed", None) => "renamed this".into(),
        ("referenced", Some(s)) => format!("referenced this from {s}"),
        ("referenced", None) => "referenced this".into(),
        ("state-changed", Some(s)) => format!("moved this to {s}"),
        _ => "changed the state".into(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Permissoes {
    pub comment: bool,
    pub edit: bool,
    pub labels: bool,
    pub assignees: bool,
    pub reactions: bool,
    pub set_state: bool,
}

/// O que `issueWriteAccess` lê do detalhe da issue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DetalheIssue {
    pub writable: bool,
    pub state_name: String,
    /// Estados do fluxo, na ordem do rastreador.
    pub states: Vec<String>,
    pub capabilities: Permissoes,
    pub viewer_permissions: Permissoes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcessoEscrita {
    pub blocked: Option<String>,
    pub comment: bool,
    pub edit: bool,
    pub labels: bool,
    pub assignees: bool,
    pub react: bool,
    pub states: Vec<String>,
}

/// `issueWriteAccess`: escopo de escrita do cliente, issue dentro do escopo de um projeto, o que o
/// rastreador sabe fazer e o que concede a esta conta.
pub fn issue_write_access(d: &DetalheIssue, can_write: bool) -> AcessoEscrita {
    let blocked = if !can_write {
        Some("Writing to this tracker needs the source-control write scope.".to_string())
    } else if !d.writable {
        Some("This issue is outside every project's own scope, so it is read-only here.".to_string())
    } else {
        None
    };
    let livre = blocked.is_none();
    let pode = |cap: bool, perm: bool| livre && cap && perm;
    AcessoEscrita {
        comment: pode(d.capabilities.comment, d.viewer_permissions.comment),
        edit: pode(d.capabilities.edit, d.viewer_permissions.edit),
        labels: pode(d.capabilities.labels, d.viewer_permissions.labels),
        assignees: pode(d.capabilities.assignees, d.viewer_permissions.assignees),
        react: livre && d.capabilities.reactions,
        states: if pode(true, d.viewer_permissions.set_state) { d.states.iter().filter(|s| **s != d.state_name).cloned().collect() } else { Vec::new() },
        blocked,
    }
}
