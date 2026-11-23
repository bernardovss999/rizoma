//! Pontuação de busca do T3 (`packages/shared/src/searchRanking.ts`): exato < prefixo < fronteira < contém <
//! subsequência; menor é melhor. E a inserção ordenada com limite (os N melhores).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

#[derive(Clone, Debug, PartialEq)]
pub struct ResultadoRanqueado<T> {
    pub item: T,
    pub score: i64,
    pub tie_breaker: String,
}

/// `normalizeSearchQuery`: apara, tira o prefixo pedido (ex.: `@`, `/`) e põe em minúsculas.
pub fn normalize_search_query(input: &str, prefixo: Option<&dyn Fn(&str) -> &str>) -> String {
    let t = input.trim();
    if t.is_empty() {
        return String::new();
    }
    match prefixo {
        Some(f) => f(t).to_lowercase(),
        None => t.to_lowercase(),
    }
}

/// `scoreSubsequenceMatch`: posição do primeiro casamento ×2, lacunas ×3, extensão e comprimento (até 64).
pub fn score_subsequence_match(value: &str, query: &str, ignore_position: bool) -> Option<i64> {
    let q: Vec<u16> = query.encode_utf16().collect();
    if q.is_empty() {
        return Some(0);
    }
    let v: Vec<u16> = value.encode_utf16().collect();
    let (mut qi, mut first, mut prev, mut gap) = (0usize, -1i64, -1i64, 0i64);
    for (vi, &c) in v.iter().enumerate() {
        if c != q[qi] {
            continue;
        }
        let vi = vi as i64;
        if first == -1 {
            first = vi;
        }
        if prev != -1 {
            gap += vi - prev - 1;
        }
        prev = vi;
        qi += 1;
        if qi == q.len() {
            let span = vi - first + 1 - q.len() as i64;
            if ignore_position {
                return Some(gap * 3 + span);
            }
            let len = 64.min(v.len() as i64 - q.len() as i64);
            return Some(first * 2 + gap * 3 + span + len);
        }
    }
    None
}

fn length_penalty(value: &str, query: &str) -> i64 {
    (value.encode_utf16().count() as i64 - query.encode_utf16().count() as i64).clamp(0, 64)
}

/// Índice em unidades UTF-16, como `indexOf` do JS.
fn index_of(value: &str, agulha: &str) -> Option<i64> {
    value.find(agulha).map(|b| value[..b].encode_utf16().count() as i64)
}

#[derive(Clone, Debug, Default)]
pub struct EntradaPontuacao<'a> {
    pub value: &'a str,
    pub query: &'a str,
    pub exact_base: i64,
    pub prefix_base: Option<i64>,
    pub boundary_base: Option<i64>,
    pub includes_base: Option<i64>,
    pub fuzzy_base: Option<i64>,
    /// Padrão: espaço, `-`, `_` e `/`.
    pub boundary_markers: Option<&'a [&'a str]>,
    pub ignore_position: bool,
}

/// `scoreQueryMatch` (valor e busca já aparados e em minúsculas).
pub fn score_query_match(e: &EntradaPontuacao) -> Option<i64> {
    let (value, query) = (e.value, e.query);
    let pen = if e.ignore_position { 0 } else { length_penalty(value, query) };
    if value.is_empty() || query.is_empty() {
        return None;
    }
    if value == query {
        return Some(e.exact_base);
    }
    if let Some(b) = e.prefix_base {
        if value.starts_with(query) {
            return Some(b + pen);
        }
    }
    if let Some(b) = e.boundary_base {
        let marcadores: &[&str] = e.boundary_markers.unwrap_or(&[" ", "-", "_", "/"]);
        let melhor = marcadores
            .iter()
            .filter_map(|m| index_of(value, &format!("{m}{query}")).map(|i| i + m.encode_utf16().count() as i64))
            .min();
        if let Some(i) = melhor {
            return Some(b + if e.ignore_position { 0 } else { i * 2 } + pen);
        }
    }
    if let Some(b) = e.includes_base {
        if let Some(i) = index_of(value, query) {
            return Some(b + if e.ignore_position { 0 } else { i * 2 } + pen);
        }
    }
    if let Some(b) = e.fuzzy_base {
        if let Some(s) = score_subsequence_match(value, query, e.ignore_position) {
            return Some(b + s);
        }
    }
    None
}

fn compara<T>(a: &ResultadoRanqueado<T>, b: &ResultadoRanqueado<T>) -> std::cmp::Ordering {
    a.score.cmp(&b.score).then_with(|| a.tie_breaker.to_lowercase().cmp(&b.tie_breaker.to_lowercase()).then(a.tie_breaker.cmp(&b.tie_breaker)))
}

/// `insertRankedSearchResult`: insere na ordem (empate vai depois dos iguais) e mantém só `limite` itens.
pub fn insert_ranked_search_result<T>(lista: &mut Vec<ResultadoRanqueado<T>>, candidato: ResultadoRanqueado<T>, limite: usize) {
    if limite == 0 {
        return;
    }
    let i = lista.partition_point(|x| compara(&candidato, x) != std::cmp::Ordering::Less);
    if lista.len() < limite {
        lista.insert(i, candidato);
        return;
    }
    if i >= limite {
        return;
    }
    lista.insert(i, candidato);
    lista.pop();
}
