//! Links de conversa (T3 `packages/shared/src/threadLinks.ts` e `threadLinksCopy.ts`).
//!
//! `t3-thread://v1/{conversa}` (sem ambiente), `t3-thread://v2/{ambiente}/{conversa}` e o link
//! hospedado `https://app.t3.codes/threads/{ambiente}/{conversa}`. A troca só vale fora de código:
//! o T3 usa uma regex global com alternativas que "consomem" o texto (escape, cerca, código em
//! linha, link rotulado de conversa, outro link qualquer, autolink e link hospedado solto). Sem
//! crate de regex, o varredor abaixo reproduz a mesma ordem de alternativas, posição a posição.

use std::collections::HashSet;

pub const THREAD_LINK_PROTOCOL: &str = "t3-thread";
pub const DEFAULT_HOSTED_APP_URL: &str = "https://app.t3.codes";
const V1_PREFIX: &str = "t3-thread://v1/";
const V2_PREFIX: &str = "t3-thread://v2/";
const HOSTED_PREFIX: &str = "https://app.t3.codes/threads/";

/// Destino de uma conversa com ambiente (T3 `ScopedThreadRef`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScopedThreadRef {
    pub environment_id: String,
    pub thread_id: String,
}

impl ScopedThreadRef {
    pub fn new(environment_id: &str, thread_id: &str) -> Self {
        Self { environment_id: environment_id.to_string(), thread_id: thread_id.to_string() }
    }
}

/// Um link v1 não nomeia ambiente: o da mensagem, ou um único candidato, faz as vezes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadLink {
    pub environment_id: Option<String>,
    pub thread_id: String,
}

impl ThreadLink {
    pub fn v1(thread_id: &str) -> Self {
        Self { environment_id: None, thread_id: thread_id.to_string() }
    }
    pub fn v2(environment_id: &str, thread_id: &str) -> Self {
        Self { environment_id: Some(environment_id.to_string()), thread_id: thread_id.to_string() }
    }
}

/// `TrimmedNonEmptyString`: apara e recusa vazio.
fn decode_id(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// `decodeURIComponent`: `None` quando a sequência `%` é inválida (o T3 lança).
fn decode_uri_component(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Escapa até a pontuação segura de URL, para o ponto final de uma frase não virar parte do id.
fn hosted_segment(id: &str) -> String {
    encode_uri_component(id)
        .chars()
        .map(|c| match c {
            '.' | '!' | '~' | '*' | '\'' | '(' | ')' => format!("%{:X}", c as u32),
            _ => c.to_string(),
        })
        .collect()
}

fn origin_of(origin: &str) -> &str {
    let after_scheme = origin.find("://").map(|i| i + 3).unwrap_or(0);
    match origin[after_scheme..].find(['/', '?', '#']) {
        Some(i) => &origin[..after_scheme + i],
        None => origin,
    }
}

/// Abre a conversa de qualquer lugar (o app hospedado oferece o app de desktop).
pub fn hosted_thread_link(r: &ScopedThreadRef, origin: Option<&str>) -> String {
    let origin = origin_of(origin.unwrap_or(DEFAULT_HOSTED_APP_URL));
    format!("{origin}/threads/{}/{}", hosted_segment(&r.environment_id), hosted_segment(&r.thread_id))
}

fn is_hosted_segment_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '%' || c == '-'
}

fn hosted_segment_len(s: &str) -> usize {
    s.char_indices().find(|(_, c)| !is_hosted_segment_char(*c)).map(|(i, _)| i).unwrap_or(s.len())
}

fn parse_hosted_thread_link(href: &str) -> Option<ThreadLink> {
    let path = &href[HOSTED_PREFIX.len()..];
    let a = hosted_segment_len(path);
    if a == 0 || !path[a..].starts_with('/') {
        return None;
    }
    let rest = &path[a + 1..];
    let b = hosted_segment_len(rest);
    if b == 0 || b != rest.len() {
        return None;
    }
    let environment_id = decode_id(&decode_uri_component(&path[..a])?)?;
    let thread_id = decode_id(&decode_uri_component(rest)?)?;
    Some(ThreadLink { environment_id: Some(environment_id), thread_id })
}

/// Os ids como escritos: o id pode ter escapes `%` próprios, então não é decodificado, salvo no
/// link hospedado, que escapa sozinho.
pub fn parse_thread_link_href(href: &str) -> Option<ThreadLink> {
    if href.starts_with(HOSTED_PREFIX) {
        return parse_hosted_thread_link(href);
    }
    if let Some(rest) = href.strip_prefix(V1_PREFIX) {
        return decode_id(rest).map(|thread_id| ThreadLink { environment_id: None, thread_id });
    }
    let path = href.strip_prefix(V2_PREFIX)?;
    let slash = path.find('/')?;
    let environment_id = decode_id(&path[..slash])?;
    let thread_id = decode_id(&path[slash + 1..])?;
    Some(ThreadLink { environment_id: Some(environment_id), thread_id })
}

fn percent_decoded_thread_link_id(thread_id: &str) -> Option<String> {
    let decoded = decode_uri_component(thread_id)?;
    if decoded == thread_id { None } else { decode_id(&decoded) }
}

/// As conversas que um link pode nomear, no ambiente dele ou no da mensagem: como escrito e depois
/// decodificado.
pub fn thread_link_candidates(link: &ThreadLink, message_environment_id: &str) -> Vec<ScopedThreadRef> {
    let environment_id = link.environment_id.as_deref().unwrap_or(message_environment_id);
    let written = ScopedThreadRef::new(environment_id, &link.thread_id);
    match percent_decoded_thread_link_id(&link.thread_id) {
        None => vec![written],
        Some(decoded) => vec![written, ScopedThreadRef::new(environment_id, &decoded)],
    }
}

/// Um link v1 que o ambiente da mensagem não tem abre um único candidato em outro; v2 nunca.
pub fn guess_thread_link_ref(link: &ThreadLink, refs: &[ScopedThreadRef]) -> Option<ScopedThreadRef> {
    if link.environment_id.is_some() {
        return None;
    }
    let mut ids = vec![link.thread_id.clone()];
    if let Some(decoded) = percent_decoded_thread_link_id(&link.thread_id) {
        ids.push(decoded);
    }
    for thread_id in ids {
        let mut found: Option<&ScopedThreadRef> = None;
        for r in refs {
            if r.thread_id != thread_id {
                continue;
            }
            if found.is_some() {
                return None;
            }
            found = Some(r);
        }
        if let Some(r) = found {
            return Some(r.clone());
        }
    }
    None
}

fn thread_link_href(link: &ThreadLink) -> String {
    match &link.environment_id {
        None => format!("{V1_PREFIX}{}", link.thread_id),
        Some(env) => format!("{V2_PREFIX}{env}/{}", link.thread_id),
    }
}

fn link_label(label: Option<&str>) -> Option<String> {
    let label = label?;
    let replaced: String = label.chars().map(|c| if matches!(c, '[' | ']' | '\\' | '\r' | '\n') { ' ' } else { c }).collect();
    Some(replaced.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Sem rótulo, um autolink: os clientes mostram o título atual da conversa.
pub fn format_thread_link(link: &ThreadLink, label: Option<&str>) -> String {
    let cleaned = link_label(label).unwrap_or_default();
    let href = thread_link_href(link);
    let destination = if href.contains(['(', ')']) { format!("<{href}>") } else { href.clone() };
    if cleaned.is_empty() { format!("<{href}>") } else { format!("[{cleaned}]({destination})") }
}

/// O que se copia para fora: um link Markdown que abre a conversa em qualquer lugar.
pub fn format_hosted_thread_link(r: &ScopedThreadRef, label: &str, origin: Option<&str>) -> String {
    let href = hosted_thread_link(r, origin);
    let cleaned = link_label(Some(label)).unwrap_or_default();
    if cleaned.is_empty() { href } else { format!("[{cleaned}]({href})") }
}

pub fn has_thread_links(markdown: &str) -> bool {
    markdown.contains("t3-thread://v") || markdown.contains(HOSTED_PREFIX)
}

// ---------------------------------------------------------------- varredor (THREAD_LINK_OUTSIDE_CODE)

/// Uma ocorrência: faixa de bytes, o destino de conversa (se houver) e o rótulo do link Markdown.
struct Ocorrencia {
    inicio: usize,
    fim: usize,
    href: Option<String>,
    rotulo: Option<String>,
}

fn is_ascii_punct_escapavel(c: char) -> bool {
    matches!(c, '!'..='/' | ':'..='@' | '['..='`' | '{'..='~')
}

fn run_len(s: &str, ch: char) -> usize {
    s.chars().take_while(|c| *c == ch).count() * ch.len_utf8()
}

/// `THREAD_HREF[^\s<>]+` (com `extra` também proibido) ou `HOSTED_LINK`; devolve o comprimento.
fn thread_or_hosted(s: &str, proibidos: &[char]) -> Option<usize> {
    if s.starts_with(V1_PREFIX) || s.starts_with(V2_PREFIX) {
        let corpo = &s[V1_PREFIX.len()..];
        let n = corpo
            .char_indices()
            .find(|(_, c)| c.is_whitespace() || proibidos.contains(c))
            .map(|(i, _)| i)
            .unwrap_or(corpo.len());
        return (n > 0).then_some(V1_PREFIX.len() + n);
    }
    hosted_link_len(s)
}

/// `HOSTED_LINK` = prefixo + segmento + `/` + segmento (ambos gulosos).
fn hosted_link_len(s: &str) -> Option<usize> {
    let rest = s.strip_prefix(HOSTED_PREFIX)?;
    let a = hosted_segment_len(rest);
    if a == 0 || !rest[a..].starts_with('/') {
        return None;
    }
    let b = hosted_segment_len(&rest[a + 1..]);
    (b > 0).then_some(HOSTED_PREFIX.len() + a + 1 + b)
}

/// `\[LABEL\]` — devolve (rótulo, posição depois do `]`).
fn label_at(s: &str) -> Option<(&str, usize)> {
    let rest = s.strip_prefix('[')?;
    let n = rest.find(['[', ']', '\n']).unwrap_or(rest.len());
    if !rest[n..].starts_with(']') {
        return None;
    }
    Some((&rest[..n], 1 + n + 1))
}

fn alt_fence(s: &str) -> Option<usize> {
    let c = s.chars().next()?;
    if c != '`' && c != '~' {
        return None;
    }
    let n = run_len(s, c);
    if n < 3 {
        return None;
    }
    let delim = &s[..n];
    let corpo = &s[n..];
    let fim = corpo
        .char_indices()
        .map(|(i, _)| i)
        .find(|i| corpo[*i..].starts_with(delim))
        .map(|i| i + n)
        .unwrap_or(corpo.len());
    Some(n + fim)
}

fn alt_span(s: &str) -> Option<usize> {
    let n = run_len(s, '`');
    for k in (1..=n).rev() {
        let delim = &s[..k];
        let corpo = &s[k..];
        let linha = corpo.find('\n').unwrap_or(corpo.len());
        let achado = corpo[..linha].char_indices().map(|(i, _)| i).chain(std::iter::once(linha)).find(|i| corpo[*i..].starts_with(delim));
        if let Some(i) = achado {
            return Some(k + i + k);
        }
    }
    None
}

fn alt_labeled_thread(s: &str) -> Option<(usize, String, String)> {
    let (rotulo, p) = label_at(s)?;
    let rest = s[p..].strip_prefix('(')?;
    let p = p + 1;
    if let Some(dentro) = rest.strip_prefix('<') {
        if let Some(n) = thread_or_hosted(dentro, &['<', '>']) {
            if dentro[n..].starts_with(">)") {
                return Some((p + 1 + n + 2, dentro[..n].to_string(), rotulo.to_string()));
            }
        }
    }
    let n = thread_or_hosted(rest, &['>', ')'])?;
    rest[n..].starts_with(')').then(|| (p + n + 1, rest[..n].to_string(), rotulo.to_string()))
}

fn is_dest_char(c: char) -> bool {
    !c.is_whitespace() && c != '(' && c != ')'
}

fn dest_run(s: &str) -> usize {
    s.char_indices().find(|(_, c)| !is_dest_char(*c)).map(|(i, _)| i).unwrap_or(s.len())
}

/// `(?:[ \t]+(?:"[^"\n]*"|'[^'\n]*'))?\)` a partir de `s`.
fn title_and_close(s: &str) -> Option<usize> {
    if let Some(rest) = s.strip_prefix(')') {
        let _ = rest;
        return Some(1);
    }
    let espacos = s.chars().take_while(|c| *c == ' ' || *c == '\t').count();
    if espacos == 0 {
        return None;
    }
    let rest = &s[espacos..];
    let q = rest.chars().next()?;
    if q != '"' && q != '\'' {
        return None;
    }
    let corpo = &rest[1..];
    let fim = corpo.find([q, '\n'])?;
    if !corpo[fim..].starts_with(q) {
        return None;
    }
    corpo[fim + 1..].starts_with(')').then_some(espacos + 1 + fim + 1 + 1)
}

fn alt_other_link(s: &str) -> Option<usize> {
    let (_, p) = label_at(s)?;
    let rest = s[p..].strip_prefix('(')?;
    let p = p + 1;
    // Destino entre `<>`.
    if let Some(dentro) = rest.strip_prefix('<') {
        if let Some(n) = dentro.find(['<', '>', '\n']) {
            if dentro[n..].starts_with('>') {
                if let Some(t) = title_and_close(&dentro[n + 1..]) {
                    return Some(p + 1 + n + 1 + t);
                }
            }
        }
    }
    // Destino com um nível de parênteses; só o mais longo pode ser seguido de título ou `)`.
    let mut q = dest_run(rest);
    loop {
        let r = &rest[q..];
        let Some(dentro) = r.strip_prefix('(') else { break };
        let a = dest_run(dentro);
        if !dentro[a..].starts_with(')') {
            break;
        }
        let depois = &dentro[a + 1..];
        q += 1 + a + 1 + dest_run(depois);
    }
    title_and_close(&rest[q..]).map(|t| p + q + t)
}

fn alt_autolink(s: &str) -> Option<(usize, String)> {
    let dentro = s.strip_prefix('<')?;
    let n = thread_or_hosted(dentro, &['<', '>'])?;
    dentro[n..].starts_with('>').then(|| (1 + n + 1, dentro[..n].to_string()))
}

fn alt_bare(texto: &str, i: usize) -> Option<usize> {
    if let Some(prev) = texto[..i].chars().next_back() {
        if prev.is_ascii_alphanumeric() || "%/?#=&@+-".contains(prev) {
            return None;
        }
    }
    let n = hosted_link_len(&texto[i..])?;
    if let Some(next) = texto[i + n..].chars().next() {
        if next.is_ascii_alphanumeric() || "_%/?#-".contains(next) {
            return None;
        }
    }
    Some(n)
}

fn varrer(texto: &str) -> Vec<Ocorrencia> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < texto.len() {
        let s = &texto[i..];
        let c = s.chars().next().unwrap();
        let achado: Option<Ocorrencia> = (|| {
            if c == '\\' {
                if let Some(d) = s[1..].chars().next() {
                    if is_ascii_punct_escapavel(d) {
                        return Some(Ocorrencia { inicio: i, fim: i + 2, href: None, rotulo: None });
                    }
                }
            }
            if let Some(n) = alt_fence(s) {
                return Some(Ocorrencia { inicio: i, fim: i + n, href: None, rotulo: None });
            }
            if c == '`' {
                if let Some(n) = alt_span(s) {
                    return Some(Ocorrencia { inicio: i, fim: i + n, href: None, rotulo: None });
                }
            }
            if c == '[' {
                if let Some((n, href, rotulo)) = alt_labeled_thread(s) {
                    return Some(Ocorrencia { inicio: i, fim: i + n, href: Some(href), rotulo: Some(rotulo) });
                }
                if let Some(n) = alt_other_link(s) {
                    return Some(Ocorrencia { inicio: i, fim: i + n, href: None, rotulo: None });
                }
            }
            if c == '<' {
                if let Some((n, href)) = alt_autolink(s) {
                    return Some(Ocorrencia { inicio: i, fim: i + n, href: Some(href), rotulo: None });
                }
            }
            if c == 'h' {
                if let Some(n) = alt_bare(texto, i) {
                    return Some(Ocorrencia { inicio: i, fim: i + n, href: Some(texto[i..i + n].to_string()), rotulo: None });
                }
            }
            None
        })();
        match achado {
            Some(o) if o.fim > o.inicio => {
                i = o.fim;
                out.push(o);
            }
            _ => i += c.len_utf8(),
        }
    }
    out
}

/// Todas as conversas que os links do markdown podem nomear (fora de código), sem repetição.
pub fn thread_link_refs(markdown: &str, message_environment_id: &str) -> Vec<ScopedThreadRef> {
    let mut vistos = HashSet::new();
    let mut out: Vec<ScopedThreadRef> = Vec::new();
    for o in varrer(markdown) {
        let Some(link) = o.href.as_deref().and_then(parse_thread_link_href) else { continue };
        for r in thread_link_candidates(&link, message_environment_id) {
            if vistos.insert(r.clone()) {
                out.push(r);
            }
        }
    }
    out
}

/// Reescreve cada link fora de código a que `replace` responde. `label` é o texto do link Markdown.
pub fn replace_thread_links(markdown: &str, mut replace: impl FnMut(&ThreadLink, Option<&str>) -> Option<String>) -> String {
    if !has_thread_links(markdown) {
        return markdown.to_string();
    }
    let mut out = String::with_capacity(markdown.len());
    let mut pos = 0;
    for o in varrer(markdown) {
        out.push_str(&markdown[pos..o.inicio]);
        let fonte = &markdown[o.inicio..o.fim];
        let troca = o.href.as_deref().and_then(parse_thread_link_href).and_then(|link| replace(&link, o.rotulo.as_deref()));
        out.push_str(troca.as_deref().unwrap_or(fonte));
        pos = o.fim;
    }
    out.push_str(&markdown[pos..]);
    out
}

// ---------------------------------------------------------------- threadLinksCopy

pub const THREAD_NO_LONGER_AVAILABLE: &str = "Thread no longer available";
pub const THREAD_ON_ANOTHER_MACHINE: &str = "Thread on another machine";

/// Tradução pt-BR dos dois textos (o `resolve` do T3 em pt-BR).
pub fn resolver_pt_br(msg: &str) -> String {
    match msg {
        THREAD_NO_LONGER_AVAILABLE => "Conversa não está mais disponível".to_string(),
        THREAD_ON_ANOTHER_MACHINE => "Conversa em outra máquina".to_string(),
        outro => outro.to_string(),
    }
}

/// O texto em inglês (o `mFallback` do T3).
pub fn resolver_padrao(msg: &str) -> String {
    msg.to_string()
}

pub fn unknown_thread_link_label(link: &ThreadLink, message_environment_id: &str, resolve: &dyn Fn(&str) -> String) -> String {
    match &link.environment_id {
        None => resolve(THREAD_NO_LONGER_AVAILABLE),
        Some(env) if env == message_environment_id => resolve(THREAD_NO_LONGER_AVAILABLE),
        Some(_) => resolve(THREAD_ON_ANOTHER_MACHINE),
    }
}

/// Escreve cada link com o título atual da conversa (o hospedado vira v2). Link sem título vira
/// texto: o rótulo escrito ou um neutro, salvo um v1 rotulado, que pode abrir em outro lugar.
pub fn relabel_thread_links(
    markdown: &str,
    message_environment_id: &str,
    title: impl Fn(&ScopedThreadRef) -> Option<String>,
    resolve: &dyn Fn(&str) -> String,
) -> String {
    replace_thread_links(markdown, |written, label| {
        for r in thread_link_candidates(written, message_environment_id) {
            let Some(current) = title(&r) else { continue };
            let current = current.trim();
            let rotulo = if !current.is_empty() {
                current.to_string()
            } else if let Some(l) = label.filter(|l| !l.is_empty()) {
                l.to_string()
            } else {
                r.thread_id.clone()
            };
            return Some(format_thread_link(
                &ThreadLink { environment_id: written.environment_id.clone(), thread_id: r.thread_id.clone() },
                Some(&rotulo),
            ));
        }
        if label.is_some() && written.environment_id.is_none() {
            return None;
        }
        match label.map(str::trim).filter(|l| !l.is_empty()) {
            Some(l) => Some(l.to_string()),
            None => Some(unknown_thread_link_label(written, message_environment_id, resolve)),
        }
    })
}
