//! Rótulos e cortes dos registros de contexto do compositor: comentário de revisão (arquivo e
//! linhas do diff, PR de origem), resumo de PR (aberto/rascunho/mesclado/fechado com o termo do
//! host), anotação de prévia, resposta citada e o corte de texto nos limites do fio.
//!
//! Portions adapted from t3code (`apps/web/src/lib/composerContextRecords.ts` e
//! `apps/web/src/components/pullRequest/changeRequestTerm.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.
//! Sem `resolve` o rótulo fica em inglês (vai para o agente); com `pt_br` é o texto da tela.

use crate::contratos::clientes_controle::{capitalize_term, source_control_clients};
use crate::contratos::mensagem_usuario::sanitize_composer_context_label;

pub const COMPOSER_CONTEXT_TERMINAL_TEXT_MAX_CHARS: usize = 64_000;
pub const COMPOSER_CONTEXT_REVIEW_TEXT_MAX_CHARS: usize = 16_000;
pub const COMPOSER_CONTEXT_REVIEW_DIFF_MAX_CHARS: usize = 32_000;
pub const COMPOSER_CONTEXT_PREVIEW_COMMENT_MAX_CHARS: usize = 8_000;
const PREVIEW_LABEL_MAX_CHARS: usize = 48;
const RESPONSE_LABEL_MAX_CHARS: usize = 64;
const TRUNCATION_MARKER: &str = "\n… truncated …";

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn de_u16(v: &[u16]) -> String {
    String::from_utf16_lossy(v)
}

fn alto(u: u16) -> bool {
    (0xD800..=0xDBFF).contains(&u)
}

/// `clampContextText`: corta no limite do fio (unidades UTF-16) com a marca de corte, sem deixar
/// meio par substituto no fim.
pub fn clamp_context_text(valor: &str, max: usize) -> String {
    let u = u16s(valor);
    if u.len() <= max {
        return valor.to_string();
    }
    let mut fim = max.saturating_sub(u16s(TRUNCATION_MARKER).len());
    if fim > 0 && alto(u[fim - 1]) {
        fim -= 1;
    }
    format!("{}{TRUNCATION_MARKER}", de_u16(&u[..fim]))
}

/// O PR de um comentário de contexto de resumo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrDoContexto {
    pub number: u64,
    pub url: String,
    /// `open`, `closed` ou `merged`.
    pub state: String,
    pub is_draft: bool,
}

/// `ReviewCommentContext` / `ReviewCommentContextRecord` (o que os rótulos leem).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComentarioRevisao {
    pub section_id: String,
    pub section_title: String,
    pub file_path: String,
    pub range_label: String,
    pub diff: String,
    pub pull_request: Option<PrDoContexto>,
}

fn basename(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

/// `^([+-])(\d+)(?: to \1(\d+))?$`
fn faixa_diff(r: &str) -> Option<(char, &str, Option<&str>)> {
    let sinal = r.chars().next().filter(|c| *c == '+' || *c == '-')?;
    let resto = &r[1..];
    let digitos = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match resto.split_once(" to ") {
        None => digitos(resto).then_some((sinal, resto, None)),
        Some((a, b)) => {
            let b = b.strip_prefix(sinal)?;
            (digitos(a) && digitos(b)).then_some((sinal, a, Some(b)))
        }
    }
}

fn rotulo_faixa(inicio: &str, fim: Option<&str>, antes: bool, pt_br: Option<bool>) -> String {
    match (pt_br, fim) {
        (Some(true), None) if antes => format!("L{inicio} (antes)"),
        (Some(true), Some(f)) if antes => format!("L{inicio} a L{f} (antes)"),
        (Some(true), Some(f)) => format!("L{inicio} a L{f}"),
        (Some(true), None) => format!("L{inicio}"),
        (_, f) => format!("L{inicio}{}{}", f.map(|f| format!(" to L{f}")).unwrap_or_default(), if antes { " (before)" } else { "" }),
    }
}

/// `isPullRequestSummaryContext`.
pub fn is_pull_request_summary_context(c: &ComentarioRevisao) -> bool {
    c.pull_request.is_some() || (c.section_id.starts_with("pull-request:") && c.diff.trim().is_empty() && numero_pr(&c.file_path).is_some())
}

/// `^PR #(\d+)$`
fn numero_pr(s: &str) -> Option<u64> {
    let n = s.strip_prefix("PR #")?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

fn numero_do_contexto(c: &ComentarioRevisao) -> Option<u64> {
    match &c.pull_request {
        Some(p) => Some(p.number),
        None => numero_pr(&c.file_path),
    }
}

/// `reviewCommentContextLabel`: `#42` no resumo do PR; senão `[#PR ]arquivo L12 to L18`.
/// `pt_br`: `None` = inglês do registro; `Some(true)` = texto da tela.
pub fn review_comment_context_label(c: &ComentarioRevisao, pt_br: Option<bool>) -> String {
    if is_pull_request_summary_context(c) {
        if let Some(n) = numero_do_contexto(c) {
            return format!("#{n}");
        }
    }
    let faixa = match faixa_diff(&c.range_label) {
        Some((s, a, b)) => rotulo_faixa(a, b, s == '-', pt_br),
        None => c.range_label.clone(),
    };
    let prefixo = c
        .section_id
        .strip_prefix("pull-request:")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map(|n| format!("#{n} "))
        .unwrap_or_default();
    format!("{prefixo}{} {faixa}", basename(&c.file_path))
}

/// `reviewCommentSectionText` (na tela, pt-BR).
pub fn review_comment_section_text(titulo: &str) -> String {
    match titulo {
        "File comment" => "Comentário de arquivo".into(),
        "Review guide" => "Guia de revisão".into(),
        _ => match titulo.strip_prefix("PR #").and_then(|r| r.strip_suffix(" review")).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            Some(n) => format!("Revisão do PR #{n}"),
            None => titulo.into(),
        },
    }
}

/// `reviewCommentRangeText`: "+12 to +15" ou "L3 to L9" na tela (pt-BR).
pub fn review_comment_range_text(faixa: &str) -> String {
    let ok = |s: &str| {
        let s = s.strip_prefix(['+', '-']).unwrap_or(s);
        let s = s.strip_prefix('L').unwrap_or(s);
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
    };
    match faixa.split_once(" to ") {
        Some((a, b)) if ok(a) && ok(b) => format!("{a} a {b}"),
        _ => faixa.into(),
    }
}

/// O que `previewAnnotationTargetText` lê do registro.
#[derive(Clone, Debug, Default)]
pub struct AlvoAnotacao {
    pub target_summary: String,
    pub element_ids: Option<usize>,
    pub region_count: Option<u64>,
    pub stroke_count: Option<u64>,
}

fn plural(n: u64, um: &str, varios: &str) -> String {
    if n == 1 {
        format!("{n} {um}")
    } else {
        format!("{n} {varios}")
    }
}

/// `previewAnnotationTargetText`: o resumo refeito no idioma da tela quando há contagens; o
/// número de elementos do resumo guardado vence (conta também os que falharam ao normalizar).
pub fn preview_annotation_target_text(r: &AlvoAnotacao) -> String {
    let do_resumo = r
        .target_summary
        .split_once(' ')
        .filter(|(n, resto)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (resto.starts_with("selected elements") || resto.starts_with("selected element")))
        .and_then(|(n, _)| n.parse::<u64>().ok());
    let elementos = do_resumo.unwrap_or(r.element_ids.unwrap_or(0) as u64);
    let mut partes = Vec::new();
    if elementos > 0 {
        partes.push(plural(elementos, "elemento selecionado", "elementos selecionados"));
    }
    if let Some(n) = r.region_count.filter(|n| *n > 0) {
        partes.push(plural(n, "região marcada", "regiões marcadas"));
    }
    if let Some(n) = r.stroke_count.filter(|n| *n > 0) {
        partes.push(plural(n, "desenho", "desenhos"));
    }
    if partes.is_empty() {
        r.target_summary.clone()
    } else {
        partes.join(", ")
    }
}

/// `pullRequestContextDisplayState`.
pub fn pull_request_context_display_state(c: &ComentarioRevisao) -> Option<String> {
    let p = c.pull_request.as_ref()?;
    Some(if p.state == "open" && p.is_draft { "draft".into() } else { p.state.clone() })
}

/// `changeRequestTermKind`.
pub fn change_request_term_kind(singular: &str) -> &'static str {
    match singular {
        "merge request" => "mr",
        "change request" => "cr",
        _ => "pr",
    }
}

/// `pullRequestContextKindLabel`: "Open pull request", "Draft merge request"… com o termo do host
/// da URL. `pt_br`: o texto da tela.
pub fn pull_request_context_kind_label(c: &ComentarioRevisao, pt_br: bool) -> String {
    let reg = source_control_clients();
    let host = c.pull_request.as_ref().and_then(|p| reg.find_by_change_request_url(&p.url));
    let termo = host.unwrap_or_else(|| reg.get(None)).change_request().singular;
    let estado = pull_request_context_display_state(c);
    if pt_br {
        let nome = match change_request_term_kind(termo) {
            "mr" => "Merge request",
            "cr" => "Change request",
            _ => "Pull request",
        };
        return match estado.as_deref() {
            None => nome.into(),
            Some("open") => format!("{nome} aberto"),
            Some("draft") => format!("{nome} em rascunho"),
            Some("merged") => format!("{nome} mesclado"),
            Some(_) => format!("{nome} fechado"),
        };
    }
    match estado {
        None => capitalize_term(termo),
        Some(e) => format!("{} {termo}", capitalize_term(&e)),
    }
}

/// `previewAnnotationContextLabel`: o comentário (espaços colapsados, 48 unidades com reticências,
/// sem partir emoji); sem comentário, o título da página ou "Preview annotation".
pub fn preview_annotation_context_label(comment: &str, page_title: Option<&str>, pt_br: bool) -> String {
    let c = comment.split_whitespace().collect::<Vec<_>>().join(" ");
    if !c.is_empty() {
        let u = u16s(&c);
        if u.len() <= PREVIEW_LABEL_MAX_CHARS {
            return c;
        }
        let mut fim = PREVIEW_LABEL_MAX_CHARS - 1;
        if alto(u[fim - 1]) && (0xDC00..=0xDFFF).contains(&u[fim]) {
            fim -= 1;
        }
        return format!("{}…", de_u16(&u[..fim]));
    }
    match page_title.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => t.into(),
        None if pt_br => "Anotação da prévia".into(),
        None => "Preview annotation".into(),
    }
}

/// `responseContextLabel`: as primeiras 64 unidades da resposta citada, sem meio emoji.
pub fn response_context_label(texto: &str) -> String {
    let u = u16s(texto);
    let fim = if u.len() >= RESPONSE_LABEL_MAX_CHARS && alto(u[RESPONSE_LABEL_MAX_CHARS - 1]) { RESPONSE_LABEL_MAX_CHARS - 1 } else { RESPONSE_LABEL_MAX_CHARS };
    sanitize_composer_context_label(&de_u16(&u[..fim.min(u.len())]), "response")
}
