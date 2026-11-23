//! Gatilhos do compositor (`packages/shared/src/composerTrigger.ts`): `/comando` (sem confundir com caminho),
//! `#PR` (fora de parênteses e colchetes), `$skill` (sem confundir com dinheiro: `$9.99`, `$10k`), `@caminho`;
//! link de arquivo em markdown com o nome como rótulo; troca de trecho; `/clear` e `/side`/`/btw`.
//!
//! Índices em caracteres (como o cursor do egui).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoGatilho {
    Path,
    PullRequest,
    SlashCommand,
    Skill,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatilhoCompositor {
    pub kind: TipoGatilho,
    pub query: String,
    pub range_start: usize,
    pub range_end: usize,
}

/// `\p{Sc}`: símbolos de moeda.
pub fn simbolo_de_moeda(c: char) -> bool {
    matches!(c,
        '$' | '¢' | '£' | '¤' | '¥' | '֏' | '؋' | '߾' | '߿' | '৲' | '৳' | '৻' | '૱' | '௹' | '฿' | '៛'
        | '\u{20A0}'..='\u{20C0}' | '꠸' | '﷼' | '﹩' | '＄' | '￠' | '￡' | '￥' | '￦'
        | '\u{11FDD}'..='\u{11FE0}' | '\u{1E2FF}' | '\u{1ECB0}')
}

/// `\p{Ps}`: pontuação de abertura.
fn abertura(c: char) -> bool {
    matches!(c,
        '(' | '[' | '{' | '༺' | '༼' | '᚛' | '‚' | '„' | '⁅' | '⁽' | '₍' | '⌈' | '⌊' | '〈' | '❨' | '❪' | '❬' | '❮'
        | '❰' | '❲' | '❴' | '⟅' | '⟦' | '⟨' | '⟪' | '⟬' | '⟮' | '⦃' | '⦅' | '⦇' | '⦉' | '⦋' | '⦍' | '⦏' | '⦑'
        | '⦓' | '⦕' | '⦗' | '⧘' | '⧚' | '⧼' | '〈' | '《' | '「' | '『' | '【' | '〔' | '〖' | '〘' | '〚' | '〝'
        | '﴿' | '︗' | '︵' | '︷' | '︹' | '︻' | '︽' | '︿' | '﹁' | '﹃' | '﹇' | '﹙' | '﹛' | '﹝' | '（' | '［'
        | '｛' | '｟' | '｢')
}

fn basename(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

fn escape_label(l: &str) -> String {
    let mut o = String::new();
    for c in l.chars() {
        if matches!(c, '\\' | '[' | ']' | '*' | '_') {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

fn encode_destination(path: &str) -> String {
    let mut o = String::new();
    for c in path.chars() {
        match c {
            '(' => o.push_str("%28"),
            ')' => o.push_str("%29"),
            '#' => o.push_str("%23"),
            '?' => o.push_str("%3F"),
            c if c.is_ascii_alphanumeric() || ";,/:@&=+$-_.!~*'".contains(c) => o.push(c),
            c => {
                let mut b = [0u8; 4];
                for byte in c.encode_utf8(&mut b).bytes() {
                    o.push_str(&format!("%{byte:02X}"));
                }
            }
        }
    }
    o
}

/// `serializeComposerFileLink`: `[nome](caminho codificado)`; `__init__.py` não vira negrito.
pub fn serialize_composer_file_link(path: &str) -> String {
    format!("[{}]({})", escape_label(basename(path)), encode_destination(path))
}

fn espaco(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\t' | '\r')
}

/// `isPathWord`: uma segunda barra (ou contrabarra) na palavra faz dela um caminho.
pub fn is_path_word(cs: &[char], inicio: usize, cursor: usize) -> bool {
    let mut fim = cursor;
    while fim < cs.len() && !espaco(cs[fim]) {
        fim += 1;
    }
    cs[(inicio + 1).min(fim)..fim].iter().any(|&c| c == '/' || c == '\\')
}

/// `isCurrencyAmountQuery`: `^\.?[0-9][0-9,._]*(?:[kKmMbBtT]|[eE][0-9]+)?[.,;:!?)]*$`.
pub fn is_currency_amount_query(q: &str) -> bool {
    let cs: Vec<char> = q.chars().collect();
    let mut i = 0;
    if cs.get(i) == Some(&'.') {
        i += 1;
    }
    if !cs.get(i).is_some_and(char::is_ascii_digit) {
        return false;
    }
    // Tenta cada fim do `[0-9,._]*`, como o regex faz ao voltar atrás.
    let resto_ok = |j: usize| {
        let mut j = j;
        if cs.get(j).is_some_and(|c| "kKmMbBtT".contains(*c)) {
            j += 1;
        } else if cs.get(j).is_some_and(|c| *c == 'e' || *c == 'E') && cs.get(j + 1).is_some_and(char::is_ascii_digit) {
            j += 1;
            while cs.get(j).is_some_and(char::is_ascii_digit) {
                j += 1;
            }
        }
        cs[j..].iter().all(|c| ".,;:!?)".contains(*c))
    };
    let mut fim = i + 1;
    loop {
        if resto_ok(fim) {
            return true;
        }
        if !cs.get(fim).is_some_and(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '_')) {
            return false;
        }
        fim += 1;
    }
}

/// `detectComposerPullRequestTrigger`: `#` no começo ou depois de uma abertura; letras, números, `_` e `-`.
pub fn detect_composer_pull_request_trigger(token: &[char], cursor: usize) -> Option<GatilhoCompositor> {
    if token.first().is_some_and(|&c| c == '@' || simbolo_de_moeda(c)) {
        return None;
    }
    let hash = token.iter().rposition(|&c| c == '#')?;
    let q = &token[hash + 1..];
    let q_ok = q.is_empty() || (q[0].is_alphanumeric() && q.iter().all(|&c| c.is_alphanumeric() || c == '_' || c == '-'));
    let antes_ok = hash == 0 || abertura(token[hash - 1]);
    if !q_ok || !antes_ok {
        return None;
    }
    Some(GatilhoCompositor { kind: TipoGatilho::PullRequest, query: q.iter().collect(), range_start: cursor - q.len() - 1, range_end: cursor })
}

/// `detectComposerTrigger`.
pub fn detect_composer_trigger(text: &str, cursor: usize) -> Option<GatilhoCompositor> {
    let cs: Vec<char> = text.chars().collect();
    let cursor = cursor.min(cs.len());
    let mut i = cursor;
    while i > 0 && !espaco(cs[i - 1]) {
        i -= 1;
    }
    let token = &cs[i..cursor];
    let g = |kind, pula: usize| Some(GatilhoCompositor { kind, query: token[pula..].iter().collect(), range_start: i, range_end: cursor });
    if token.first() == Some(&'/') {
        if is_path_word(&cs, i, cursor) {
            return None;
        }
        return g(TipoGatilho::SlashCommand, 1);
    }
    if let Some(pr) = detect_composer_pull_request_trigger(token, cursor) {
        return Some(pr);
    }
    if token.first().is_some_and(|&c| simbolo_de_moeda(c)) {
        if is_currency_amount_query(&token[1..].iter().collect::<String>()) {
            return None;
        }
        return g(TipoGatilho::Skill, 1);
    }
    if token.first() == Some(&'@') {
        return g(TipoGatilho::Path, 1);
    }
    None
}

/// `replaceTextRange`: troca o trecho (índices em caracteres) e devolve o texto e o cursor depois da troca.
pub fn replace_text_range(text: &str, inicio: usize, fim: usize, troca: &str) -> (String, usize) {
    let cs: Vec<char> = text.chars().collect();
    let a = inicio.min(cs.len());
    let b = fim.min(cs.len()).max(a);
    let novo = format!("{}{}{}", cs[..a].iter().collect::<String>(), troca, cs[b..].iter().collect::<String>());
    (novo, a + troca.chars().count())
}

/// `isClearComposerCommand`: `/clear` sozinho arma uma sessão nova em vez de enviar.
pub fn is_clear_composer_command(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case("/clear")
}

/// `parseSideChatCommand`: `/side [pedido]` ou `/btw [pedido]` como mensagem inteira.
pub fn parse_side_chat_command(text: &str) -> Option<String> {
    let t = text.trim();
    let baixo = t.to_ascii_lowercase();
    let n = if baixo.starts_with("/side") { 5 } else if baixo.starts_with("/btw") { 4 } else { return None };
    let resto = &t[n..];
    if resto.is_empty() {
        return Some(String::new());
    }
    resto.starts_with(char::is_whitespace).then(|| resto.trim().to_owned())
}
