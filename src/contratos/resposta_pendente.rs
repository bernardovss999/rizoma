//! Respostas a perguntas do agente (`packages/client-runtime/src/state/pendingUserInput.ts`): opções por valor
//! exato (ou por rótulo, quando a opção não tem valor), resposta livre, múltipla escolha, anexos e o conjunto de
//! respostas só quando todas as perguntas foram respondidas.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpcaoPergunta {
    pub label: String,
    pub value: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PerguntaPendente {
    pub id: String,
    pub options: Vec<OpcaoPergunta>,
    pub multi_select: bool,
    /// `None` = permitido (o padrão do T3).
    pub allow_custom_answer: Option<bool>,
    pub initial_answer: Option<String>,
    pub required: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RascunhoResposta {
    pub selected_option_values: Option<Vec<String>>,
    pub custom_answer: Option<String>,
    pub attachment_count: usize,
    pub attachments_blocked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RespostaPendente {
    Texto(String),
    Lista(Vec<String>),
}

fn livre_permitida(q: &PerguntaPendente) -> bool {
    q.allow_custom_answer != Some(false)
}

fn normaliza(v: Option<&String>) -> Option<String> {
    let t = v?.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// Valor exato da opção; só opções sem valor casam pelo rótulo aparado.
fn valor_da_opcao(q: &PerguntaPendente, v: &str) -> Option<String> {
    if q.options.iter().any(|o| o.value.as_deref() == Some(v)) {
        return Some(v.to_owned());
    }
    let r = v.trim();
    (!r.is_empty() && q.options.iter().any(|o| o.value.is_none() && o.label.trim() == r)).then(|| r.to_owned())
}

/// `normalizeSelectedOptionValues`: só opções oferecidas, sem repetir, na ordem da escolha.
pub fn normalize_selected_option_values(q: &PerguntaPendente, v: Option<&Vec<String>>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in v.into_iter().flatten() {
        if let Some(x) = valor_da_opcao(q, e) {
            if !out.contains(&x) {
                out.push(x);
            }
        }
    }
    out
}

/// `resolvePendingUserInputAnswer`: a resposta a enviar, ou `None` enquanto a pergunta não foi respondida.
pub fn resolve_pending_user_input_answer(q: &PerguntaPendente, d: Option<&RascunhoResposta>) -> Option<RespostaPendente> {
    if d.is_some_and(|d| d.attachments_blocked) {
        return None;
    }
    let livre = if !livre_permitida(q) {
        None
    } else if q.initial_answer.is_some() {
        d.and_then(|d| d.custom_answer.clone())
    } else {
        normaliza(d.and_then(|d| d.custom_answer.as_ref()))
    };
    if let Some(l) = livre.as_ref().filter(|l| !l.is_empty()) {
        return Some(RespostaPendente::Texto(l.clone()));
    }
    if q.required == Some(false) && q.options.is_empty() {
        return Some(RespostaPendente::Texto(String::new()));
    }
    let sel = normalize_selected_option_values(q, d.and_then(|d| d.selected_option_values.as_ref()));
    let com_anexo = || (livre_permitida(q) && d.is_some_and(|d| d.attachment_count > 0)).then(String::new);
    if q.multi_select {
        if !sel.is_empty() {
            return Some(RespostaPendente::Lista(sel));
        }
        return livre.or_else(com_anexo).map(RespostaPendente::Texto);
    }
    sel.into_iter().next().or(livre).or_else(com_anexo).map(RespostaPendente::Texto)
}

/// `setPendingUserInputCustomAnswer`: digitar texto limpa as opções (sem resposta inicial, texto vazio as mantém).
pub fn set_pending_user_input_custom_answer(q: &PerguntaPendente, d: Option<&RascunhoResposta>, livre: &str) -> RascunhoResposta {
    if !livre_permitida(q) {
        return d.cloned().unwrap_or_default();
    }
    let sel = if q.initial_answer.is_some() || !livre.trim().is_empty() {
        vec![]
    } else {
        normalize_selected_option_values(q, d.and_then(|d| d.selected_option_values.as_ref()))
    };
    RascunhoResposta { custom_answer: Some(livre.to_owned()), selected_option_values: (!sel.is_empty()).then_some(sel), ..Default::default() }
}

pub fn is_pending_user_input_option_selected(q: &PerguntaPendente, d: Option<&RascunhoResposta>, valor: &str) -> bool {
    if livre_permitida(q) && normaliza(d.and_then(|d| d.custom_answer.as_ref())).is_some() {
        return false;
    }
    valor_da_opcao(q, valor).is_some_and(|v| normalize_selected_option_values(q, d.and_then(|d| d.selected_option_values.as_ref())).contains(&v))
}

/// `togglePendingUserInputOptionSelection`: opção desconhecida devolve o mesmo rascunho.
pub fn toggle_pending_user_input_option_selection(q: &PerguntaPendente, d: Option<&RascunhoResposta>, valor: &str) -> RascunhoResposta {
    let Some(v) = valor_da_opcao(q, valor) else { return d.cloned().unwrap_or_default() };
    if q.multi_select {
        let mut sel = normalize_selected_option_values(q, d.and_then(|d| d.selected_option_values.as_ref()));
        if let Some(i) = sel.iter().position(|x| *x == v) {
            sel.remove(i);
        } else {
            sel.push(v);
        }
        return RascunhoResposta { custom_answer: Some(String::new()), selected_option_values: (!sel.is_empty()).then_some(sel), ..Default::default() };
    }
    RascunhoResposta { custom_answer: Some(String::new()), selected_option_values: Some(vec![v]), ..Default::default() }
}

/// `buildPendingUserInputAnswers`: todas as respostas por id, ou `None` se alguma falta.
pub fn build_pending_user_input_answers(qs: &[PerguntaPendente], rascunhos: &HashMap<String, RascunhoResposta>) -> Option<HashMap<String, RespostaPendente>> {
    qs.iter().map(|q| resolve_pending_user_input_answer(q, rascunhos.get(&q.id)).map(|r| (q.id.clone(), r))).collect()
}
