//! Busca da paleta e das menções (T3 `packages/shared/src/paletteSearch.ts`).
//!
//! Mesma ordem do T3: palavra inteira > começo de palavra > palavras juntas / um erro de digitação >
//! meio de palavra; recência e frequência de abertura (meia-vida de 14 dias) só reordenam dentro da
//! mesma classe; escolhas recentes na paleta ("picks") sobem a conversa para a mesma busca.
//! Busca em mensagens (`messageMatcher`), realce (`findSearchTokenRanges`, `splitSearchText`) e
//! termos com palavras-chave (`scoreSearchTerms`).
//!
//! Índices são de caractere (o T3 conta unidades UTF-16; iguais fora dos emojis). Sem crate de
//! normalização: os acentos latinos são dobrados por tabela.

pub const WORKTREE_BRANCH_PREFIX: &str = "t3";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchRange {
    pub start: usize,
    pub end: usize,
}

const fn r(start: usize, end: usize) -> SearchRange {
    SearchRange { start, end }
}

// ---------------------------------------------------------------------------------------------
// Classes de caractere

fn alnum(c: char) -> bool {
    c.is_alphanumeric()
}

fn simbolo(c: char) -> bool {
    // \p{So}: emojis e símbolos; aproximado pelos blocos mais usados.
    let u = c as u32;
    matches!(u, 0xA6 | 0xA9 | 0xAE | 0xB0 | 0x2100..=0x214F | 0x2190..=0x21FF | 0x2300..=0x23FF | 0x2460..=0x24FF | 0x2500..=0x27BF | 0x2B00..=0x2BFF | 0x1F000..=0x1FAFF)
        && !alnum(c)
}

fn marca(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

fn apostrofo(c: char) -> bool {
    c == '\'' || c == '\u{2019}'
}

fn cjk(c: char) -> bool {
    let u = c as u32;
    (0x3040..=0x30FF).contains(&u) || (0x3400..=0x4DBF).contains(&u) || (0x4E00..=0x9FFF).contains(&u) || (0xF900..=0xFAFF).contains(&u)
}

fn tem_palavra_cjk(token: &str) -> bool {
    token.chars().any(|c| cjk(c) || (0xAC00..=0xD7AF).contains(&(c as u32)))
}

const ACENTOS: &[(&str, char)] = &[
    ("àáâãäåāăąǎạảấầẩẫậắằẳẵặ", 'a'),
    ("çćĉċč", 'c'),
    ("ď", 'd'),
    ("èéêëēĕėęěẹẻẽếềểễệ", 'e'),
    ("ĝğġģ", 'g'),
    ("ĥ", 'h'),
    ("ìíîïĩīĭįǐỉị", 'i'),
    ("ĵ", 'j'),
    ("ķ", 'k'),
    ("ĺļľ", 'l'),
    ("ñńņň", 'n'),
    ("òóôõöōŏőǒơọỏốồổỗộớờởỡợ", 'o'),
    ("ŕŗř", 'r'),
    ("śŝşšș", 's'),
    ("ţťț", 't'),
    ("ùúûüũūŭůűųǔưụủứừửữự", 'u'),
    ("ŵ", 'w'),
    ("ýÿŷỳỵỷỹ", 'y'),
    ("źżž", 'z'),
];

/// Um caractere dobrado (caixa e acento), ou ele mesmo quando dobraria para mais de um.
fn dobrar(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    if c == '\u{2018}' || c == '\u{2019}' {
        return '\'';
    }
    // NFKD de um acento solto é espaço + marca; a marca sai.
    if matches!(c, '\u{A8}' | '\u{B4}' | '\u{B8}' | '\u{2D8}' | '\u{2D9}' | '\u{2DA}' | '\u{2DB}' | '\u{2DC}' | '\u{2DD}') {
        return ' ';
    }
    if c == '\u{130}' {
        return 'i';
    }
    let mut minus = c.to_lowercase();
    let baixo = match (minus.next(), minus.next()) {
        (Some(b), None) => b,
        _ => return c,
    };
    if baixo == 'ς' {
        return 'σ';
    }
    for (letras, base) in ACENTOS {
        if letras.contains(baixo) {
            return *base;
        }
    }
    baixo
}

fn dobrar_texto(chars: &[char]) -> Vec<char> {
    chars.iter().map(|c| dobrar(*c)).collect()
}

fn inicio_de_palavra(antes: Option<char>, anterior: Option<char>, c: char, proximo: Option<char>) -> bool {
    let apos_apostrofo = anterior.is_some_and(apostrofo) && antes.is_some_and(alnum);
    (alnum(c) || simbolo(c))
        && !apos_apostrofo
        && match anterior {
            None => true,
            Some(p) => {
                !alnum(p)
                    || (p.is_lowercase() && c.is_uppercase())
                    || (p.is_uppercase() && c.is_uppercase() && proximo.is_some_and(char::is_lowercase))
                    || p.is_numeric() != c.is_numeric()
                    || cjk(c)
            }
        }
}

#[derive(Clone, Debug)]
struct Campo {
    texto: Vec<char>,
    inicios: Vec<bool>,
}

fn preparar(fonte: &str) -> Campo {
    let chars: Vec<char> = fonte.chars().collect();
    let at = |i: isize| if i < 0 { None } else { chars.get(i as usize).copied() };
    let inicios = (0..chars.len())
        .map(|i| {
            let i = i as isize;
            inicio_de_palavra(at(i - 2), at(i - 1), chars[i as usize], at(i + 1))
        })
        .collect();
    Campo { texto: dobrar_texto(&chars), inicios }
}

fn achar(texto: &[char], token: &[char], de: usize) -> Option<usize> {
    if token.is_empty() || token.len() > texto.len() {
        return None;
    }
    (de..=texto.len() - token.len()).find(|&i| texto[i..i + token.len()] == *token)
}

const ASPAS: &[char] = &['"', '\'', '`', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}'];

/// `foldSearchQuery`: busca dobrada, com espaços colapsados; vazia quando não há o que casar.
pub fn fold_search_query(query: &str) -> String {
    let sem_aspas = query.trim_start().trim_start_matches(ASPAS).trim_end().trim_end_matches(ASPAS);
    // A forma composta (NFC) de um acento solto é a letra acentuada, que dobra para a base.
    let chars: Vec<char> = sem_aspas.chars().filter(|c| !marca(*c)).collect();
    let dobrado: String = dobrar_texto(&chars).into_iter().collect();
    dobrado.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fim_de_palavra(campo: &Campo, i: usize) -> usize {
    let mut fim = i + 1;
    while fim < campo.texto.len() && !campo.inicios[fim] && alnum(campo.texto[fim]) {
        fim += 1;
    }
    fim
}

/// Uma troca, inserção, remoção ou inversão de vizinhos; com `so_inversao`, só a inversão.
fn dentro_de_uma_edicao(a: &[char], b: &[char], so_inversao: bool) -> bool {
    if a.len().abs_diff(b.len()) > if so_inversao { 0 } else { 1 } {
        return false;
    }
    let mut i = 0;
    while i < a.len() && i < b.len() && a[i] == b[i] {
        i += 1;
    }
    let (ra, rb) = (&a[i..], &b[i..]);
    let trocado = ra.len() > 1 && rb.len() > 1 && ra[0] == rb[1] && ra[1] == rb[0] && ra[2..] == rb[2..];
    if so_inversao {
        return trocado;
    }
    let cauda = |s: &[char]| if s.is_empty() { Vec::new() } else { s[1..].to_vec() };
    trocado || ra == rb || cauda(ra) == cauda(rb) || cauda(ra) == rb || ra == cauda(rb).as_slice()
}

const WHOLE_WORD: f64 = 1.0;
const WHOLE_NAME: f64 = 1.5;
const MID_WORD: f64 = 0.3;
const TYPO: f64 = 0.45;
const JOINED_WORDS: f64 = 0.6;

#[derive(Clone, Debug)]
struct TokenMatch {
    score: f64,
    start: usize,
    end: usize,
    letters: Option<Vec<SearchRange>>,
}

fn casar_token(campo: &Campo, token: &[char], typos: bool, primario: bool, meio: bool) -> Option<TokenMatch> {
    if token.is_empty() {
        return None;
    }
    let mut best: Option<TokenMatch> = None;
    let fronteira_propria = !alnum(token[0]) && !simbolo(token[0]);
    let n = campo.texto.len();
    let mut idx = achar(&campo.texto, token, 0);
    while let Some(i) = idx {
        if campo.inicios[i] || fronteira_propria {
            let fim = i + token.len();
            let inteira = fim >= n || campo.inicios[fim] || !alnum(campo.texto[fim]);
            let mut run = fim;
            while run < n && alnum(campo.texto[run]) {
                run += 1;
            }
            let score = if inteira { WHOLE_WORD } else { 0.7 + 0.2 * token.len() as f64 / (run - i) as f64 };
            if best.as_ref().is_none_or(|b| score > b.score) {
                best = Some(TokenMatch { score, start: i, end: fim, letters: None });
            }
            if score == WHOLE_WORD {
                return best;
            }
        } else if meio && token.len() >= 4 && best.is_none() {
            best = Some(TokenMatch { score: MID_WORD, start: i, end: i + token.len(), letters: None });
        }
        idx = achar(&campo.texto, token, i + 1);
    }
    if best.as_ref().is_none_or(|b| b.score <= MID_WORD) && primario {
        if let Some(j) = casar_palavras_juntas(campo, token) {
            return Some(j);
        }
    }
    if best.as_ref().is_some_and(|b| b.score > MID_WORD) || !typos || token.len() < 3 {
        return best;
    }
    // Números não perdoam erro (PRs diferentes ficam distintos); palavras com dígitos sim.
    if token.iter().any(|c| c.is_alphabetic()) {
        for i in 0..n {
            if !campo.inicios[i] {
                continue;
            }
            let primeiro = campo.texto[i];
            let mantem = primeiro == token[0] || (token.len() > 3 && primeiro == token[1] && campo.texto.get(i + 1) == Some(&token[0]));
            if !mantem {
                continue;
            }
            let mut run = i + 1;
            while run < n && alnum(campo.texto[run]) {
                run += 1;
            }
            let palavra = &campo.texto[i..run];
            let curto = token.len() <= 4;
            let tamanhos: Vec<usize> = if curto { vec![token.len(), token.len() + 1] } else { vec![token.len(), token.len() - 1, token.len() + 1] };
            for t in tamanhos {
                if t > palavra.len() {
                    continue;
                }
                if dentro_de_uma_edicao(token, &palavra[..t], curto && t == token.len()) {
                    return Some(TokenMatch { score: TYPO, start: i, end: i + t, letters: None });
                }
            }
        }
    }
    best
}

fn casar_palavras_juntas(campo: &Campo, token: &[char]) -> Option<TokenMatch> {
    let primeiro_inicio = campo.inicios.iter().position(|b| *b);
    let n = campo.texto.len();
    for start in 0..n {
        if campo.texto[start] != token[0] || !campo.inicios[start] {
            continue;
        }
        let mut runs: Vec<SearchRange> = Vec::new();
        let mut at = start;
        let mut resto: &[char] = token;
        while !resto.is_empty() && at < n {
            let fim = fim_de_palavra(campo, at);
            if resto.len() <= fim - at && campo.texto[at..].starts_with(resto) {
                runs.push(r(at, at + resto.len()));
                resto = &[];
            } else if resto.starts_with(&campo.texto[at..fim]) {
                runs.push(r(at, fim));
                resto = &resto[fim - at..];
                at = fim;
                while at < n && !campo.inicios[at] {
                    at += 1;
                }
            } else {
                break;
            }
        }
        let Some(ultimo) = runs.last().copied() else { continue };
        if !resto.is_empty() || runs.len() < 2 {
            continue;
        }
        if ultimo.end == fim_de_palavra(campo, ultimo.start)
            || ultimo.end - ultimo.start >= 3
            || Some(start) == primeiro_inicio
            || runs[..runs.len() - 1].iter().all(|x| x.end - x.start >= 3)
        {
            return Some(TokenMatch { score: JOINED_WORDS, start, end: ultimo.end, letters: Some(runs) });
        }
    }
    None
}

#[derive(Clone, Debug, Default)]
struct CampoPesado {
    valor: String,
    peso: f64,
    palavras_inteiras: bool,
    palavra_chave: bool,
    contexto: bool,
    meio: bool,
}

fn campo(valor: &str, peso: f64) -> CampoPesado {
    CampoPesado { valor: valor.to_string(), peso, ..Default::default() }
}

#[derive(Clone, Debug)]
struct CasamentoCampos {
    quality: f64,
    whole_words: bool,
    strong: bool,
    primary_ranges: Vec<SearchRange>,
}

const FILLER_WORDS: [&str; 10] = ["a", "an", "and", "for", "in", "of", "on", "the", "to", "with"];

fn enchimento(token: &str) -> bool {
    FILLER_WORDS.contains(&token)
}

fn juntar_faixas(faixas: &[SearchRange]) -> Vec<SearchRange> {
    let mut ord = faixas.to_vec();
    ord.sort_by_key(|f| f.start);
    let mut out: Vec<SearchRange> = Vec::new();
    for f in ord {
        match out.last_mut() {
            Some(u) if f.start <= u.end => u.end = u.end.max(f.end),
            _ => out.push(f),
        }
    }
    out
}

const PICK_PREFIX_MIN_LENGTH: usize = 3;

fn casar_campos(consulta: &str, campos: &[CampoPesado], typos: bool) -> Option<CasamentoCampos> {
    if consulta.is_empty() {
        return None;
    }
    let primario_valor = campos.first().map(|c| c.valor.as_str()).filter(|v| !v.is_empty());
    let primario = primario_valor.map(preparar);
    let tokens: Vec<&str> = consulta.split(' ').filter(|t| !t.is_empty()).collect();
    if tokens.is_empty() {
        return None;
    }
    let enchimento_opcional = tokens.iter().any(|t| !enchimento(t));
    let preparados: Vec<Campo> = campos.iter().map(|c| preparar(&c.valor)).collect();
    let mut faixas: Vec<SearchRange> = Vec::new();
    let (mut total, mut contados) = (0.0, 0usize);
    let (mut nao_inteira, mut forte) = (false, true);
    for token in &tokens {
        let tk: Vec<char> = token.chars().collect();
        let mut best = 0.0f64;
        let mut best_primario: Option<TokenMatch> = None;
        let mut no_inicio = false;
        for (c, campo) in campos.iter().zip(&preparados) {
            if c.valor.is_empty() {
                continue;
            }
            let e_primario = primario_valor == Some(c.valor.as_str());
            if best >= c.peso && !e_primario && no_inicio {
                continue;
            }
            let ty = typos && !c.palavra_chave;
            let Some(m) = casar_token(campo, &tk, ty, e_primario, c.meio) else { continue };
            let minimo = if c.palavras_inteiras { WHOLE_WORD } else if c.palavra_chave { 0.7 } else { 0.0 };
            if m.score < minimo {
                continue;
            }
            if m.score >= 0.7 && !c.contexto {
                no_inicio = true;
            }
            if m.score * c.peso > best {
                best = m.score * c.peso;
            }
            if e_primario {
                best_primario = Some(m);
            }
        }
        if best == 0.0 {
            if enchimento_opcional && enchimento(token) {
                continue;
            }
            return None;
        }
        forte &= no_inicio;
        if let Some(bp) = best_primario {
            match bp.letters {
                Some(l) => faixas.extend(l),
                None => faixas.push(r(bp.start, bp.end)),
            }
        }
        total += best;
        contados += 1;
        if enchimento(token) {
            nao_inteira |= !enchimento_opcional;
        } else {
            nao_inteira |= tk.len() < PICK_PREFIX_MIN_LENGTH || best < WHOLE_WORD;
        }
    }
    let mut quality = total / contados as f64;
    if let Some(p) = &primario {
        let texto: String = p.texto.iter().collect();
        if texto == consulta {
            quality += WHOLE_NAME - WHOLE_WORD;
        } else if tokens.len() > 1 && texto.contains(consulta) {
            quality += 0.25;
        }
    }
    Some(CasamentoCampos { quality, whole_words: !nao_inteira, strong: forte, primary_ranges: juntar_faixas(&faixas) })
}

// ---------------------------------------------------------------------------------------------
// Mensagens

const MESSAGE_TOKEN_MIN_LENGTH: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageSearchTokens {
    pub long: Vec<String>,
    pub short: Vec<String>,
    pub words: Vec<String>,
}

/// `messageSearchTokens`: tokens longos precisam casar; curtos só estreitam.
pub fn message_search_tokens(query: &str) -> MessageSearchTokens {
    let limpo = query.trim_start().trim_start_matches(ASPAS).trim_end().trim_end_matches(ASPAS).replace(['\u{2018}', '\u{2019}'], "'").to_lowercase();
    let tokens: Vec<String> = limpo.split_whitespace().map(str::to_string).collect();
    let buscavel = |t: &String| {
        let n = t.chars().count();
        n >= MESSAGE_TOKEN_MIN_LENGTH || (n == 2 && tem_palavra_cjk(t))
    };
    MessageSearchTokens {
        long: tokens.iter().filter(|t| buscavel(t)).cloned().collect(),
        short: tokens.iter().filter(|t| !buscavel(t)).cloned().collect(),
        words: tokens,
    }
}

/// `messagePhrase`: onde as palavras aparecem lado a lado, inteiras, com qualquer espaço entre elas.
/// `None` para uma palavra só (o T3 devolve a RegExp; aqui devolve a posição no texto).
pub fn message_phrase_at(query: &str, text: &str) -> Option<usize> {
    let words: Vec<Vec<char>> = message_search_tokens(query).words.iter().map(|w| w.chars().collect()).collect();
    if words.len() < 2 {
        return None;
    }
    let texto: Vec<char> = text.chars().map(minuscula).collect();
    frase_em(&texto, &words)
}

fn minuscula(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(b), None) => b,
        _ => c,
    }
}

fn frase_em(texto: &[char], words: &[Vec<char>]) -> Option<usize> {
    let n = texto.len();
    'inicio: for i in 0..n {
        if i > 0 && alnum(texto[i - 1]) {
            continue;
        }
        let mut at = i;
        for (k, w) in words.iter().enumerate() {
            if k > 0 {
                let antes = at;
                while at < n && texto[at].is_whitespace() {
                    at += 1;
                }
                if at == antes {
                    continue 'inicio;
                }
            }
            if !texto[at..].starts_with(w) {
                continue 'inicio;
            }
            at += w.len();
        }
        if at < n && alnum(texto[at]) {
            continue;
        }
        return Some(i);
    }
    None
}

const MESSAGE_PHRASE_BONUS: f64 = 0.25;
const MESSAGE_NEAR_BONUS: f64 = 0.1;
const MESSAGE_NEAR_SPAN: usize = 60;
const MESSAGE_WORD_START_LENGTH: usize = 4;
pub const MESSAGE_PREFIX: f64 = 0.8;

fn comeca_palavra_em(texto: &[char], i: usize) -> bool {
    let c = texto[i];
    if !alnum(c) && !simbolo(c) {
        return true;
    }
    let at = |k: isize| if k < 0 { None } else { texto.get(k as usize).copied() };
    let ii = i as isize;
    inicio_de_palavra(at(ii - 2), at(ii - 1), c, at(ii + 1))
}

fn termina_palavra_em(texto: &[char], fim: usize) -> bool {
    fim >= texto.len() || !alnum(texto[fim]) || comeca_palavra_em(texto, fim)
}

fn id_hex(s: &[char]) -> bool {
    s.len() >= 7 && s.iter().all(|c| c.is_ascii_hexdigit()) && s.iter().any(|c| c.is_ascii_digit())
}

fn achar_token_mensagem(texto: &[char], dobrado: &[char], token: &[char], so_primeiro: bool) -> Option<(Vec<usize>, f64)> {
    let mut quality = 0.0;
    let mut at: Vec<usize> = Vec::new();
    let (mut run_ini, mut run_fim, mut run_hex) = (0usize, 0usize, false);
    let mut tem_run = false;
    let mut idx = achar(dobrado, token, 0);
    while let Some(i) = idx {
        idx = achar(dobrado, token, i + 1);
        if !tem_run || i + token.len() > run_fim {
            let mut s = i;
            while s > 0 && alnum(texto[s - 1]) {
                s -= 1;
            }
            let mut e = i + token.len();
            while e < texto.len() && alnum(texto[e]) {
                e += 1;
            }
            run_ini = s;
            run_fim = e;
            run_hex = id_hex(&texto[s..e]);
            tem_run = true;
        }
        if run_hex && run_ini < i {
            continue;
        }
        let achado = if !comeca_palavra_em(texto, i) {
            MID_WORD
        } else if termina_palavra_em(texto, i + token.len()) {
            1.0
        } else {
            MESSAGE_PREFIX
        };
        if achado > quality {
            quality = achado;
            at = vec![i];
            if so_primeiro && quality == 1.0 {
                return Some((at, quality));
            }
        } else if !so_primeiro && achado == quality {
            at.push(i);
        }
    }
    (!at.is_empty()).then_some((at, quality))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MessageMatch {
    pub quality: f64,
    /// Onde o trecho deve começar para mostrar o casamento (índice de caractere).
    pub offset: usize,
}

fn sem_marcas(s: &str) -> Vec<char> {
    s.chars().filter(|c| !marca(*c)).map(dobrar).collect()
}

/// `messageMatcher`: nota de mensagens como a dos títulos; `None` quando falta um token ou um curto
/// não começa palavra ("fts" em "drafts"). Ignora caixa e acento.
pub fn message_matcher(query: &str) -> impl Fn(&str) -> Option<MessageMatch> {
    let MessageSearchTokens { long, short, words } = message_search_tokens(query);
    struct Tk {
        token: Vec<char>,
        dobrado: Vec<char>,
        nao_ascii: bool,
        comeca: bool,
        nota: bool,
    }
    let tokens: Vec<Tk> = long
        .iter()
        .chain(short.iter())
        .map(|t| Tk {
            token: t.chars().collect(),
            dobrado: sem_marcas(t),
            nao_ascii: !t.is_ascii(),
            comeca: t.chars().count() < MESSAGE_WORD_START_LENGTH,
            nota: long.contains(t),
        })
        .collect();
    let palavras: Vec<Vec<char>> = words.iter().map(|w| w.chars().collect()).collect();
    let palavras_dobradas: Vec<Vec<char>> = words.iter().map(|w| sem_marcas(w)).collect();
    let consulta_nao_ascii = !query.is_ascii();
    let longos = long.len();
    move |text: &str| {
        let chars: Vec<char> = text.chars().collect();
        let plain: Vec<char> = chars.iter().map(|c| minuscula(*c)).collect();
        let dobrado = dobrar_texto(&chars);
        let texto_nao_ascii = !text.is_ascii();
        let mut quality: f64 = 1.0;
        let mut posicoes: Vec<Vec<usize>> = Vec::new();
        for tk in &tokens {
            let mut achado = achar_token_mensagem(&chars, &plain, &tk.token, tokens.len() == 1);
            if achado.as_ref().map(|a| a.1) != Some(1.0) && !tk.dobrado.is_empty() && (tk.nao_ascii || texto_nao_ascii) {
                achado = achar_token_mensagem(&chars, &dobrado, &tk.dobrado, tokens.len() == 1);
            }
            let (at, q) = achado?;
            if q == MID_WORD && tk.comeca {
                return None;
            }
            if tk.nota {
                quality = quality.min(q);
            }
            posicoes.push(at);
        }
        let reto = |v: &[char]| v.iter().map(|c| if *c == '\u{2018}' || *c == '\u{2019}' { '\'' } else { *c }).collect::<Vec<char>>();
        let junto = if palavras.len() > 1 {
            frase_em(&reto(&plain), &palavras).or_else(|| if consulta_nao_ascii || texto_nao_ascii { frase_em(&reto(&dobrado), &palavras_dobradas) } else { None })
        } else {
            None
        };
        if let Some(offset) = junto {
            return Some(MessageMatch { quality: quality + MESSAGE_PHRASE_BONUS, offset });
        }
        let (start, len) = menor_trecho(&posicoes);
        Some(MessageMatch { quality: if longos > 1 && len <= MESSAGE_NEAR_SPAN { quality + MESSAGE_NEAR_BONUS } else { quality }, offset: start })
    }
}

fn menor_trecho(lugares: &[Vec<usize>]) -> (usize, usize) {
    let mut hits: Vec<(usize, usize)> = lugares.iter().enumerate().flat_map(|(w, at)| at.iter().map(move |i| (*i, w))).collect();
    hits.sort_by_key(|h| h.0);
    let mut contagem = vec![0usize; lugares.len()];
    let mut cobertos = 0;
    let mut best = (hits.first().map(|h| h.0).unwrap_or(0), usize::MAX);
    let mut esq = 0;
    for &(idx, w) in &hits {
        contagem[w] += 1;
        if contagem[w] == 1 {
            cobertos += 1;
        }
        while cobertos == lugares.len() {
            let (pi, pw) = hits[esq];
            if idx - pi < best.1 {
                best = (pi, idx - pi);
            }
            contagem[pw] -= 1;
            if contagem[pw] == 0 {
                cobertos -= 1;
            }
            esq += 1;
        }
    }
    best
}

/// `findSearchTokenRanges`: faixas do texto com um token longo da busca, para realçar trechos.
pub fn find_search_token_ranges(text: &str, query: &str) -> Vec<SearchRange> {
    let mut tokens: Vec<(Vec<char>, bool)> = Vec::new();
    for t in message_search_tokens(query).long {
        let f: Vec<char> = fold_search_query(&t).chars().collect();
        if !f.is_empty() && !tokens.iter().any(|(x, _)| *x == f) {
            tokens.push((f, t.chars().count() < MESSAGE_WORD_START_LENGTH));
        }
    }
    if tokens.is_empty() {
        return Vec::new();
    }
    let campo = preparar(text);
    let mut faixas = Vec::new();
    for (token, precisa_inicio) in tokens {
        let propria = !alnum(token[0]) && !simbolo(token[0]);
        let mut idx = achar(&campo.texto, &token, 0);
        while let Some(i) = idx {
            if precisa_inicio && !propria && !campo.inicios[i] {
                idx = achar(&campo.texto, &token, i + 1);
                continue;
            }
            faixas.push(r(i, i + token.len()));
            idx = achar(&campo.texto, &token, i + token.len());
        }
    }
    juntar_faixas(&faixas)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchTextPart {
    pub text: String,
    pub highlighted: bool,
    pub start: usize,
}

/// `splitSearchText`: o texto cortado em partes simples e realçadas.
pub fn split_search_text(text: &str, ranges: &[SearchRange]) -> Vec<SearchTextPart> {
    let chars: Vec<char> = text.chars().collect();
    let fatia = |a: usize, b: usize| chars[a.min(chars.len())..b.min(chars.len())].iter().collect::<String>();
    let mut partes = Vec::new();
    let mut cursor = 0;
    for f in ranges {
        if f.start > cursor {
            partes.push(SearchTextPart { text: fatia(cursor, f.start), highlighted: false, start: cursor });
        }
        partes.push(SearchTextPart { text: fatia(f.start, f.end), highlighted: true, start: f.start });
        cursor = f.end;
    }
    if cursor < chars.len() || partes.is_empty() {
        partes.push(SearchTextPart { text: fatia(cursor, chars.len()), highlighted: false, start: cursor });
    }
    partes
}

// ---------------------------------------------------------------------------------------------
// Conversas

const DAY_MS: i64 = 86_400_000;
pub const SEARCH_RECENCY_HALF_LIFE_MS: i64 = 14 * DAY_MS;
pub const THREAD_OPEN_DEDUPE_MS: i64 = 10 * 60 * 1000;
const THREAD_SEARCH_PICK_LIMIT: usize = 3;
const THREAD_SEARCH_PICK_MAX_LENGTH: usize = 32;
const PICK_WINDOW_MS: i64 = 21 * DAY_MS;

/// `pickedQuery`: a busca como é guardada e comparada (dobrada e cortada em 32).
pub fn picked_query(query: &str) -> String {
    // Corta em 32 unidades UTF-16, como o T3, sem partir um emoji ao meio.
    let mut unidades = 0;
    let cut: String = fold_search_query(query)
        .chars()
        .take_while(|c| {
            unidades += c.len_utf16();
            unidades <= THREAD_SEARCH_PICK_MAX_LENGTH
        })
        .collect();
    cut.trim().to_string()
}

fn decay(idade_ms: i64) -> f64 {
    2f64.powf(-(idade_ms.max(0) as f64) / SEARCH_RECENCY_HALF_LIFE_MS as f64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThreadPick {
    pub query: String,
    pub at: i64,
}

/// `OrchestrationV2ThreadOpens`: histórico de aberturas.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadOpenStats {
    pub opened_at: i64,
    pub score: f64,
    pub picks: Vec<ThreadPick>,
}

/// `recordThreadOpen`.
pub fn record_thread_open(previous: Option<&ThreadOpenStats>, at: i64, query: Option<&str>) -> ThreadOpenStats {
    let pick = picked_query(query.unwrap_or(""));
    let anteriores: Vec<ThreadPick> = previous.map(|p| p.picks.iter().filter(|e| at - e.at <= PICK_WINDOW_MS).cloned().collect()).unwrap_or_default();
    let picks = if pick.is_empty() {
        anteriores
    } else {
        let mut v = vec![ThreadPick { query: pick.clone(), at }];
        v.extend(anteriores.into_iter().filter(|e| e.query != pick));
        v.truncate(THREAD_SEARCH_PICK_LIMIT);
        v
    };
    if let Some(p) = previous {
        if at - p.opened_at < THREAD_OPEN_DEDUPE_MS {
            return ThreadOpenStats { picks, ..p.clone() };
        }
    }
    let score = previous.map(|p| p.score * decay(at - p.opened_at) + 1.0).unwrap_or(1.0);
    ThreadOpenStats { opened_at: at, score, picks }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PullRequestSubject {
    pub number: u64,
    pub title: Option<String>,
    pub references: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThreadSearchSubject {
    pub id: Option<String>,
    pub title: String,
    pub branch: Option<String>,
    pub project_title: Option<String>,
    pub environment_label: Option<String>,
    pub pull_requests: Vec<PullRequestSubject>,
    pub activity_at: Option<i64>,
    pub opens: Option<ThreadOpenStats>,
}

const USE_BOOST_LIMIT: f64 = 2.5;

fn impulso_de_uso(t: &ThreadSearchSubject, now: i64) -> f64 {
    let recencia = t.activity_at.map(|a| decay(now - a)).unwrap_or(0.0);
    let aberturas = t.opens.as_ref().map(|o| o.score * decay(now - o.opened_at)).unwrap_or(0.0);
    USE_BOOST_LIMIT.min(1.0 + recencia + 0.5 * (1.0 + aberturas).log2())
}

const REFERENCE_PREFIX_MIN: usize = 8;

fn nao_cortado(texto: &[char], fim: usize) -> bool {
    !texto.get(fim).is_some_and(|c| c.is_numeric())
}

fn casar_referencia(consulta: &str, t: &ThreadSearchSubject) -> Option<CasamentoCampos> {
    let q: Vec<char> = consulta.chars().collect();
    if q.len() < REFERENCE_PREFIX_MIN {
        return None;
    }
    let em_qualquer_lugar = q.iter().any(|c| c.is_numeric());
    let casa = |referencia: &str| {
        let f: Vec<char> = referencia.to_lowercase().chars().collect();
        let at = achar(&f, &q, 0);
        if em_qualquer_lugar {
            at.is_some_and(|a| nao_cortado(&f, a + q.len())) || (q.starts_with(&f) && nao_cortado(&q, f.len()))
        } else {
            at == Some(0)
        }
    };
    let ok = t.id.as_deref().is_some_and(casa) || t.pull_requests.iter().any(|p| p.references.iter().any(|x| casa(x)));
    ok.then_some(CasamentoCampos { quality: 0.6, whole_words: false, strong: true, primary_ranges: Vec::new() })
}

fn pick_ativo<'a>(t: &'a ThreadSearchSubject, consulta: &str, now: i64) -> Option<&'a ThreadPick> {
    let q = picked_query(consulta);
    let prefixo = q.chars().count() >= PICK_PREFIX_MIN_LENGTH;
    let (mut exato, mut ultimo): (Option<&ThreadPick>, Option<&ThreadPick>) = (None, None);
    for p in t.opens.iter().flat_map(|o| o.picks.iter()) {
        if now - p.at > PICK_WINDOW_MS {
            continue;
        }
        if p.query == q && exato.is_none_or(|e| p.at > e.at) {
            exato = Some(p);
        }
        let casa = p.query == q || (prefixo && p.query.starts_with(&q));
        if casa && ultimo.is_none_or(|u| p.at > u.at) {
            ultimo = Some(p);
        }
    }
    exato.or(ultimo)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchMatchHintField {
    PullRequest,
    Branch,
    Project,
    Environment,
    Reference,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchMatchHint {
    pub field: SearchMatchHintField,
    pub label: String,
    pub text: String,
    pub ranges: Vec<SearchRange>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThreadSearchMatch {
    pub score: f64,
    pub quality: f64,
    pub whole_words: bool,
    pub strong: bool,
    pub ranges: Vec<SearchRange>,
    /// Por que casou quando o título não mostra (o T3 calcula sob demanda em `explain`).
    pub explain: Option<SearchMatchHint>,
    pub picked_at: Option<i64>,
    pub picked_exactly: bool,
    pub group_quality: f64,
}

/// Tira o prefixo de worktree do app ("t3/", "t3code/", "t3-<8 hex>") do começo do ramo.
fn ramo_buscavel(branch: Option<&str>) -> Option<String> {
    let b = branch.filter(|b| !b.is_empty())?;
    Some(tirar_prefixo_worktree(b))
}

fn tirar_prefixo_worktree(b: &str) -> String {
    for p in [format!("{WORKTREE_BRANCH_PREFIX}/"), "t3code/".to_string()] {
        if let Some(resto) = b.strip_prefix(&p) {
            if resto.chars().next().is_some_and(|c| !c.is_whitespace()) {
                return resto.to_string();
            }
        }
    }
    if let Some(resto) = b.strip_prefix(&format!("{WORKTREE_BRANCH_PREFIX}-")) {
        if resto.len() == 8 && resto.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
            return resto.to_string();
        }
    }
    b.to_string()
}

fn dica(consulta: &str, t: &ThreadSearchSubject, typos: bool) -> Option<SearchMatchHint> {
    let mut candidatos: Vec<(SearchMatchHintField, &str, Option<String>)> = t
        .pull_requests
        .iter()
        .map(|p| (SearchMatchHintField::PullRequest, "PR", Some(format!("#{}{}", p.number, p.title.as_deref().filter(|x| !x.is_empty()).map(|x| format!(" {x}")).unwrap_or_default()))))
        .collect();
    candidatos.push((SearchMatchHintField::Branch, "Branch", ramo_buscavel(t.branch.as_deref())));
    candidatos.push((SearchMatchHintField::Project, "Project", t.project_title.clone()));
    candidatos.push((SearchMatchHintField::Environment, "Environment", t.environment_label.clone()));
    let contem = |texto: &str, q: &str| casar_campos(q, &[campo(texto, 1.0)], typos).map(|m| m.primary_ranges);
    let dica_para = |q: &str| {
        for (field, label, text) in &candidatos {
            if let Some(text) = text.as_deref().filter(|x| !x.is_empty()) {
                if let Some(ranges) = contem(text, q) {
                    return Some(SearchMatchHint { field: *field, label: (*label).to_string(), text: text.to_string(), ranges });
                }
            }
        }
        None
    };
    if let Some(d) = dica_para(consulta) {
        return Some(d);
    }
    let contextos: Vec<&str> = [t.project_title.as_deref(), t.environment_label.as_deref()].into_iter().flatten().filter(|x| !x.is_empty()).collect();
    let resto: Vec<&str> = consulta.split(' ').filter(|tk| !contextos.iter().any(|c| contem(c, tk).is_some())).collect();
    let resto = resto.join(" ");
    if !resto.is_empty() && resto != consulta {
        dica_para(&resto)
    } else {
        None
    }
}

fn campos_da_conversa(t: &ThreadSearchSubject) -> Vec<CampoPesado> {
    let mut v = vec![CampoPesado { meio: true, ..campo(&t.title, 1.0) }];
    for p in &t.pull_requests {
        v.push(campo(&format!("#{}", p.number), 1.0));
        if let Some(title) = p.title.as_deref().filter(|x| !x.is_empty()) {
            v.push(campo(title, 0.5));
        }
    }
    if let Some(b) = ramo_buscavel(t.branch.as_deref()) {
        v.push(campo(&b, 0.6));
    }
    if let Some(p) = t.project_title.as_deref().filter(|x| !x.is_empty()) {
        v.push(CampoPesado { contexto: true, ..campo(p, 0.25) });
    }
    if let Some(e) = t.environment_label.as_deref().filter(|x| !x.is_empty()) {
        v.push(CampoPesado { contexto: true, ..campo(e, 0.25) });
    }
    v
}

/// Tira "pr", "pull request", "#" e os prefixos de worktree da busca, para casar com os campos.
fn consulta_dos_campos(q: &str) -> String {
    let mut s = q.to_string();
    for p in ["pull request", "pull", "pr"] {
        if let Some(resto) = s.strip_prefix(p) {
            let t = resto.trim_start();
            let t2 = t.strip_prefix('#').unwrap_or(t);
            if t2.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                s = t.to_string();
                break;
            }
        }
    }
    if let Some(resto) = s.strip_prefix('#') {
        s = resto.trim_start().to_string();
    }
    s = tirar_prefixo_worktree(&s);
    // "t3-<hex>" em qualquer lugar, enquanto o hex ainda é digitado.
    let palavras: Vec<String> = s
        .split(' ')
        .map(|w| {
            let pre = format!("{WORKTREE_BRANCH_PREFIX}-");
            match w.strip_prefix(&pre) {
                Some(h) if (1..=8).contains(&h.len()) && h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) => h.to_string(),
                _ => w.to_string(),
            }
        })
        .collect();
    palavras.join(" ")
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ThreadSearchOptions {
    pub typos: bool,
    /// `picks: false` desliga as escolhas (filtro da barra lateral, busca do agente).
    pub no_picks: bool,
}

/// `scoreThreadSearch`: nota de uma conversa para a busca dobrada, ou `None`.
pub fn score_thread_search(consulta: &str, t: &ThreadSearchSubject, now: i64, opcoes: ThreadSearchOptions) -> Option<ThreadSearchMatch> {
    let campos = campos_da_conversa(t);
    let q_campos = consulta_dos_campos(consulta);
    let por_campos = casar_campos(&q_campos, &campos, opcoes.typos);
    let por_referencia = if por_campos.is_none() { casar_referencia(consulta, t) } else { None };
    let m = por_campos.or(por_referencia.clone())?;
    let titulo_mostra = !m.primary_ranges.is_empty();
    let checar = !titulo_mostra && por_referencia.is_none() && q_campos.contains(' ');
    let checada = if checar { dica(&q_campos, t, opcoes.typos) } else { None };
    if checar && checada.is_none() {
        return None;
    }
    let explain = if titulo_mostra {
        None
    } else if por_referencia.is_some() {
        Some(SearchMatchHint { field: SearchMatchHintField::Reference, label: "ID or link".into(), text: consulta.to_string(), ranges: Vec::new() })
    } else {
        checada.or_else(|| dica(&q_campos, t, opcoes.typos))
    };
    let pick = if opcoes.no_picks { None } else { pick_ativo(t, consulta, now) };
    Some(ThreadSearchMatch {
        score: m.quality * impulso_de_uso(t, now),
        quality: m.quality,
        whole_words: m.whole_words,
        group_quality: m.quality.min(WHOLE_NAME - 0.01),
        strong: m.strong,
        ranges: m.primary_ranges,
        explain,
        picked_at: pick.map(|p| p.at),
        picked_exactly: pick.is_some_and(|p| p.query == picked_query(consulta)),
    })
}

/// `threadRecentUse`: a última mensagem ou a última abertura.
pub fn thread_recent_use(t: &ThreadSearchSubject) -> i64 {
    t.activity_at.unwrap_or(0).max(t.opens.as_ref().map(|o| o.opened_at).unwrap_or(0))
}

fn peso_mensagens(hits: u64) -> f64 {
    1.0 + (1.0 + hits as f64).log2()
}

/// Um casamento de mensagem para `rank_message_matches`.
pub trait MensagemCasada {
    fn quality(&self) -> Option<f64>;
    fn hits(&self) -> Option<u64>;
    fn message_created_at(&self) -> Option<&str>;
}

/// `rankMessageMatches`.
pub fn rank_message_matches<'a, T: MensagemCasada + Clone>(
    matches: &[T],
    subject_of: impl Fn(&T) -> Option<&'a ThreadSearchSubject>,
    consulta: &str,
    now: i64,
    no_picks: bool,
    without_title_matches: bool,
) -> Vec<T> {
    let mut v: Vec<(T, f64, i64, f64)> = matches
        .iter()
        .filter_map(|m| {
            let s = subject_of(m)?;
            if without_title_matches && score_thread_search(consulta, s, now, ThreadSearchOptions { typos: false, no_picks: true }).is_some() {
                return None;
            }
            let q = m.quality().unwrap_or(1.0);
            let pick = if no_picks { 0 } else { pick_ativo(s, consulta, now).map(|p| p.at).unwrap_or(0) };
            Some((m.clone(), q, pick, peso_mensagens(m.hits().unwrap_or(1)) * impulso_de_uso(s, now)))
        })
        .collect();
    v.sort_by(|a, b| {
        let pa = (a.1 >= MESSAGE_PREFIX) as i32;
        let pb = (b.1 >= MESSAGE_PREFIX) as i32;
        pb.cmp(&pa)
            .then(b.2.cmp(&a.2))
            .then(b.1.total_cmp(&a.1))
            .then(b.3.total_cmp(&a.3))
            .then(b.0.message_created_at().unwrap_or("").cmp(a.0.message_created_at().unwrap_or("")))
    });
    v.into_iter().map(|x| x.0).collect()
}

pub const PALETTE_THREAD_LIMIT: usize = 20;
pub const PALETTE_MESSAGE_LIMIT: usize = 10;
pub const PALETTE_SECONDARY_LIMIT: usize = 3;

fn classe(q: f64) -> i32 {
    if q >= WHOLE_NAME {
        3
    } else if q >= 0.7 {
        2
    } else if q >= 0.4 {
        1
    } else {
        0
    }
}

/// O que `rank_search_groups` lê de um casamento.
pub trait Casamento {
    fn score(&self) -> f64;
    fn quality(&self) -> f64;
    fn strong(&self) -> bool;
    fn picked_at(&self) -> Option<i64> {
        None
    }
    fn picked_exactly(&self) -> bool {
        false
    }
    fn group_quality(&self) -> Option<f64> {
        None
    }
    fn whole_words(&self) -> Option<bool> {
        None
    }
}

impl Casamento for ThreadSearchMatch {
    fn score(&self) -> f64 {
        self.score
    }
    fn quality(&self) -> f64 {
        self.quality
    }
    fn strong(&self) -> bool {
        self.strong
    }
    fn picked_at(&self) -> Option<i64> {
        self.picked_at
    }
    fn picked_exactly(&self) -> bool {
        self.picked_exactly
    }
    fn group_quality(&self) -> Option<f64> {
        Some(self.group_quality)
    }
    fn whole_words(&self) -> Option<bool> {
        Some(self.whole_words)
    }
}

impl Casamento for SearchTermsMatch {
    fn score(&self) -> f64 {
        self.score
    }
    fn quality(&self) -> f64 {
        self.quality
    }
    fn strong(&self) -> bool {
        self.strong
    }
    fn group_quality(&self) -> Option<f64> {
        self.group_quality
    }
}

/// `rankSearchGroups`: grupos por classe de casamento; erros de digitação só sem casamento forte.
pub fn rank_search_groups<G: Clone, T: Clone, M: Casamento + Clone>(groups: &[(G, Vec<T>)], score: impl Fn(&T, bool, &G) -> Option<M>) -> Vec<(G, Vec<(T, M)>)> {
    let ranquear = |typos: bool| -> Vec<(G, Vec<(T, M)>)> {
        groups.iter().map(|(g, itens)| (g.clone(), itens.iter().filter_map(|i| score(i, typos, g).map(|m| (i.clone(), m))).collect())).collect()
    };
    let mut ranked = ranquear(false);
    if !ranked.iter().any(|(_, v)| v.iter().any(|(_, m)| m.strong())) {
        ranked = ranquear(true);
    }
    let palavra = |m: &M| classe(m.quality()).min(2);
    let pick_exato = |m: &M| if m.picked_exactly() { m.picked_at().unwrap_or(0) } else { 0 };
    let inteira = |m: &M| m.whole_words().unwrap_or(m.quality() >= WHOLE_WORD) as i32;
    let mut out: Vec<(G, Vec<(T, M)>, i32, usize)> = ranked
        .into_iter()
        .enumerate()
        .filter(|(_, (_, v))| !v.is_empty())
        .map(|(ordem, (g, mut v))| {
            v.sort_by(|(_, a), (_, b)| {
                palavra(b)
                    .cmp(&palavra(a))
                    .then(pick_exato(b).cmp(&pick_exato(a)))
                    .then(classe(b.quality()).cmp(&classe(a.quality())))
                    .then(b.picked_at().unwrap_or(0).cmp(&a.picked_at().unwrap_or(0)))
                    .then(inteira(b).cmp(&inteira(a)))
                    .then(b.score().total_cmp(&a.score()))
            });
            let melhor = v.iter().map(|(_, m)| classe(m.group_quality().unwrap_or(m.quality()))).max().unwrap_or(0);
            (g, v, melhor, ordem)
        })
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then(a.3.cmp(&b.3)));
    out.into_iter().map(|(g, v, ..)| (g, v)).collect()
}

/// `rankSearchItems`: `rank_search_groups` para uma lista só.
pub fn rank_search_items<T: Clone, M: Casamento + Clone>(itens: &[T], score: impl Fn(&T, bool) -> Option<M>) -> Vec<(T, M)> {
    rank_search_groups(&[((), itens.to_vec())], |i, typos, _| score(i, typos)).into_iter().next().map(|(_, v)| v).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchTermsMatch {
    pub score: f64,
    pub quality: f64,
    pub group_quality: Option<f64>,
    pub strong: bool,
    pub ranges: Vec<SearchRange>,
}

const KEYWORD_QUALITY: f64 = 0.65;
const KEYWORD_QUERY_MIN_LENGTH: usize = 4;

/// `scoreSearchTerms`: nome primeiro, palavras-chave valem menos; busca curta só casa palavra-chave inteira.
pub fn score_search_terms(consulta: &str, terms: &[&str], typos: bool) -> Option<SearchTermsMatch> {
    let significativa: Vec<&str> = consulta.split(' ').filter(|t| !enchimento(t)).collect();
    let significativa = significativa.join(" ");
    let base = if significativa.is_empty() { consulta } else { significativa.as_str() };
    let curta = base.chars().count() < KEYWORD_QUERY_MIN_LENGTH;
    let campos: Vec<CampoPesado> = terms
        .iter()
        .enumerate()
        .map(|(i, v)| if i == 0 { campo(v, 1.0) } else { CampoPesado { palavras_inteiras: curta, palavra_chave: true, ..campo(v, if curta { 0.8 } else { 0.6 }) } })
        .collect();
    let m = casar_campos(consulta, &campos, typos)?;
    Some(SearchTermsMatch {
        score: m.quality,
        quality: m.quality,
        group_quality: if m.primary_ranges.is_empty() { Some(m.quality.min(KEYWORD_QUALITY)) } else { None },
        strong: m.strong,
        ranges: m.primary_ranges,
    })
}
