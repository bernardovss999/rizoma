//! Âncora de link de pull request (`pullRequestAnchor.ts`): abas, arquivos do diff, linhas, comentários.
//! URL lida à mão (`esquema://autoridade/caminho?consulta#hash`); hashes MD5, SHA-1 e SHA-256 próprios.

const MAX_SAFE: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestAnchorRange {
    pub start: u64,
    pub side: Side,
    pub end: u64,
    pub end_side: Side,
    pub old_line: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PullRequestAnchor {
    Code,
    Commits,
    Checks,
    Diff { digest: String, range: Option<PullRequestAnchorRange> },
    Timeline { anchor: String },
    Summary { anchor: String },
}

struct ParsedUrl<'a> {
    pathname: &'a str,
    query: &'a str,
    hash: &'a str,
}

fn parse_url(url: &str) -> Option<ParsedUrl<'_>> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return None;
    }
    let (before_hash, hash) = match rest.split_once('#') {
        Some((a, h)) => (a, h),
        None => (rest, ""),
    };
    let (before_query, query) = match before_hash.split_once('?') {
        Some((a, q)) => (a, q),
        None => (before_hash, ""),
    };
    let slash = before_query.find('/');
    let host = &before_query[..slash.unwrap_or(before_query.len())];
    if host.is_empty() {
        return None;
    }
    let pathname = slash.map_or("/", |i| &before_query[i..]);
    Some(ParsedUrl { pathname, query, hash })
}

fn percent_decode_uri(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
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

fn query_get(query: &str, name: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let decode = |s: &str| percent_decode_uri(&s.replace('+', " "));
        if decode(k).as_deref() == Some(name) {
            return Some(decode(v).unwrap_or_else(|| v.to_string()));
        }
    }
    None
}

fn url_hash(url: Option<&str>) -> String {
    url.and_then(parse_url)
        .and_then(|u| percent_decode_uri(u.hash))
        .unwrap_or_default()
}

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_hex_len(s: &str, n: usize) -> bool {
    s.len() == n && is_hex(s)
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn num(s: &str) -> u64 {
    s.parse::<u64>().unwrap_or(u64::MAX)
}

fn is_line(n: u64) -> bool {
    (1..=MAX_SAFE).contains(&n)
}

fn split_digits(s: &str) -> (&str, &str) {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    s.split_at(end)
}

/// `/pull/7`, `/pulls/7` ou `/-/merge_requests/7` seguido de `/aba[/resto]` no fim do caminho.
fn tab_after_pull(pathname: &str) -> Option<(String, String)> {
    let lower = pathname.to_ascii_lowercase();
    for (i, _) in lower.match_indices('/') {
        let rest = &lower[i..];
        let after = if let Some(r) = rest.strip_prefix("/pulls") {
            r
        } else if let Some(r) = rest.strip_prefix("/pull") {
            r
        } else if let Some(r) = rest.strip_prefix("/-/merge_requests") {
            r
        } else {
            continue;
        };
        let Some(after) = after.strip_prefix('/') else { continue };
        let (digits, after) = split_digits(after);
        if digits.is_empty() {
            continue;
        }
        let Some(after) = after.strip_prefix('/') else { continue };
        let end = after.find(|c: char| !c.is_ascii_lowercase()).unwrap_or(after.len());
        let (tab, tail) = after.split_at(end);
        if tab.is_empty() {
            continue;
        }
        if tail.is_empty() {
            return Some((tab.to_string(), String::new()));
        }
        if let Some(rest) = tail.strip_prefix('/') {
            return Some((tab.to_string(), rest.to_string()));
        }
    }
    None
}

fn path_tab(pathname: &str) -> Option<PullRequestAnchor> {
    let (tab, rest) = tab_after_pull(pathname).unwrap_or_default();
    match tab.as_str() {
        "files" | "changes" | "diffs" => Some(PullRequestAnchor::Code),
        "commits" => {
            if rest.is_empty() {
                Some(PullRequestAnchor::Commits)
            } else {
                let sha = rest.strip_suffix('/').unwrap_or(&rest);
                is_hex_len(sha, 40).then_some(PullRequestAnchor::Code)
            }
        }
        "checks" | "pipelines" => rest.is_empty().then_some(PullRequestAnchor::Checks),
        _ => None,
    }
}

fn is_gitlab_diffs_path(pathname: &str) -> bool {
    let lower = pathname.to_ascii_lowercase();
    let trimmed = lower.strip_suffix('/').unwrap_or(&lower);
    let Some(head) = trimmed.strip_suffix("/diffs") else { return false };
    let Some(i) = head.rfind("/-/merge_requests/") else { return false };
    is_digits(&head[i + "/-/merge_requests/".len()..])
}

fn gitlab_line(start: u64, side: Side, old_line: u64) -> Option<PullRequestAnchorRange> {
    if !is_line(start) {
        return None;
    }
    Some(PullRequestAnchorRange {
        start,
        side,
        end: start,
        end_side: side,
        old_line: is_line(old_line).then_some(old_line),
    })
}

fn gitlab_diff_anchor(anchor: &str, file: Option<&str>) -> Option<PullRequestAnchor> {
    if let Some(rest) = strip_prefix_ci(anchor, "line_") {
        if let Some((digest, tail)) = rest.split_once('_') {
            if is_hex_len(digest, 9) {
                let (right, digits) = match tail.strip_prefix(['A', 'a']) {
                    Some(d) => (true, d),
                    None => (false, tail),
                };
                if is_digits(digits) {
                    return Some(PullRequestAnchor::Diff {
                        digest: digest.to_lowercase(),
                        range: gitlab_line(num(digits), if right { Side::Right } else { Side::Left }, 0),
                    });
                }
            }
        }
    }
    let body = strip_prefix_ci(anchor, "diff-content-").unwrap_or(anchor);
    let mut code: Option<(&str, Option<(&str, &str)>)> = None;
    if body.len() >= 40 && body.is_char_boundary(40) {
        let (digest, tail) = body.split_at(40);
        if is_hex(digest) {
            if tail.is_empty() {
                code = Some((digest, None));
            } else if let Some(t) = tail.strip_prefix('_') {
                if let Some((o, n)) = t.split_once('_') {
                    if is_digits(o) && is_digits(n) {
                        code = Some((digest, Some((o, n))));
                    }
                }
            }
        }
    }
    let digest = match code {
        Some((d, _)) => d.to_string(),
        None if anchor.is_empty() => file.filter(|f| is_hex_len(f, 40))?.to_string(),
        None => return None,
    };
    let range = match code.and_then(|(_, l)| l) {
        None => None,
        Some((o, n)) => {
            let (old, new) = (num(o), num(n));
            if new == 0 { gitlab_line(old, Side::Left, 0) } else { gitlab_line(new, Side::Right, old) }
        }
    };
    Some(PullRequestAnchor::Diff { digest: digest.to_lowercase(), range })
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])
}

/// `[LR]\d+(-[LR]\d+)?` consumindo tudo.
fn line_suffix(s: &str) -> Option<(char, &str, Option<(char, &str)>)> {
    let mut chars = s.chars();
    let side = chars.next().filter(|c| matches!(c, 'L' | 'R' | 'l' | 'r'))?;
    let (a, rest) = split_digits(&s[1..]);
    if a.is_empty() {
        return None;
    }
    if rest.is_empty() {
        return Some((side, a, None));
    }
    let rest = rest.strip_prefix('-')?;
    let side2 = rest.chars().next().filter(|c| matches!(c, 'L' | 'R' | 'l' | 'r'))?;
    let b = &rest[1..];
    is_digits(b).then_some((side, a, Some((side2, b))))
}

fn side_of(c: char) -> Side {
    if c.eq_ignore_ascii_case(&'l') { Side::Left } else { Side::Right }
}

/// Dígitos do apelido de comentário de revisão: `r123`, `discussion-diff-123R5-L9`.
fn discussion_alias(anchor: &str) -> Option<&str> {
    let rest = strip_prefix_ci(anchor, "discussion-diff-").or_else(|| strip_prefix_ci(anchor, "r"))?;
    let (digits, tail) = split_digits(rest);
    if digits.is_empty() || (!tail.is_empty() && line_suffix(tail).is_none()) {
        return None;
    }
    Some(digits)
}

fn normalize_comment_anchor(anchor: &str) -> String {
    match discussion_alias(anchor) {
        Some(d) => format!("discussion_r{d}"),
        None => anchor.to_string(),
    }
}

fn is_timeline_anchor(anchor: &str) -> bool {
    for prefix in ["issuecomment-", "pullrequestreview-", "discussion_r", "r", "commitcomment-", "event-", "note_", "comment-"] {
        if let Some(rest) = strip_prefix_ci(anchor, prefix) {
            if is_digits(rest) {
                return true;
            }
        }
    }
    discussion_alias(anchor).is_some() && strip_prefix_ci(anchor, "discussion-diff-").is_some()
}

/// A faixa a selecionar, depois de o diff mostrar se a linha antiga do código do GitLab foi removida.
pub fn resolve_pull_request_anchor_range(
    range: &PullRequestAnchorRange,
    is_removed_line: impl Fn(u64) -> bool,
) -> PullRequestAnchorRange {
    match range.old_line {
        Some(old) if is_removed_line(old) => gitlab_line(old, Side::Left, 0).unwrap_or_else(|| range.clone()),
        _ => range.clone(),
    }
}

pub fn parse_pull_request_anchor(url: Option<&str>) -> Option<PullRequestAnchor> {
    let url = url?;
    let parsed = parse_url(url)?;
    let fallback = path_tab(parsed.pathname);
    let anchor = url_hash(Some(url));
    let file = if is_gitlab_diffs_path(parsed.pathname) { query_get(parsed.query, "file") } else { None };
    if let Some(gl) = gitlab_diff_anchor(&anchor, file.as_deref()) {
        return Some(gl);
    }
    if anchor.is_empty() {
        return fallback;
    }
    if let Some(rest) = strip_prefix_ci(&anchor, "diff-") {
        let end = rest.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(rest.len());
        let (digest, tail) = rest.split_at(end);
        if !digest.is_empty() {
            if tail.is_empty() {
                return Some(PullRequestAnchor::Diff { digest: digest.to_lowercase(), range: None });
            }
            if let Some((side, a, b)) = line_suffix(tail) {
                let start = num(a);
                let end_n = b.map_or(start, |(_, n)| num(n));
                if !is_line(start) || !is_line(end_n) {
                    return fallback;
                }
                return Some(PullRequestAnchor::Diff {
                    digest: digest.to_lowercase(),
                    range: Some(PullRequestAnchorRange {
                        start,
                        side: side_of(side),
                        end: end_n,
                        end_side: side_of(b.map_or(side, |(s, _)| s)),
                        old_line: None,
                    }),
                });
            }
        }
    }
    if is_timeline_anchor(&anchor) {
        return Some(PullRequestAnchor::Timeline { anchor: normalize_comment_anchor(&anchor) });
    }
    fallback.or(Some(PullRequestAnchor::Summary { anchor }))
}

pub fn pull_request_anchor_matches_url(anchor: &str, url: Option<&str>) -> bool {
    normalize_comment_anchor(&url_hash(url)) == anchor
}

#[derive(Clone, Debug)]
pub struct AnchoredComment {
    pub url: Option<String>,
    pub created_at: String,
    pub review_url: Option<String>,
}

/// Revisão sem texto próprio aparece só pelos comentários de linha; o link vai ao mais antigo deles.
pub fn resolve_pull_request_review_anchor(
    anchor: &str,
    comment_urls: &[Option<String>],
    review_threads: &[Vec<AnchoredComment>],
) -> String {
    let is_review = strip_prefix_ci(anchor, "pullrequestreview-").is_some_and(is_digits);
    if !is_review {
        return anchor.to_string();
    }
    if comment_urls.iter().any(|u| pull_request_anchor_matches_url(anchor, u.as_deref())) {
        return anchor.to_string();
    }
    let mut posted: Option<&AnchoredComment> = None;
    for comment in review_threads.iter().flatten() {
        if comment.url.is_none() || !pull_request_anchor_matches_url(anchor, comment.review_url.as_deref()) {
            continue;
        }
        if posted.is_none_or(|p| comment.created_at < p.created_at) {
            posted = Some(comment);
        }
    }
    let own = posted.map(|c| normalize_comment_anchor(&url_hash(c.url.as_deref()))).unwrap_or_default();
    if own.is_empty() { anchor.to_string() } else { own }
}

pub fn pull_request_diff_path_matches(digest: &str, path: &str) -> bool {
    let bytes = path.as_bytes();
    if digest.len() == 40 || digest.len() == 9 {
        return hex(&sha1(bytes)).starts_with(digest);
    }
    digest == if digest.len() == 32 { hex(&md5(bytes)) } else { hex(&sha256(bytes)) }
}

pub fn pull_request_link_commit(url: Option<&str>) -> Option<String> {
    let parsed = parse_url(url?)?;
    let commit = if is_gitlab_diffs_path(parsed.pathname) {
        query_get(parsed.query, "commit_id")
    } else {
        commit_in_path(parsed.pathname)
    }?;
    is_hex_len(&commit, 40).then_some(commit)
}

fn commit_in_path(pathname: &str) -> Option<String> {
    let lower = pathname.to_ascii_lowercase();
    for (i, _) in lower.match_indices('/') {
        let rest = &lower[i..];
        let Some(after) = rest.strip_prefix("/pulls").or_else(|| rest.strip_prefix("/pull")) else { continue };
        let Some(after) = after.strip_prefix('/') else { continue };
        let (digits, after) = split_digits(after);
        if digits.is_empty() {
            continue;
        }
        let Some(after) = after.strip_prefix("/commits/") else { continue };
        let sha = after.strip_suffix('/').unwrap_or(after);
        if is_hex_len(sha, 40) {
            return Some(pathname[pathname.len() - after.len()..][..40].to_string());
        }
    }
    None
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn pad(data: &[u8], big_endian_len: bool) -> Vec<u8> {
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.extend_from_slice(&if big_endian_len { bits.to_be_bytes() } else { bits.to_le_bytes() });
    msg
}

pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    for chunk in pad(data, true).chunks(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    for chunk in pad(data, true).chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for (x, y) in h.iter_mut().zip(v) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
        14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15,
        21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64).map(|i| ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32).collect();
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    for chunk in pad(data, false).chunks(64) {
        let m: Vec<u32> = chunk.chunks(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, v) in [a0, b0, c0, d0].iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}
