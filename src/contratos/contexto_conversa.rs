//! Conversas como contexto do compositor (T3 `packages/shared/src/composerContextReferences.ts`:
//! `toKindScopedComposerContextId`, `threadContextRecord`, `threadLinkContextReferences`,
//! `threadContextsOutsideEnvironment` e `remapComposerContextAttachments`).
//!
//! Os registros seguem o formato JSON do contrato (`version`, `kind`, `contextId`, `label`, ...),
//! como em `contexto_provedor.rs`.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use crate::contratos::links_conversa::{replace_thread_links, thread_link_candidates, ScopedThreadRef};
use crate::contratos::mensagem_usuario::{collect_composer_context_references, format_composer_context_reference, sanitize_composer_context_label, to_composer_context_id};

/// Ids da mesma espécie não colidem mesmo quando um já traz o prefixo.
pub fn to_kind_scoped_composer_context_id(kind: &str, producer_id: &str) -> String {
    to_composer_context_id(&format!("{kind}_{producer_id}"))
}

/// Um registro por conversa, para que reanexar uma conversa renomeada reuse o chip.
pub fn thread_context_record(r: &ScopedThreadRef, title: &str) -> Value {
    let label = sanitize_composer_context_label(title, "thread");
    json!({
        "version": 1,
        "kind": "thread",
        "contextId": to_kind_scoped_composer_context_id("thread", &r.thread_id),
        "label": label,
        "environmentId": r.environment_id,
        "threadId": r.thread_id,
        "title": label,
    })
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Resultado de colar links de conversa: o texto com chips e os registros novos, em ordem.
#[derive(Clone, Debug, PartialEq)]
pub struct ColagemConversas {
    pub text: String,
    pub records: Vec<Value>,
}

/// Transforma links de conversa colados em chips. Um registro que a cópia trouxe dá nome ao chip;
/// senão, o título da conversa aqui, ou o rótulo do próprio link. `accept` dá o id do chip, ou
/// nenhum para manter o link como escrito. Um link v1 não nomeia máquina e continua link.
pub fn thread_link_context_references(
    text: &str,
    copied: &[Value],
    title: impl Fn(&ScopedThreadRef) -> Option<String>,
    accept: Option<&dyn Fn(&Value) -> Option<String>>,
) -> ColagemConversas {
    let mut ordem: Vec<String> = Vec::new();
    let mut registros: HashMap<String, Value> = HashMap::new();
    let rewritten = replace_thread_links(text, |link, label| {
        let env = link.environment_id.as_deref()?;
        let candidates = thread_link_candidates(link, env);
        let copiado = copied.iter().find(|c| {
            s(c, "kind") == "thread"
                && c.get("threadId").is_some()
                && candidates.iter().any(|r| r.environment_id == s(c, "environmentId") && r.thread_id == s(c, "threadId"))
        });
        let record = match copiado {
            Some(c) => c.clone(),
            None => match candidates.iter().find_map(|r| title(r).map(|t| thread_context_record(r, &t))) {
                Some(r) => r,
                None => {
                    let rotulo = label.map(str::trim).filter(|l| !l.is_empty()).unwrap_or("Thread");
                    thread_context_record(&candidates[0], rotulo)
                }
            },
        };
        let context_id = match accept {
            Some(f) => f(&record)?,
            None => s(&record, "contextId").to_string(),
        };
        let chave = s(&record, "contextId").to_string();
        if !registros.contains_key(&chave) {
            ordem.push(chave.clone());
        }
        let reference = format_composer_context_reference(s(&record, "kind"), &context_id, s(&record, "label"));
        registros.insert(chave, record);
        Some(reference)
    });
    let records = ordem.into_iter().filter_map(|k| registros.remove(&k)).collect();
    ColagemConversas { text: rewritten, records }
}

/// As conversas citadas no texto que moram em outra máquina não ligada a esta.
pub fn thread_contexts_outside_environment(
    text: &str,
    records: &[Value],
    environment_id: &str,
    linked_environments: &HashSet<String>,
) -> Vec<Value> {
    let referenced: HashSet<String> = collect_composer_context_references(text).into_iter().map(|o| o.context_id).collect();
    records
        .iter()
        .filter(|r| {
            s(r, "kind") == "thread"
                && r.get("threadId").is_some()
                && referenced.contains(s(r, "contextId"))
                && s(r, "environmentId") != environment_id
                && !linked_environments.contains(s(r, "environmentId"))
        })
        .cloned()
        .collect()
}

/// Depois do envio, os anexos ganham ids novos: os registros de imagem e arquivo seguem o novo id
/// pela posição (`before[i]` → `after[i]`).
pub fn remap_composer_context_attachments(context: Option<&Value>, before: &[Option<String>], after: &[String]) -> Option<Value> {
    let context = context?;
    let ids: HashMap<&str, &str> = before
        .iter()
        .zip(after.iter())
        .filter_map(|(a, b)| a.as_deref().map(|a| (a, b.as_str())))
        .collect();
    let mut out = context.clone();
    if let Some(records) = out.get_mut("records").and_then(Value::as_array_mut) {
        for record in records.iter_mut() {
            let kind = s(record, "kind").to_string();
            if kind != "image" && kind != "file" {
                continue;
            }
            let Some(atual) = record.get("attachmentId").and_then(Value::as_str).map(str::to_string) else { continue };
            if let Some(novo) = ids.get(atual.as_str()) {
                record["attachmentId"] = Value::String((*novo).to_string());
            }
        }
    }
    Some(out)
}
