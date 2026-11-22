//! Edição de PR, referência de mídia e log seguro de erro, do cliente do T3:
//! - `packages/client-runtime/src/pullRequestEditing.ts` (quem pode editar; rascunho da descrição e escolha
//!   de "maintainer edits" valem até a primeira leitura do host depois do salvamento);
//! - `packages/client-runtime/src/mediaReference.ts` (arquivo com caminho relativo ao workspace, URL http(s), nome);
//! - `packages/client-runtime/src/errors/safeLog.ts` (atributos de log sem dados do usuário).

use serde_json::Value;

use super::caminhos::is_windows_absolute_path;
use super::url::parse_url;

fn mesmo_login(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.trim().to_lowercase() == b.trim().to_lowercase(),
        _ => false,
    }
}

#[derive(Debug, Clone, Default)]
pub struct SujeitoEdicao {
    pub autor: Option<String>,
    pub viewer: Option<String>,
    pub cap_editar_pr: bool,
    pub cap_editar_comentario: bool,
    pub cap_maintainer_edits: bool,
    pub perm_editar_pr: Option<bool>,
    pub perm_maintainer_edits: bool,
    pub perm_resolver: bool,
    pub acoes: Vec<String>,
    pub aberto: bool,
    pub maintainer_can_modify: Option<bool>,
}

pub fn can_edit_pull_request_change_request(d: &SujeitoEdicao) -> bool {
    if !d.cap_editar_pr {
        return false;
    }
    if let Some(p) = d.perm_editar_pr {
        return p;
    }
    mesmo_login(d.viewer.as_deref(), d.autor.as_deref()) || d.acoes.iter().any(|a| a == "merge")
}

pub fn can_edit_pull_request_maintainer_edits(d: &SujeitoEdicao) -> bool {
    d.aberto && d.cap_maintainer_edits && d.perm_maintainer_edits && d.maintainer_can_modify.is_some()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscolhaMantenedor {
    pub chave: String,
    pub observado: Option<i64>,
    pub valor: bool,
}

/// Uma escolha salva termina na primeira leitura do host entregue depois do salvamento.
pub fn maintainer_edits_choice_in_force<T: Clone>(
    escolha: Option<&T>,
    chave_de: impl Fn(&T) -> (&str, Option<i64>),
    com_observado: impl Fn(&T, Option<i64>) -> T,
    chave: &str,
    observado: Option<i64>,
    salvando: bool,
) -> Option<T> {
    let e = escolha?;
    let (k, obs) = chave_de(e);
    if k != chave {
        return None;
    }
    if salvando {
        return Some(if obs == observado { e.clone() } else { com_observado(e, observado) });
    }
    (observado.is_some() && obs == observado).then(|| e.clone())
}

pub fn escolha_mantenedor_em_vigor(e: Option<&EscolhaMantenedor>, chave: &str, observado: Option<i64>, salvando: bool) -> Option<EscolhaMantenedor> {
    maintainer_edits_choice_in_force(e, |e| (e.chave.as_str(), e.observado), |e, o| EscolhaMantenedor { observado: o, ..e.clone() }, chave, observado, salvando)
}

/// Descrição escrita neste cliente, mostrada no lugar da cópia do host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RascunhoDescricao {
    pub chave: String,
    pub observado: Option<i64>,
    /// `None` depois que o último salvamento falhou: até a leitura do host ninguém sabe o que entrou.
    pub corpo: Option<String>,
    pub salvamentos: u32,
}

pub fn description_draft_in_force(r: Option<&RascunhoDescricao>, chave: &str, observado: Option<i64>) -> Option<RascunhoDescricao> {
    let salvando = r.is_some_and(|r| r.salvamentos > 0);
    maintainer_edits_choice_in_force(r, |r| (r.chave.as_str(), r.observado), |r, o| RascunhoDescricao { observado: o, ..r.clone() }, chave, observado, salvando)
}

pub fn start_description_save(r: Option<&RascunhoDescricao>, url: &str, observado: Option<i64>, corpo: &str) -> RascunhoDescricao {
    let s = r.filter(|r| r.chave == url).map(|r| r.salvamentos).unwrap_or(0);
    RascunhoDescricao { chave: url.into(), observado, corpo: Some(corpo.into()), salvamentos: s + 1 }
}

/// Cada salvamento grava o corpo inteiro: a falha só perde o corpo quando nenhum outro está rodando.
pub fn settle_description_save(r: Option<&RascunhoDescricao>, chave: &str, salvou: bool) -> Option<RascunhoDescricao> {
    let r = r?;
    if r.chave != chave || r.salvamentos == 0 {
        return Some(r.clone());
    }
    let s = r.salvamentos - 1;
    Some(RascunhoDescricao { salvamentos: s, corpo: if salvou || s > 0 { r.corpo.clone() } else { None }, ..r.clone() })
}

/// O host não deixa reescrever resumo de revisão por mutação de comentário.
pub fn can_edit_pull_request_comment(d: &SujeitoEdicao, tipo: &str, autor: Option<&str>, pode_editar: Option<bool>) -> bool {
    if !d.cap_editar_comentario || !matches!(tipo, "issue-comment" | "review-comment") {
        return false;
    }
    pode_editar.unwrap_or_else(|| mesmo_login(d.viewer.as_deref(), autor))
}

pub fn can_resolve_pull_request_thread(d: &SujeitoEdicao, pode_resolver: Option<bool>) -> bool {
    d.perm_resolver && pode_resolver != Some(false)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefMidia {
    Arquivo { caminho: String, relativo: Option<String> },
    Url(String),
}

struct PartesAbs {
    raiz: String,
    segs: Vec<String>,
    windows: bool,
}

fn partes_absolutas(caminho: &str) -> Option<PartesAbs> {
    let windows = is_windows_absolute_path(caminho) || caminho.starts_with("//");
    let n = if windows { caminho.replace('\\', "/") } else { caminho.to_string() };
    let prefixo: String = if windows {
        let b = n.as_bytes();
        if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/' {
            n[..3].to_string()
        } else if let Some(r) = n.strip_prefix("//") {
            let mut it = r.splitn(3, '/');
            let (h, s) = (it.next()?, it.next()?);
            if h.is_empty() || s.is_empty() {
                return None;
            }
            let base = format!("//{h}/{s}");
            if n.len() > base.len() { format!("{base}/") } else { base }
        } else {
            return None;
        }
    } else if n.starts_with('/') {
        "/".into()
    } else {
        return None;
    };
    let mut segs: Vec<String> = Vec::new();
    for s in n[prefixo.len().min(n.len())..].split('/') {
        match s {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            s => segs.push(s.into()),
        }
    }
    let raiz = prefixo.trim_end_matches('/').to_string();
    Some(PartesAbs { raiz: if windows { raiz.to_lowercase() } else { raiz }, segs, windows })
}

pub fn media_file_reference(caminho: &str, workspace: Option<&str>) -> RefMidia {
    let sem = RefMidia::Arquivo { caminho: caminho.into(), relativo: None };
    let (Some(t), Some(w)) = (partes_absolutas(caminho), workspace.filter(|w| !w.is_empty()).and_then(partes_absolutas)) else { return sem };
    let dentro = t.windows == w.windows
        && t.raiz == w.raiz
        && t.segs.len() > w.segs.len()
        && w.segs.iter().zip(&t.segs).all(|(a, b)| if w.windows { a.to_lowercase() == b.to_lowercase() } else { a == b });
    if !dentro {
        return sem;
    }
    RefMidia::Arquivo { caminho: caminho.into(), relativo: Some(t.segs[w.segs.len()..].join("/")) }
}

/// Passe a fonte escrita, não a URL gerada para o player.
pub fn media_url_reference(url: &str) -> Option<RefMidia> {
    let l = url.to_lowercase();
    if !(l.starts_with("http://") || l.starts_with("https://") || l.starts_with("//")) {
        return None;
    }
    let completa = if url.starts_with("//") { format!("https:{url}") } else { url.to_string() };
    let p = parse_url(&completa, None)?;
    matches!(p.protocolo.as_str(), "http" | "https").then(|| RefMidia::Url(url.into()))
}

fn decodifica_uri(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// Caminho local já vem decodificado; o nome de uma URL é decodificado uma vez só.
pub fn media_reference_file_name(r: &RefMidia) -> Option<String> {
    match r {
        RefMidia::Arquivo { caminho, .. } => {
            let windows = is_windows_absolute_path(caminho) || caminho.starts_with("//");
            let ultimo = if windows { caminho.rsplit(['\\', '/']).next() } else { caminho.rsplit('/').next() };
            ultimo.filter(|s| !s.is_empty()).map(str::to_string)
        }
        RefMidia::Url(u) => {
            let completa = if u.starts_with("//") { format!("https:{u}") } else { u.clone() };
            let p = parse_url(&completa, None)?;
            p.caminho.rsplit('/').next().filter(|s| !s.is_empty()).map(decodifica_uri)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AtributosLogErro {
    pub tipo: &'static str,
    pub nome: Option<String>,
    pub tag: Option<String>,
    pub trace_id: Option<String>,
    pub pilha: Option<String>,
}

fn rotulo_seguro(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?;
    let padrao = ["Error", "EvalError", "RangeError", "ReferenceError", "SyntaxError", "TypeError", "URIError", "AggregateError", "DOMException"];
    let sufixo = (s.ends_with("Error") || s.ends_with("Failure"))
        && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && s.chars().all(|c| c.is_ascii_alphanumeric());
    (padrao.contains(&s) || sufixo).then(|| s.to_string())
}

fn trace_seguro(v: &Value) -> Option<String> {
    let mut atual = v;
    for _ in 0..64 {
        let Value::Object(o) = atual else { return None };
        if let Some(Value::String(t)) = o.get("traceId") {
            if (1..=128).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-')) {
                return Some(t.clone());
            }
        }
        atual = o.get("cause")?;
    }
    None
}

fn limpa_url(u: &str) -> String {
    let Some(mut p) = parse_url(u, None) else { return u.to_string() };
    let cauda = if !p.fragmento.is_empty() { &p.fragmento } else { &p.busca };
    let pos: String = {
        let mut partes: Vec<&str> = cauda.rsplit(':').collect();
        let mut nums = Vec::new();
        while nums.len() < 2 && partes.len() > 1 && !partes[0].is_empty() && partes[0].chars().all(|c| c.is_ascii_digit()) {
            nums.push(partes.remove(0));
        }
        nums.iter().rev().map(|n| format!(":{n}")).collect()
    };
    if let Some(i) = p.host.rfind('@') {
        p.host = p.host[i + 1..].to_string();
    }
    p.busca.clear();
    p.fragmento.clear();
    p.href() + &pos
}

fn limpa_quadro(q: &str) -> String {
    let mut out = String::new();
    let mut resto = q;
    while let Some(i) = ["https://", "http://", "file://"].iter().filter_map(|p| resto.find(p)).min() {
        out.push_str(&resto[..i]);
        let fim = resto[i..].find(|c: char| c.is_whitespace() || c == ')').map(|f| i + f).unwrap_or(resto.len());
        out.push_str(&limpa_url(&resto[i..fim]));
        resto = &resto[fim..];
    }
    out.push_str(resto);
    out
}

/// `safeErrorLogAttributes` sobre um erro em JSON: `{"name", "stack", "_tag", "traceId", "cause"}`.
/// Um objeto com `stack` string conta como `Error`.
pub fn safe_error_log_attributes(erro: &Value) -> AtributosLogErro {
    let tag = rotulo_seguro(erro.get("_tag"));
    let trace_id = trace_seguro(erro);
    if let Some(pilha) = erro.get("stack").and_then(Value::as_str) {
        let quadros: Vec<String> = pilha
            .lines()
            .filter(|l| l.trim_start().starts_with("at ") || l.split_once('@').is_some_and(|(a, b)| !a.is_empty() && !a.contains(char::is_whitespace) && (b.starts_with("http://") || b.starts_with("https://") || b.starts_with("file://"))))
            .take(32)
            .map(limpa_quadro)
            .collect();
        return AtributosLogErro { tipo: "error", nome: rotulo_seguro(erro.get("name")), tag, trace_id, pilha: (!quadros.is_empty()).then(|| quadros.join("\n")) };
    }
    let tipo = match erro {
        Value::Null => "null",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        _ => "primitive",
    };
    AtributosLogErro { tipo, tag, trace_id, ..Default::default() }
}
