//! Do T3:
//! - núcleo de `packages/shared/src/composerContextReferences.ts`: links `[rótulo](t3-context://v1/tipo/id)`
//!   (formatar, ler, coletar, trocar), rótulo saneado, id de contexto com resumo FNV-1a, e o pedido que
//!   substitui uma mensagem só com anexos;
//! - `packages/client-runtime/src/userMessage.ts`: cartões de arquivo da bolha, quem escreveu a mensagem
//!   (automação, agente, T3 Code, convidado) e agrupamento de mensagens próprias seguidas e de condução.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::preview_arquivo::file_preview_kind;

pub const COMPOSER_CONTEXT_LABEL_MAX_CHARS: usize = 200;
const HREF_PREFIX: &str = "t3-context://v1/";
pub const ATTACHMENT_ONLY_BOOTSTRAP_PROMPT: &str =
    "[User attached one or more files without additional text. Respond using the conversation context and the attached files.]";

fn kind_ok(k: &str) -> bool {
    let mut cs = k.chars();
    k.len() <= 40 && cs.next().is_some_and(|c| c.is_ascii_lowercase()) && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn id_ok(id: &str) -> bool {
    (1..=128).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn fnv1a64(v: &str) -> String {
    let u: Vec<u16> = v.encode_utf16().collect();
    let (mut f, mut r) = (0x811c9dc5u32, 0x9dc5811cu32);
    for i in 0..u.len() {
        f ^= u[i] as u32;
        f = f.wrapping_mul(0x01000193);
        r ^= u[u.len() - 1 - i] as u32;
        r = r.wrapping_mul(0x01000193);
    }
    format!("{f:08x}{r:08x}")
}

/// `toComposerContextId`: id válido fica; senão, slug de até 48 caracteres + resumo.
pub fn to_composer_context_id(produtor: &str) -> String {
    if id_ok(produtor) {
        return produtor.to_owned();
    }
    let mut slug = String::new();
    let mut traco = false;
    for c in produtor.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            slug.push(c);
            traco = false;
        } else if !traco {
            slug.push('-');
            traco = true;
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(48).collect();
    format!("{}-{}", if slug.is_empty() { "ctx" } else { &slug }, fnv1a64(produtor))
}

pub fn format_composer_context_href(kind: &str, id: &str) -> String {
    format!("{HREF_PREFIX}{kind}/{id}")
}

pub fn parse_composer_context_href(href: &str) -> Option<(String, String)> {
    let resto = href.strip_prefix(HREF_PREFIX)?;
    let partes: Vec<&str> = resto.split('/').collect();
    match partes[..] {
        [k, id] if kind_ok(k) && id_ok(id) => Some((k.to_owned(), id.to_owned())),
        _ => None,
    }
}

/// `sanitizeComposerContextLabel`: sem colchetes, contrabarra e quebras; até 200 unidades; vazio vira o tipo.
pub fn sanitize_composer_context_label(rotulo: &str, kind: &str) -> String {
    let n = rotulo.replace(['[', ']', '\\', '\r', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    let mut unidades = 0;
    for c in n.chars() {
        let u = c.len_utf16();
        if unidades + u > COMPOSER_CONTEXT_LABEL_MAX_CHARS {
            break;
        }
        unidades += u;
        out.push(c);
    }
    if out.is_empty() { kind.to_owned() } else { out }
}

pub fn format_composer_context_reference(kind: &str, id: &str, rotulo: &str) -> String {
    format!("{}[{}]({})", if kind == "image" { "!" } else { "" }, sanitize_composer_context_label(rotulo, kind), format_composer_context_href(kind, id))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcorrenciaContexto {
    pub kind: String,
    pub context_id: String,
    pub label: String,
    pub image: bool,
    pub start: usize,
    pub end: usize,
}

/// `collectComposerContextReferences` (posições em bytes do texto).
pub fn collect_composer_context_references(t: &str) -> Vec<OcorrenciaContexto> {
    let mut v = Vec::new();
    if !t.contains("](t3-context:") {
        return v;
    }
    let mut i = 0;
    while let Some(p) = t[i..].find('[') {
        let abre = i + p;
        let fecha_rel = t[abre + 1..].find([']', '[', '\n']);
        let Some(fr) = fecha_rel else { break };
        let fecha = abre + 1 + fr;
        let rotulo = &t[abre + 1..fecha];
        if t.as_bytes()[fecha] != b']' || rotulo.chars().count() > 512 || !t[fecha + 1..].starts_with("(t3-context:") {
            i = abre + 1;
            continue;
        }
        let href_ini = fecha + 2;
        let href_fim = t[href_ini..].find(|c: char| c == ')' || c.is_whitespace()).map(|x| href_ini + x);
        let Some(hf) = href_fim.filter(|&hf| t.as_bytes()[hf] == b')' && (1..=200).contains(&t[href_ini + HREF_PREFIX.len().min(hf - href_ini)..hf].chars().count())) else {
            i = abre + 1;
            continue;
        };
        if let Some((kind, context_id)) = parse_composer_context_href(&t[href_ini..hf]) {
            let image = abre > 0 && t.as_bytes()[abre - 1] == b'!';
            v.push(OcorrenciaContexto {
                label: sanitize_composer_context_label(rotulo, &kind),
                kind,
                context_id,
                image,
                start: if image { abre - 1 } else { abre },
                end: hf + 1,
            });
        }
        i = hf + 1;
    }
    v
}

/// `replaceComposerContextReferences`.
pub fn replace_composer_context_references(t: &str, mut troca: impl FnMut(&OcorrenciaContexto) -> String) -> String {
    let mut out = String::new();
    let mut cursor = 0;
    for o in collect_composer_context_references(t) {
        out.push_str(&t[cursor..o.start]);
        out.push_str(&troca(&o));
        cursor = o.end;
    }
    out.push_str(&t[cursor..]);
    out
}

/// `isAttachmentOnlyBootstrapPrompt` (o `Ultrathink:` do Claude na frente também vale).
pub fn is_attachment_only_bootstrap_prompt(t: &str) -> bool {
    let sem = if t.len() >= 11 && t[..11].eq_ignore_ascii_case("ultrathink:") { t[11..].trim_start() } else { t };
    sem == ATTACHMENT_ONLY_BOOTSTRAP_PROMPT
}

pub fn restore_attachment_only_bootstrap_prompt(t: &str, tem_anexos: bool) -> String {
    if !tem_anexos {
        return t.to_owned();
    }
    let a = t.trim();
    if a.is_empty() {
        return ATTACHMENT_ONLY_BOOTSTRAP_PROMPT.to_owned();
    }
    let ultra = a.len() >= 11 && a[..11].eq_ignore_ascii_case("ultrathink:") && a[11..].trim().is_empty();
    if ultra { format!("Ultrathink:\n{ATTACHMENT_ONLY_BOOTSTRAP_PROMPT}") } else { t.to_owned() }
}

pub fn is_image_references_only(t: &str) -> bool {
    let r = collect_composer_context_references(t);
    !r.is_empty() && r.iter().all(|o| o.kind == "image") && replace_composer_context_references(t, |_| String::new()).trim().is_empty()
}

// ------------------------------------------------------------------------------------------------
// userMessage.ts
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnexoMensagem {
    pub id: String,
    /// `file`, `image`...
    pub tipo: String,
    pub name: String,
    pub mime_type: String,
}

/// Registro de contexto de arquivo ligado a um anexo: (id do contexto, id do anexo).
pub type RegistroArquivo = (String, String);

/// `resolveUserMessageFileCards`: só arquivos (sem imagem, vídeo ou áudio) e nenhuma palavra além das
/// referências a esses arquivos.
pub fn resolve_user_message_file_cards<'a>(texto: &str, anexos: &'a [AnexoMensagem], registros: &[RegistroArquivo]) -> Option<Vec<&'a AnexoMensagem>> {
    let arquivos: Vec<&AnexoMensagem> = anexos
        .iter()
        .filter(|a| a.tipo == "file" && !matches!(file_preview_kind(&a.name, Some(&a.mime_type)), "image" | "video" | "audio"))
        .collect();
    if arquivos.is_empty() || arquivos.len() != anexos.len() {
        return None;
    }
    let resto = replace_composer_context_references(texto, |r| {
        let ligado = r.kind == "file" && registros.iter().any(|(ctx, anexo)| *ctx == r.context_id && arquivos.iter().any(|a| &a.id == anexo));
        if ligado { String::new() } else if r.label.is_empty() { r.kind.clone() } else { r.label.clone() }
    });
    resto.trim().is_empty().then_some(arquivos)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MensagemUsuario {
    pub id: Option<String>,
    pub role: String,
    pub text: String,
    /// `user` ou `agent`.
    pub created_by: Option<String>,
    /// `server`, `mcp`, `provider`...
    pub creation_source: Option<String>,
    pub scheduled_task_id: Option<String>,
    /// (nome, texto) do convidado.
    pub guest: Option<(String, String)>,
    /// `steer`, `promoted_queued_to_steer`...
    pub input_intent: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Atribuicao {
    Automation,
    Agent,
    T3code,
    Guest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApresentacaoMensagem {
    pub text: String,
    pub attribution: Option<Atribuicao>,
    pub scheduled_task_id: Option<String>,
    pub guest_name: Option<String>,
}

/// `^\[Triggered by schedule task: [^\r\n]+\]\r?\n\r?\n`: devolve o tamanho do prefixo.
fn prefixo_automacao(t: &str) -> Option<usize> {
    let r = t.strip_prefix("[Triggered by schedule task: ")?;
    let fecha = r.find(|c: char| c == '\r' || c == '\n').map_or(r.len(), |x| x);
    let linha = &r[..fecha];
    let fim = linha.rfind(']')?;
    if fim == 0 || fim + 1 != linha.len() {
        return None;
    }
    let mut resto = &r[fecha..];
    let base = t.len() - r.len() + fecha;
    for _ in 0..2 {
        resto = resto.strip_prefix("\r\n").or_else(|| resto.strip_prefix('\n'))?;
    }
    Some(base + (r.len() - fecha - resto.len()))
}

/// `^scheduled-task-message:(.+):\d+:(?:scheduled|manual)$`.
fn tarefa_do_id(id: &str) -> Option<String> {
    let r = id.strip_prefix("scheduled-task-message:")?;
    let r = r.strip_suffix(":scheduled").or_else(|| r.strip_suffix(":manual"))?;
    let (tarefa, num) = r.rsplit_once(':')?;
    (!tarefa.is_empty() && !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())).then(|| tarefa.to_owned())
}

/// `resolveUserMessagePresentation`.
pub fn resolve_user_message_presentation(m: &MensagemUsuario) -> ApresentacaoMensagem {
    let ap = |text: String, attribution, sched| ApresentacaoMensagem { text, attribution, scheduled_task_id: sched, guest_name: None };
    if m.role != "user" {
        return ap(m.text.clone(), None, None);
    }
    if let Some((nome, texto)) = &m.guest {
        return ApresentacaoMensagem { text: texto.clone(), attribution: Some(Atribuicao::Guest), scheduled_task_id: None, guest_name: Some(nome.clone()) };
    }
    if let Some(t) = &m.scheduled_task_id {
        return ap(m.text.clone(), Some(Atribuicao::Automation), Some(t.clone()));
    }
    if let Some(n) = prefixo_automacao(&m.text) {
        let tarefa = m.id.as_deref().and_then(tarefa_do_id);
        if tarefa.is_some() || m.created_by.as_deref() == Some("agent") {
            return ap(m.text[n..].to_owned(), Some(Atribuicao::Automation), tarefa);
        }
    }
    let texto = if is_attachment_only_bootstrap_prompt(&m.text) { String::new() } else { m.text.clone() };
    let atr = match (m.created_by.as_deref(), m.creation_source.as_deref()) {
        (Some("agent"), Some("server")) => Some(Atribuicao::T3code),
        (Some("agent"), _) => Some(Atribuicao::Agent),
        _ => None,
    };
    ap(texto, atr, None)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgrupamentoMensagem {
    pub grouped_with_previous: bool,
    pub grouped_with_next: bool,
    pub continues_steer: bool,
}

/// `resolveUserMessageGrouping`: só mensagens próprias vizinhas se agrupam; conduções seguidas mostram um rótulo.
pub fn resolve_user_message_grouping(m: Option<&MensagemUsuario>, anterior: Option<&MensagemUsuario>, proxima: Option<&MensagemUsuario>) -> AgrupamentoMensagem {
    let propria = |v: Option<&MensagemUsuario>| v.is_some_and(|v| v.role == "user" && resolve_user_message_presentation(v).attribution.is_none());
    let conducao = |v: Option<&MensagemUsuario>| v.is_some_and(|v| matches!(v.input_intent.as_deref(), Some("steer" | "promoted_queued_to_steer")));
    let com_anterior = propria(m) && propria(anterior);
    AgrupamentoMensagem {
        grouped_with_previous: com_anterior,
        grouped_with_next: propria(m) && propria(proxima),
        continues_steer: com_anterior && conducao(m) && conducao(anterior),
    }
}
