//! Markdown das respostas dos agentes, em blocos e trechos prontos para desenhar: títulos, parágrafos, listas
//! (aninhadas e de tarefas), código cercado, citações, tabelas e linhas; negrito, itálico, código, links e riscado.
//! Feito para o streaming: uma cerca de código ainda aberta vira bloco de código (`closed: false`) e um `**` sem par
//! deixa o resto em negrito, sem mostrar os asteriscos enquanto o texto chega.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `apps/web/src/components/ChatMarkdown.tsx` e `apps/web/src/components/chat/MarkdownCodeBlock.logic.ts` (o que a
//!   conversa mostra: GFM com tabelas, tarefas, riscado e links automáticos; linguagem do bloco de código);
//! - `apps/web/src/markdown-incremental.ts` (cerca de código ainda aberta durante o streaming);
//! - `apps/web/src/markdownListIndentation.test.tsx` e `packages/shared` `markdownListIndentation` (item de lista com
//!   recuo exagerado continua texto da lista, não vira código).
//! O t3code usa `react-markdown`/`remark-gfm`; este leitor foi escrito do zero e cobre o subconjunto acima.
//! O bloco por recuo de 4 espaços está em `polimento::codigo_por_recuo` (não há HTML cru).

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Bold(Vec<Inline>),
    Italic(Vec<Inline>),
    Strike(Vec<Inline>),
    Code(String),
    Math { tex: String, display: bool },
    /// Também imagens (`![alt](url)`, com o alt como texto) e endereços soltos (`https://…`).
    Link { text: String, url: String },
    LineBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    /// `Some` em listas de tarefas (`- [x]`).
    pub checked: Option<bool>,
    /// O conteúdo do item; uma lista aninhada aparece aqui como `Block::List`.
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading { level: u8, text: Vec<Inline> },
    Paragraph(Vec<Inline>),
    List { ordered: bool, start: u64, items: Vec<ListItem> },
    /// `closed: false` enquanto a cerca ainda não fechou (streaming).
    CodeBlock { lang: String, code: String, closed: bool },
    Math(String),
    Quote(Vec<Block>),
    Table { header: Vec<Vec<Inline>>, align: Vec<Align>, rows: Vec<Vec<Vec<Inline>>> },
    Rule,
    /// `<details><summary>..</summary>..</details>`: recolhível, fechado por padrão.
    Details { summary: String, open: bool, body: Vec<Block> },
    /// `![alt](url)` sozinho em um parágrafo.
    Image { alt: String, url: String },
}

/// Lê o texto inteiro em blocos.
pub fn parse(text: &str) -> Vec<Block> {
    let text = super::markdown_notas::aplicar(text);
    let lines: Vec<String> = text
        .split('\n')
        .map(|l| {
            let l = l.strip_suffix('\r').unwrap_or(l);
            // tab no começo da linha conta como 4 espaços
            let tabs = l.len() - l.trim_start_matches('\t').len();
            format!("{}{}", "    ".repeat(tabs), &l[tabs..])
        })
        .collect();
    parse_lines(&lines)
}

mod links;
pub use links::*;

type Chave = (u64, usize);

#[derive(Default)]
struct Cache {
    /// Textos inteiros já lidos: (blocos, último uso).
    inteiros: std::collections::HashMap<Chave, (std::sync::Arc<Vec<Block>>, u64)>,
    /// Trechos fechados (até o corte seguinte) já lidos: no streaming só o último trecho muda.
    trechos: std::collections::HashMap<Chave, (std::sync::Arc<Vec<Block>>, u64)>,
    relido: u64,
    trechos_lidos: u64,
    uso: u64,
}

thread_local! {
    static PARSED: std::cell::RefCell<Cache> = Default::default();
}

/// Quantas entradas cada cache guarda antes de soltar as menos usadas (cada resposta na tela é uma entrada).
const CACHE_MAX: usize = 512;

fn chave_de(text: &str) -> Chave {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    (hasher.finish(), text.len())
}

/// Tira as entradas menos usadas (um oitavo do cache) em vez de apagar tudo: as respostas na tela continuam prontas.
fn soltar_as_menos_usadas(mapa: &mut std::collections::HashMap<Chave, (std::sync::Arc<Vec<Block>>, u64)>) {
    if mapa.len() < CACHE_MAX {
        return;
    }
    let mut usos: Vec<u64> = mapa.values().map(|(_, uso)| *uso).collect();
    usos.sort_unstable();
    let corte = usos[(CACHE_MAX / 8).min(usos.len() - 1)];
    mapa.retain(|_, (_, uso)| *uso > corte);
}

/// Onde o texto pode ser partido sem mudar o resultado: depois de uma linha em branco (fora de cerca de código), antes
/// de um título `#` ou de uma cerca ``` na coluna 0. Um título ou uma cerca na coluna 0 sempre começa um bloco novo, e
/// fecha a lista, a citação e o parágrafo de antes. Com notas de rodapé, links por referência, `<details>` ou fórmulas
/// em bloco o significado de um trecho depende do resto: aí não há cortes e o texto é lido inteiro.
fn cortes_seguros(text: &str) -> Vec<usize> {
    if text.contains("[^") || text.contains("]:") || text.contains("<details") || text.contains("$$") {
        return Vec::new();
    }
    let mut cortes = Vec::new();
    let (mut na_cerca, mut em_branco, mut pos) = (false, false, 0usize);
    for linha in text.split_inclusive('\n') {
        let l = linha.trim_end_matches(['\n', '\r']);
        let cerca = l.starts_with("```") || l.starts_with("~~~");
        let titulo = {
            let hashes = l.len() - l.trim_start_matches('#').len();
            (1..=6).contains(&hashes) && l[hashes..].starts_with(' ')
        };
        if em_branco && pos > 0 && ((cerca && !na_cerca) || (titulo && !na_cerca && !cerca)) {
            cortes.push(pos);
        }
        if cerca {
            na_cerca = !na_cerca;
        }
        em_branco = !na_cerca && !cerca && l.trim().is_empty();
        pos += linha.len();
    }
    cortes
}

/// `parse` com memória: a janela desenha a conversa a cada quadro e só deve reler o markdown quando o texto muda.
/// No streaming o texto cresce a cada pedaço; os trechos já fechados (até o último título ou cerca de código) ficam
/// guardados e só o trecho do fim é lido de novo, em vez de o texto inteiro a cada quadro.
pub fn parse_cached(text: &str) -> std::sync::Arc<Vec<Block>> {
    let key = chave_de(text);
    let achado = PARSED.with(|c| {
        let mut c = c.borrow_mut();
        c.uso += 1;
        let uso = c.uso;
        c.inteiros.get_mut(&key).map(|(b, u)| {
            *u = uso;
            b.clone()
        })
    });
    if let Some(hit) = achado {
        return hit;
    }
    let cortes = cortes_seguros(text);
    let blocks = if cortes.is_empty() {
        PARSED.with(|c| c.borrow_mut().trechos_lidos += 1);
        std::sync::Arc::new(parse(text))
    } else {
        let mut todos: Vec<Block> = Vec::new();
        let mut inicio = 0;
        for fim in cortes.iter().copied().chain(std::iter::once(text.len())) {
            let trecho = &text[inicio..fim];
            let fechado = fim != text.len();
            let k = chave_de(trecho);
            let guardado = if fechado {
                PARSED.with(|c| {
                    let mut c = c.borrow_mut();
                    let uso = c.uso;
                    c.trechos.get_mut(&k).map(|(b, u)| {
                        *u = uso;
                        b.clone()
                    })
                })
            } else {
                None
            };
            let lido = match guardado {
                Some(b) => b,
                None => {
                    let b = std::sync::Arc::new(parse(trecho));
                    PARSED.with(|c| {
                        let mut c = c.borrow_mut();
                        c.trechos_lidos += 1;
                        if fechado {
                            soltar_as_menos_usadas(&mut c.trechos);
                            let uso = c.uso;
                            c.trechos.insert(k, (b.clone(), uso));
                        }
                    });
                    b
                }
            };
            todos.extend(lido.iter().cloned());
            inicio = fim;
        }
        std::sync::Arc::new(todos)
    };
    PARSED.with(|c| {
        let mut c = c.borrow_mut();
        soltar_as_menos_usadas(&mut c.inteiros);
        let uso = c.uso;
        c.inteiros.insert(key, (blocks.clone(), uso));
        c.relido += 1;
    });
    blocks
}

/// Quantas vezes `parse_cached` precisou reler um texto nesta thread (para os testes).
pub fn parse_misses() -> u64 {
    PARSED.with(|c| c.borrow().relido)
}

/// Quantos trechos de texto foram de fato lidos pelo `parse` nesta thread (para os testes do streaming).
pub fn parse_trechos_lidos() -> u64 {
    PARSED.with(|c| c.borrow().trechos_lidos)
}

/// Quantas entradas de texto inteiro o cache guarda agora (para os testes).
pub fn parse_cache_tamanho() -> usize {
    PARSED.with(|c| c.borrow().inteiros.len())
}

/// O texto sem marcação (para copiar, buscar ou medir).
pub fn to_plain(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Math { tex, .. } => out.push_str(&crate::t3::formulas::to_unicode(tex)),
            Inline::Bold(c) | Inline::Italic(c) | Inline::Strike(c) => out.push_str(&to_plain(c)),
            Inline::Link { text, .. } => out.push_str(text),
            Inline::LineBreak => out.push('\n'),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------------
// Blocos
// ---------------------------------------------------------------------------------------------------------------------

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// Cerca de abertura: (caractere, tamanho, linguagem).
fn fence_open(line: &str) -> Option<(char, usize, String)> {
    if indent_of(line) > 3 {
        return None;
    }
    let t = line.trim_start();
    let ch = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|c| *c == ch).count();
    if n < 3 {
        return None;
    }
    let info = t[n..].trim();
    if ch == '`' && info.contains('`') {
        return None;
    }
    // A info inteira fica no bloco (`ts title=notas.ts`). O primeiro token é a linguagem; o resto é título.
    Some((ch, n, info.to_string()))
}

fn fence_close(line: &str, ch: char, n: usize) -> bool {
    let t = line.trim();
    indent_of(line) <= 3 && t.chars().all(|c| c == ch) && t.chars().count() >= n
}

fn heading(line: &str) -> Option<(u8, &str)> {
    if indent_of(line) > 3 {
        return None;
    }
    let t = line.trim_start();
    let level = t.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &t[level..];
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    // `## título ##`: os # do fim são decoração
    let rest = rest.trim();
    let rest = match rest.trim_end_matches('#') {
        r if r.is_empty() || r.ends_with(' ') => r.trim_end(),
        _ => rest,
    };
    Some((level as u8, rest))
}

fn is_rule(line: &str) -> bool {
    if indent_of(line) > 3 {
        return false;
    }
    let t: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(ch) = t.chars().next() else { return false };
    matches!(ch, '-' | '*' | '_') && t.len() >= 3 && t.chars().all(|c| c == ch)
}

struct Marker {
    indent: usize,
    ordered: bool,
    start: u64,
    /// Coluna onde o conteúdo do item começa (linhas seguintes com esse recuo são do item).
    content_col: usize,
    /// O texto da primeira linha do item, sem o marcador.
    rest: String,
}

fn list_marker(line: &str) -> Option<Marker> {
    let indent = indent_of(line);
    let t = &line[indent..];
    let (ordered, start, mlen) = if t.starts_with(['-', '*', '+']) {
        (false, 1, 1)
    } else {
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 || digits > 9 || !t[digits..].starts_with(['.', ')']) {
            return None;
        }
        (true, t[..digits].parse().ok()?, digits + 1)
    };
    let after = &t[mlen..];
    if !after.is_empty() && !after.starts_with(' ') {
        return None;
    }
    let spaces = after.len() - after.trim_start_matches(' ').len();
    // recuo exagerado depois do marcador (mais de 4 espaços): o conteúdo começa logo depois do marcador, e o texto é
    // texto do item, não código (markdownListIndentation do t3code)
    let content_col = if spaces == 0 || spaces > 4 { indent + mlen + 1 } else { indent + mlen + spaces };
    Some(Marker { indent, ordered, start, content_col, rest: after.trim_start().to_string() })
}

fn is_quote(line: &str) -> bool {
    indent_of(line) <= 3 && line.trim_start().starts_with('>')
}

fn split_row(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = if t.ends_with('|') && !t.ends_with("\\|") { &t[..t.len() - 1] } else { t };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut in_code = false;
    let mut math: Option<(char, bool)> = None;
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && chars.get(i + 1).is_some_and(|x| *x == '(' || *x == ')') {
            let next = chars[i + 1];
            if math == Some(('(', false)) && next == ')' {
                math = None;
            } else if math.is_none() && next == '(' {
                math = Some(('(', false));
            }
            cell.push(c);
            cell.push(next);
            i += 2;
            continue;
        }
        if c == '\\' && chars.get(i + 1).is_some_and(|x| *x == '[' || *x == ']') {
            let next = chars[i + 1];
            if math == Some(('[', false)) && next == ']' {
                math = None;
            } else if math.is_none() && next == '[' {
                math = Some(('[', false));
            }
            cell.push(c);
            cell.push(next);
            i += 2;
            continue;
        }
        if c == '$' {
            let double = chars.get(i + 1) == Some(&'$');
            let close = (math == Some(('$', double))) || (math == Some(('$', false)) && !double);
            if close {
                math = None;
            } else if math.is_none() {
                math = Some(('$', double));
            }
            cell.push(c);
            i += 1;
            if double {
                cell.push('$');
                i += 1;
            }
            continue;
        }
        match c {
            '\\' if chars.get(i + 1) == Some(&'|') => {
                cell.push('|');
                i += 2;
            }
            '`' => {
                in_code = !in_code;
                cell.push(c);
                i += 1;
            }
            '|' if !in_code && math.is_none() => {
                cells.push(std::mem::take(&mut cell).trim().to_string());
                i += 1;
            }
            _ => { cell.push(c); i += 1; }
        }
    }
    cells.push(cell.trim().to_string());
    cells
}

fn table_delimiter(line: &str) -> Option<Vec<Align>> {
    if !line.contains('-') {
        return None;
    }
    let cells = split_row(line);
    cells
        .iter()
        .map(|c| {
            let inner = c.trim_start_matches(':').trim_end_matches(':');
            if inner.is_empty() || !inner.chars().all(|ch| ch == '-') {
                return None;
            }
            Some(match (c.starts_with(':'), c.ends_with(':')) {
                (true, true) => Align::Center,
                (true, false) => Align::Left,
                (false, true) => Align::Right,
                _ => Align::None,
            })
        })
        .collect()
}

fn table_start(lines: &[String], i: usize) -> Option<Vec<Align>> {
    let head = lines.get(i)?;
    let align = table_delimiter(lines.get(i + 1)?)?;
    (head.contains('|') && split_row(head).len() == align.len()).then_some(align)
}

/// Começa um bloco que interrompe um parágrafo.
fn starts_block(line: &str) -> bool {
    fence_open(line).is_some() || math_block_open(line).is_some() || heading(line).is_some() || is_rule(line) || is_quote(line) || list_marker(line).is_some() || details_open(line).is_some()
}

fn details_open(line: &str) -> Option<bool> {
    let t = line.trim().to_ascii_lowercase();
    if t.starts_with("<details>") {
        Some(false)
    } else if t.starts_with("<details open>") {
        Some(true)
    } else {
        None
    }
}

/// Lê de `<details>` até o `</details>` correspondente (ou o fim do texto, no streaming).
fn parse_details(lines: &[String], start: usize, open: bool) -> (Block, usize) {
    let first = lines[start].trim();
    let tag_len = if open { "<details open>".len() } else { "<details>".len() };
    let mut inner: Vec<String> = Vec::new();
    let resto = first[tag_len..].trim();
    if !resto.is_empty() {
        inner.push(resto.to_string());
    }
    let mut depth = 1;
    let mut i = start + 1;
    while i < lines.len() {
        let t = lines[i].trim().to_ascii_lowercase();
        if details_open(&lines[i]).is_some() {
            depth += 1;
        }
        if t.ends_with("</details>") {
            depth -= 1;
            if depth == 0 {
                let linha = lines[i].trim();
                let antes = linha[..linha.len() - "</details>".len()].trim();
                if !antes.is_empty() {
                    inner.push(antes.to_string());
                }
                i += 1;
                break;
            }
        }
        inner.push(lines[i].clone());
        i += 1;
    }
    let juntas = inner.join("\n");
    let lower = juntas.to_ascii_lowercase();
    let mut summary = String::new();
    let mut corpo = juntas.clone();
    if let (Some(a), Some(b)) = (lower.find("<summary>"), lower.find("</summary>")) {
        if a < b && lower[..a].trim().is_empty() {
            summary = juntas[a + "<summary>".len()..b].trim().to_string();
            corpo = juntas[b + "</summary>".len()..].to_string();
        }
    }
    if summary.is_empty() {
        summary = "Detalhes".to_string();
    }
    let linhas: Vec<String> = corpo.split('\n').map(str::to_string).collect();
    (Block::Details { summary, open, body: parse_lines(&linhas) }, i)
}

fn math_block_open(line: &str) -> Option<&'static str> {
    match line.trim() {
        "$$" => Some("$$"),
        "\\[" => Some("\\["),
        _ => None,
    }
}

/// `![alt](url)` sozinho no parágrafo (`ChatMarkdownMedia.tsx`): vira imagem em bloco, não link.
fn so_imagem(text: &str) -> Option<(String, String)> {
    let t = text.trim();
    if !t.starts_with("![") || !t.ends_with(')') {
        return None;
    }
    match parse_inline(t).as_slice() {
        [Inline::Link { text, url }] if !url.is_empty() => Some((text.clone(), url.clone())),
        _ => None,
    }
}

fn parse_lines(lines: &[String]) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        if is_blank(line) {
            i += 1;
            continue;
        }
        // ENCAIXE: c-polimento, bloco de código por recuo de 4 espaços.
        if let Some((code, next)) = crate::t3::polimento::codigo_por_recuo::ler(lines, i) {
            blocks.push(Block::CodeBlock { lang: String::new(), code, closed: true });
            i = next;
            continue;
        }
        if let Some((ch, n, lang)) = fence_open(line) {
            let indent = indent_of(line);
            let mut code = Vec::new();
            let mut closed = false;
            i += 1;
            while i < lines.len() {
                if fence_close(&lines[i], ch, n) {
                    closed = true;
                    i += 1;
                    break;
                }
                // o recuo da cerca sai de cada linha do código
                let l = &lines[i];
                code.push(l[indent_of(l).min(indent)..].to_string());
                i += 1;
            }
            if closed && lang.split_whitespace().next().unwrap_or("").eq_ignore_ascii_case("math") {
                blocks.push(Block::Math(code.join("\n")));
            } else {
                blocks.push(Block::CodeBlock { lang, code: code.join("\n"), closed });
            }
            continue;
        }
        if let Some(open) = math_block_open(line) {
            if let Some(close) = lines[i + 1..].iter().position(|candidate| {
                let t = candidate.trim();
                if open == "$$" { t == "$$" } else { t == "\\]" }
            }).map(|offset| i + 1 + offset) {
                blocks.push(Block::Math(lines[i + 1..close].join("\n")));
                i = close + 1;
                continue;
            }
        }
        if let Some(open) = details_open(line) {
            let (block, next) = parse_details(lines, i, open);
            blocks.push(block);
            i = next;
            continue;
        }
        if let Some((level, text)) = heading(line) {
            blocks.push(Block::Heading { level, text: parse_inline(text) });
            i += 1;
            continue;
        }
        // `- - -` e `* * *` são linha, não lista (a linha vence o item de lista)
        if is_rule(line) {
            blocks.push(Block::Rule);
            i += 1;
            continue;
        }
        if is_quote(line) {
            let mut inner = Vec::new();
            while i < lines.len() && !is_blank(&lines[i]) {
                let l = &lines[i];
                if is_quote(l) {
                    let t = l.trim_start()[1..].to_string();
                    inner.push(t.strip_prefix(' ').map(str::to_string).unwrap_or(t));
                } else if starts_block(l) {
                    break;
                } else {
                    inner.push(l.trim_start().to_string()); // continuação preguiçosa do parágrafo citado
                }
                i += 1;
            }
            blocks.push(Block::Quote(parse_lines(&inner)));
            continue;
        }
        if let Some(align) = table_start(lines, i) {
            let header = split_row(line).iter().map(|c| parse_inline(c)).collect();
            let cols = align.len();
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() && !is_blank(&lines[i]) && lines[i].contains('|') && !starts_block(&lines[i]) {
                let mut cells: Vec<Vec<Inline>> = split_row(&lines[i]).iter().map(|c| parse_inline(c)).collect();
                cells.resize(cols, Vec::new());
                rows.push(cells);
                i += 1;
            }
            blocks.push(Block::Table { header, align, rows });
            continue;
        }
        if let Some(first) = list_marker(line) {
            let (block, next) = parse_list(lines, i, first);
            blocks.push(block);
            i = next;
            continue;
        }
        // parágrafo
        let mut text = vec![line.trim_start().to_string()];
        i += 1;
        let mut setext = None;
        while i < lines.len() && !is_blank(&lines[i]) {
            let l = &lines[i];
            let t = l.trim();
            if indent_of(l) <= 3 && !t.is_empty() && t.chars().all(|c| c == '=') {
                setext = Some(1);
                i += 1;
                break;
            }
            if indent_of(l) <= 3 && !t.is_empty() && t.chars().all(|c| c == '-') {
                setext = Some(2);
                i += 1;
                break;
            }
            if starts_block(l) || table_start(lines, i).is_some() {
                break;
            }
            text.push(l.trim_start().to_string());
            i += 1;
        }
        let joined = text.join("\n");
        if setext.is_none()
            && let Some((alt, url)) = so_imagem(&joined)
        {
            blocks.push(Block::Image { alt, url });
            continue;
        }
        let inline = parse_inline(&joined);
        blocks.push(match setext {
            Some(level) => Block::Heading { level, text: inline },
            None => Block::Paragraph(inline),
        });
    }
    blocks
}

fn same_list(a: &Marker, b: &Marker, first_content_col: usize) -> bool {
    a.ordered == b.ordered && b.indent < first_content_col && b.indent + 3 >= a.indent
}

fn parse_list(lines: &[String], mut i: usize, first: Marker) -> (Block, usize) {
    let (ordered, start, content_limit) = (first.ordered, first.start, first.content_col);
    let mut items = Vec::new();
    let mut marker = first;
    loop {
        let content_col = marker.content_col;
        let mut item_lines = vec![marker.rest.clone()];
        i += 1;
        let mut next: Option<Marker> = None;
        while i < lines.len() {
            let l = &lines[i];
            if is_blank(l) {
                let Some(j) = (i..lines.len()).find(|k| !is_blank(&lines[*k])) else {
                    i = lines.len();
                    break;
                };
                if indent_of(&lines[j]) >= content_col {
                    item_lines.extend(std::iter::repeat_n(String::new(), j - i));
                    i = j;
                    continue;
                }
                if let Some(m) = list_marker(&lines[j]).filter(|m| same_list(&marker, m, content_limit)) {
                    i = j;
                    next = Some(m);
                }
                break;
            }
            if indent_of(l) >= content_col {
                item_lines.push(l[content_col..].to_string());
                i += 1;
                continue;
            }
            if let Some(m) = list_marker(l) {
                if same_list(&marker, &m, content_limit) {
                    next = Some(m);
                }
                break;
            }
            if starts_block(l) {
                break;
            }
            item_lines.push(l.trim_start().to_string()); // continuação preguiçosa
            i += 1;
        }
        let mut checked = None;
        if let Some(first_line) = item_lines.first_mut() {
            for (prefix, value) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
                if let Some(rest) = first_line.strip_prefix(prefix) {
                    checked = Some(value);
                    *first_line = rest.to_string();
                    break;
                }
            }
            if checked.is_none() && (first_line == "[ ]" || first_line == "[x]" || first_line == "[X]") {
                checked = Some(first_line != "[ ]");
                first_line.clear();
            }
        }
        items.push(ListItem { checked, blocks: parse_lines(&item_lines) });
        match next {
            Some(m) => marker = m,
            None => break,
        }
    }
    (Block::List { ordered, start, items }, i)
}

// ---------------------------------------------------------------------------------------------------------------------
// Trechos (inline)
// ---------------------------------------------------------------------------------------------------------------------

/// Lê o texto de um parágrafo, título ou célula.
pub fn parse_inline(text: &str) -> Vec<Inline> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    inline_into(&chars, &mut out);
    merge_text(out)
}

fn merge_text(items: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    for item in items {
        match (out.last_mut(), item) {
            (Some(Inline::Text(prev)), Inline::Text(t)) => prev.push_str(&t),
            (_, Inline::Text(t)) if t.is_empty() => {}
            (_, other) => out.push(other),
        }
    }
    out
}

fn run_len(c: &[char], i: usize, ch: char) -> usize {
    c[i..].iter().take_while(|x| **x == ch).count()
}

/// Fim do código que começa em `i` (`n` crases): índice da crase de fechamento.
fn code_close(c: &[char], i: usize, n: usize) -> Option<usize> {
    let mut j = i + n;
    while j < c.len() {
        if c[j] == '`' {
            let m = run_len(c, j, '`');
            if m == n {
                return Some(j);
            }
            j += m;
        } else {
            j += 1;
        }
    }
    None
}

fn shell_variable(text: &str) -> bool {
    let name = text.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    name.len() > 1
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && text[name.len()..].chars().all(|c| !c.is_ascii_alphanumeric() && c != '_')
}

/// Posição do fechamento de um delimitador matemático, sem atravessar código inline ou escapes.
fn math_close(c: &[char], from: usize, delimiter: &str) -> Option<usize> {
    let mut j = from;
    while j < c.len() {
        if c[j] == '`' {
            let n = run_len(c, j, '`');
            j = code_close(c, j, n).map(|k| k + n).unwrap_or(j + n);
            continue;
        }
        if c[j] == '\\' {
            let next = c.get(j + 1).copied().unwrap_or('\0');
            if delimiter == "\\)" && next == ')' { return Some(j); }
            if delimiter == "\\]" && next == ']' { return Some(j); }
            j += 2;
            continue;
        }
        if delimiter.starts_with('$') && c[j] == '$' {
            let n = run_len(c, j, '$');
            if n == delimiter.len() {
                if delimiter == "$" {
                    if j == from || c[j - 1].is_whitespace() || c.get(j + 1).is_some_and(|x| x.is_ascii_digit()) {
                        return None;
                    }
                    let content: String = c[from..j].iter().collect();
                    if shell_variable(&content) { return None; }
                }
                return Some(j);
            }
            j += n;
            continue;
        }
        j += 1;
    }
    None
}

fn valid_math(tex: &str) -> bool {
    !tex.trim().is_empty()
        && !tex.chars().next().is_some_and(char::is_whitespace)
        && !tex.chars().last().is_some_and(char::is_whitespace)
}

/// Procura o delimitador de fechamento (`count` vezes `ch`) a partir de `from`, pulando trechos de código e, para o
/// delimitador simples, os duplos (que são negrito aninhado). Devolve o início do fechamento.
fn find_closer(c: &[char], from: usize, ch: char, count: usize) -> Option<usize> {
    let mut j = from;
    while j < c.len() {
        if c[j] == '`' {
            let n = run_len(c, j, '`');
            j = code_close(c, j, n).map(|k| k + n).unwrap_or(j + n);
            continue;
        }
        if c[j] == '\\' {
            j += 2;
            continue;
        }
        if c[j] == ch {
            let n = run_len(c, j, ch);
            let before_ok = j > from && !c[j - 1].is_whitespace();
            let after = c.get(j + n);
            let after_ok = ch != '_' || after.is_none_or(|a| !a.is_alphanumeric());
            if before_ok && after_ok && (n == count || (count == 2 && n > 2) || (count == 1 && n == 3)) {
                // num `***` de fechamento, o delimitador pedido fica no fim da sequência
                return Some(j + n - count);
            }
            j += n;
            continue;
        }
        j += 1;
    }
    None
}

fn find_char(c: &[char], from: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut j = from;
    while j < c.len() {
        match c[j] {
            '\\' => j += 1,
            '`' => {
                let n = run_len(c, j, '`');
                if let Some(k) = code_close(c, j, n) {
                    j = k + n - 1;
                }
            }
            x if x == open => depth += 1,
            x if x == close => {
                if depth == 0 {
                    return Some(j);
                }
                depth -= 1;
            }
            _ => {}
        }
        j += 1;
    }
    None
}

fn trim_url_end(url: &str) -> &str {
    let mut end = url.len();
    loop {
        let s = &url[..end];
        let Some(last) = s.chars().last() else { break };
        let unbalanced_paren = last == ')' && s.matches('(').count() < s.matches(')').count();
        if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' | '*' | '_' | '~') || unbalanced_paren {
            end -= last.len_utf8();
        } else {
            break;
        }
    }
    &url[..end]
}

fn inline_into(c: &[char], out: &mut Vec<Inline>) {
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut Vec<Inline>| {
        if !buf.is_empty() {
            out.push(Inline::Text(std::mem::take(buf)));
        }
    };
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch == '$' {
            let n = run_len(c, i, '$');
            if n <= 2 && c.get(i + n).is_some_and(|next| !next.is_whitespace()) {
                let delimiter = if n == 2 { "$$" } else { "$" };
                if let Some(close) = math_close(c, i + n, delimiter) {
                    let tex: String = c[i + n..close].iter().collect();
                    if valid_math(&tex) {
                        flush(&mut buf, out);
                        out.push(Inline::Math { tex, display: n == 2 });
                        i = close + n;
                        continue;
                    }
                }
            }
        }
        if ch == '\\' && matches!(c.get(i + 1), Some('(') | Some('[')) {
            let opening = c[i + 1];
            let delimiter = if opening == '(' { "\\)" } else { "\\]" };
            if let Some(close) = math_close(c, i + 2, delimiter) {
                let tex: String = c[i + 2..close].iter().collect();
                if valid_math(&tex) {
                    flush(&mut buf, out);
                    out.push(Inline::Math { tex, display: opening == '[' });
                    i = close + 2;
                    continue;
                }
            }
        }
        match ch {
            '\\' if c.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) => {
                buf.push(c[i + 1]);
                i += 2;
            }
            '\\' if c.get(i + 1) == Some(&'\n') => {
                flush(&mut buf, out);
                out.push(Inline::LineBreak);
                i += 2;
            }
            '\n' => {
                let hard = buf.ends_with("  ");
                let kept = buf.trim_end_matches(' ').len();
                buf.truncate(kept);
                if hard {
                    flush(&mut buf, out);
                    out.push(Inline::LineBreak);
                } else {
                    buf.push(' ');
                }
                i += 1;
                while c.get(i) == Some(&' ') {
                    i += 1;
                }
            }
            '`' => {
                let n = run_len(c, i, '`');
                match code_close(c, i, n) {
                    Some(j) => {
                        let mut code: String = c[i + n..j].iter().map(|x| if *x == '\n' { ' ' } else { *x }).collect();
                        if code.len() >= 2 && code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty() {
                            code = code[1..code.len() - 1].to_string();
                        }
                        flush(&mut buf, out);
                        out.push(Inline::Code(code));
                        i = j + n;
                    }
                    None => {
                        buf.extend(&c[i..i + n]);
                        i += n;
                    }
                }
            }
            '~' => {
                let n = run_len(c, i, '~');
                let opens = n >= 2 && c.get(i + n).is_some_and(|x| !x.is_whitespace());
                match find_closer(c, i + 2, '~', 2).filter(|_| opens && n == 2) {
                    Some(j) => {
                        flush(&mut buf, out);
                        let mut inner = Vec::new();
                        inline_into(&c[i + 2..j], &mut inner);
                        out.push(Inline::Strike(merge_text(inner)));
                        i = j + 2;
                    }
                    None => {
                        buf.extend(&c[i..i + n]);
                        i += n;
                    }
                }
            }
            '*' | '_' => {
                let n = run_len(c, i, ch);
                let next = c.get(i + n);
                let intraword = ch == '_' && i > 0 && c[i - 1].is_alphanumeric();
                let opens = next.is_some_and(|x| !x.is_whitespace()) && !intraword;
                if !opens {
                    buf.extend(&c[i..i + n]);
                    i += n;
                    continue;
                }
                let take = if n >= 2 { 2 } else { 1 };
                match find_closer(c, i + take, ch, take) {
                    Some(j) => {
                        flush(&mut buf, out);
                        let mut inner = Vec::new();
                        inline_into(&c[i + take..j], &mut inner);
                        let inner = merge_text(inner);
                        out.push(if take == 2 { Inline::Bold(inner) } else { Inline::Italic(inner) });
                        i = j + take;
                    }
                    None if take == 2 => {
                        // streaming: o negrito ainda não fechou; o resto fica em negrito, sem os asteriscos
                        flush(&mut buf, out);
                        let mut inner = Vec::new();
                        inline_into(&c[i + 2..], &mut inner);
                        out.push(Inline::Bold(merge_text(inner)));
                        i = c.len();
                    }
                    None => {
                        buf.push(ch);
                        i += 1;
                    }
                }
            }
            '!' | '[' => {
                let image = ch == '!';
                let open = if image { i + 1 } else { i };
                if c.get(open) != Some(&'[') {
                    buf.push(ch);
                    i += 1;
                    continue;
                }
                let link = find_char(c, open + 1, '[', ']').and_then(|close| {
                    if c.get(close + 1) != Some(&'(') {
                        return None;
                    }
                    // T3 #40781 / CommonMark: link não contém outro link; o de fora vira texto e o de dentro vale.
                    if !image && crate::t3::paridade_b::links_aninhados::tem_link_dentro(&c[open + 1..close]) {
                        return None;
                    }
                    let end = find_char(c, close + 2, '(', ')')?;
                    // T3 #40464: título com aspas que não fecham invalida o link.
                    let destino: String = c[close + 2..end].iter().collect();
                    if !crate::t3::paridade_b::links_aninhados::destino_valido(&destino) {
                        return None;
                    }
                    Some((close, end))
                });
                match link {
                    Some((close, end)) => {
                        let label: String = c[open + 1..close].iter().collect();
                        let target: String = c[close + 2..end].iter().collect();
                        let target = target.trim();
                        // `(url "título")`: o título fica de fora
                        let url = target.split_once(|x: char| x.is_whitespace()).map(|(u, _)| u).unwrap_or(target);
                        let url = url.trim_start_matches('<').trim_end_matches('>').to_string();
                        let text = if image { label } else { to_plain(&parse_inline(&label)) };
                        flush(&mut buf, out);
                        out.push(Inline::Link { text, url });
                        i = end + 1;
                    }
                    None => {
                        buf.push(ch);
                        i += 1;
                    }
                }
            }
            '<' => {
                let close = c[i + 1..].iter().position(|x| *x == '>' || x.is_whitespace()).map(|p| p + i + 1);
                let inner: String = close.filter(|j| c[*j] == '>').map(|j| c[i + 1..j].iter().collect()).unwrap_or_default();
                if inner.starts_with("http://") || inner.starts_with("https://") || inner.starts_with("mailto:") {
                    flush(&mut buf, out);
                    out.push(Inline::Link { text: inner.clone(), url: inner.clone() });
                    i += inner.chars().count() + 2;
                } else {
                    buf.push(ch);
                    i += 1;
                }
            }
            'h' | 'w' if i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '/' || c[i - 1] == '.') => {
                let rest: String = c[i..].iter().take_while(|x| !x.is_whitespace() && **x != '<').collect();
                let is_url = rest.starts_with("https://") || rest.starts_with("http://") || (rest.starts_with("www.") && rest.len() > 4);
                let url = trim_url_end(&rest);
                if is_url && url.len() > 8.min(url.len()) && url.contains('.') {
                    flush(&mut buf, out);
                    let href = if url.starts_with("www.") { format!("http://{url}") } else { url.to_string() };
                    out.push(Inline::Link { text: url.to_string(), url: href });
                    i += url.chars().count();
                } else {
                    buf.push(ch);
                    i += 1;
                }
            }
            _ => {
                buf.push(ch);
                i += 1;
            }
        }
    }
    flush(&mut buf, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Inline {
        Inline::Text(s.into())
    }

    fn par(s: &str) -> Block {
        Block::Paragraph(vec![t(s)])
    }

    #[test]
    fn titulos_paragrafos_e_linhas() {
        let blocos = parse("# Título\n\nUm parágrafo\ncom duas linhas.\n\n---\n\n### Três ###\nSubtítulo\n---\nOutro\n===");
        assert_eq!(
            blocos,
            vec![
                Block::Heading { level: 1, text: vec![t("Título")] },
                par("Um parágrafo com duas linhas."),
                Block::Rule,
                Block::Heading { level: 3, text: vec![t("Três")] },
                Block::Heading { level: 2, text: vec![t("Subtítulo")] },
                Block::Heading { level: 1, text: vec![t("Outro")] },
            ]
        );
        assert_eq!(parse("#sem espaço"), vec![par("#sem espaço")]);
    }

    #[test]
    fn negrito_italico_codigo_link_e_riscado() {
        assert_eq!(
            parse_inline("**forte** e *leve* com `x = 1`, [site](https://sett.company \"t\") e ~~velho~~"),
            vec![
                Inline::Bold(vec![t("forte")]),
                t(" e "),
                Inline::Italic(vec![t("leve")]),
                t(" com "),
                Inline::Code("x = 1".into()),
                t(", "),
                Inline::Link { text: "site".into(), url: "https://sett.company".into() },
                t(" e "),
                Inline::Strike(vec![t("velho")]),
            ]
        );
        assert_eq!(parse_inline("***os dois***"), vec![Inline::Bold(vec![Inline::Italic(vec![t("os dois")])])]);
        assert_eq!(parse_inline("**negrito com *itálico* dentro**"), vec![Inline::Bold(vec![t("negrito com "), Inline::Italic(vec![t("itálico")]), t(" dentro")])]);
    }

    #[test]
    fn sublinhado_no_meio_da_palavra_escape_e_asterisco_solto_ficam_texto() {
        assert_eq!(parse_inline("snake_case_nome e __init__"), vec![t("snake_case_nome e "), Inline::Bold(vec![t("init")])]);
        assert_eq!(parse_inline("\\*literal\\* e 2 * 3 = 6"), vec![t("*literal* e 2 * 3 = 6")]);
        assert_eq!(parse_inline("*sem par"), vec![t("*sem par")]);
        assert_eq!(parse_inline("`a ** b`"), vec![Inline::Code("a ** b".into())]);
    }

    #[test]
    fn streaming_negrito_sem_par_fica_em_negrito_sem_asteriscos() {
        assert_eq!(parse_inline("Resultado: **quase pron"), vec![t("Resultado: "), Inline::Bold(vec![t("quase pron")])]);
        assert_eq!(parse_inline("ver `cód"), vec![t("ver `cód")]);
        assert_eq!(parse_inline("[link](https://ex"), vec![t("[link](https://ex")]);
    }

    #[test]
    fn streaming_cerca_de_codigo_aberta_vira_bloco_ainda_aberto() {
        assert_eq!(
            parse("Veja:\n\n```rust\nfn main() {\n    println!(\"oi\");"),
            vec![par("Veja:"), Block::CodeBlock { lang: "rust".into(), code: "fn main() {\n    println!(\"oi\");".into(), closed: false }]
        );
        assert_eq!(
            parse("~~~\n**não é negrito**\n~~~\ndepois"),
            vec![Block::CodeBlock { lang: String::new(), code: "**não é negrito**".into(), closed: true }, par("depois")]
        );
        assert_eq!(parse("````md\n```\ndentro\n```\n````"), vec![Block::CodeBlock { lang: "md".into(), code: "```\ndentro\n```".into(), closed: true }]);
    }

    #[test]
    fn listas_aninhadas_numeradas_e_de_tarefas() {
        let blocos = parse("- um\n- dois\n  - dois.a\n  - dois.b\n- três\n\n3. c\n4. d\n\n- [x] feito\n- [ ] falta");
        assert_eq!(blocos.len(), 3);
        let Block::List { ordered: false, items, .. } = &blocos[0] else { panic!("{blocos:?}") };
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].blocks, vec![par("um")]);
        let Block::List { items: sub, .. } = &items[1].blocks[1] else { panic!("{:?}", items[1]) };
        assert_eq!(sub.iter().map(|i| i.blocks.clone()).collect::<Vec<_>>(), vec![vec![par("dois.a")], vec![par("dois.b")]]);
        assert_eq!(blocos[1], Block::List { ordered: true, start: 3, items: vec![ListItem { checked: None, blocks: vec![par("c")] }, ListItem { checked: None, blocks: vec![par("d")] }] });
        let Block::List { items: tarefas, .. } = &blocos[2] else { panic!() };
        assert_eq!(tarefas.iter().map(|i| i.checked).collect::<Vec<_>>(), vec![Some(true), Some(false)]);
        assert_eq!(tarefas[0].blocks, vec![par("feito")]);
    }

    // markdownListIndentation.test.tsx: "renders same-line over-indented list content as list text"
    #[test]
    fn item_com_recuo_exagerado_e_texto_da_lista_nao_codigo() {
        let blocos = parse("why did you do this?\n\n-       for (const step of rest.steps) {\n-           if (step.request.body) {\n-               step.request.body = \"<redacted>\";\n-           }\n-       }");
        let Block::List { items, .. } = &blocos[1] else { panic!("{blocos:?}") };
        assert_eq!(items[0].blocks, vec![par("for (const step of rest.steps) {")]);
        assert_eq!(items[2].blocks, vec![par("step.request.body = \"<redacted>\";")]);
        assert!(!format!("{blocos:?}").contains("CodeBlock"));
    }

    // markdownListIndentation.test.tsx: "preserves every recovered block separated by blank lines" e "recursively
    // normalizes lists in recovered tail blocks"
    #[test]
    fn blocos_do_item_separados_por_linha_em_branco_continuam_no_item() {
        let blocos = parse("-       **first block**\n\n        [second block](https://example.com)");
        let Block::List { items, .. } = &blocos[0] else { panic!() };
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].blocks[0], Block::Paragraph(vec![Inline::Bold(vec![t("first block")])]));
        assert_eq!(items[0].blocks[1], Block::Paragraph(vec![Inline::Link { text: "second block".into(), url: "https://example.com".into() }]));

        let blocos = parse("-       first block\n\n        -       nested block");
        let Block::List { items, .. } = &blocos[0] else { panic!() };
        let Block::List { items: sub, .. } = &items[0].blocks[1] else { panic!("{items:?}") };
        assert_eq!(sub[0].blocks, vec![par("nested block")]);
    }

    #[test]
    fn codigo_cercado_dentro_de_item_de_lista() {
        let blocos = parse("1. Rode:\n   ```sh\n   cargo test\n   ```\n2. Pronto");
        let Block::List { items, .. } = &blocos[0] else { panic!() };
        assert_eq!(items[0].blocks[1], Block::CodeBlock { lang: "sh".into(), code: "cargo test".into(), closed: true });
        assert_eq!(items[1].blocks, vec![par("Pronto")]);
    }

    #[test]
    fn citacao_com_lista_e_continuacao_preguicosa() {
        let blocos = parse("> Nota:\n> - a\n> - b\n\n> linha um\nlinha dois");
        let Block::Quote(dentro) = &blocos[0] else { panic!() };
        assert_eq!(dentro[0], par("Nota:"));
        assert!(matches!(dentro[1], Block::List { .. }));
        assert_eq!(blocos[1], Block::Quote(vec![par("linha um linha dois")]));
    }

    #[test]
    fn tabela_com_alinhamento_celulas_vazias_e_barra_escapada() {
        let blocos = parse("| Nome | Valor | Obs |\n|:-----|------:|:---:|\n| a | `1|2` | **x** |\n| b \\| c | 3 |\n\ndepois");
        assert_eq!(
            blocos[0],
            Block::Table {
                header: vec![vec![t("Nome")], vec![t("Valor")], vec![t("Obs")]],
                align: vec![Align::Left, Align::Right, Align::Center],
                rows: vec![
                    vec![vec![t("a")], vec![Inline::Code("1|2".into())], vec![Inline::Bold(vec![t("x")])]],
                    vec![vec![t("b | c")], vec![t("3")], vec![]],
                ],
            }
        );
        assert_eq!(blocos[1], par("depois"));
        // sem a linha de delimitação (ainda chegando) é parágrafo
        assert_eq!(parse("| a | b |"), vec![par("| a | b |")]);
    }

    #[test]
    fn links_automaticos_e_quebra_de_linha_forcada() {
        assert_eq!(
            parse_inline("veja https://sett.company/a?b=1. e <https://x.dev>"),
            vec![
                t("veja "),
                Inline::Link { text: "https://sett.company/a?b=1".into(), url: "https://sett.company/a?b=1".into() },
                t(". e "),
                Inline::Link { text: "https://x.dev".into(), url: "https://x.dev".into() },
            ]
        );
        assert_eq!(parse_inline("um  \ndois"), vec![t("um"), Inline::LineBreak, t("dois")]);
        assert_eq!(parse_inline("![logo](img/a.png)"), vec![Inline::Link { text: "logo".into(), url: "img/a.png".into() }]);
        assert_eq!(parse_inline("hhttps://x"), vec![t("hhttps://x")]);
    }

    #[test]
    fn texto_simples_e_crlf() {
        let blocos = parse("**Oi**\r\nmundo\r\n");
        assert_eq!(blocos, vec![Block::Paragraph(vec![Inline::Bold(vec![t("Oi")]), t(" mundo")])]);
        let Block::Paragraph(p) = &blocos[0] else { panic!() };
        assert_eq!(to_plain(p), "Oi mundo");
        assert!(parse("").is_empty());
        assert!(parse("\n\n  \n").is_empty());
    }

    #[test]
    fn math_inline_em_todos_os_delimitadores_e_rotulo_de_link() {
        assert_eq!(
            parse_inline("x = $y^2$ e $$\\frac{1}{2}$$ mais \\(\\alpha\\) ou \\[x_1\\]"),
            vec![
                t("x = "),
                Inline::Math { tex: "y^2".into(), display: false },
                t(" e "),
                Inline::Math { tex: r"\frac{1}{2}".into(), display: true },
                t(" mais "),
                Inline::Math { tex: r"\alpha".into(), display: false },
                t(" ou "),
                Inline::Math { tex: "x_1".into(), display: true },
            ]
        );
        assert_eq!(
            parse_inline("[área $x^2$](https://example.test/?select=$select)"),
            vec![Inline::Link { text: "área x²".into(), url: "https://example.test/?select=$select".into() }]
        );
    }

    #[test]
    fn math_em_bloco_fence_e_delimitadores_de_linha() {
        assert_eq!(parse("$$\nx^2 + 1\n$$"), vec![Block::Math("x^2 + 1".into())]);
        assert_eq!(parse("\\[\n\\alpha + \\beta\n\\]"), vec![Block::Math(r"\alpha + \beta".into())]);
        assert_eq!(parse("```math\nx^2\n```"), vec![Block::Math("x^2".into())]);
        assert_eq!(
            parse("```math\nx^2"),
            vec![Block::CodeBlock { lang: "math".into(), code: "x^2".into(), closed: false }]
        );
        assert_eq!(parse("$$\nx^2"), vec![par("$$ x^2")]);
    }

    #[test]
    fn math_nao_consume_codigo_dolares_escapados_precos_ou_variaveis() {
        assert_eq!(
            parse_inline("`$x$` e \\$x$; preço $5 e $10; $HOME,$PATH"),
            vec![Inline::Code("$x$".into()), t(" e $x$; preço $5 e $10; $HOME,$PATH")]
        );
        assert_eq!(parse_inline("$E$ = mc^2"), vec![Inline::Math { tex: "E".into(), display: false }, t(" = mc^2")]);
    }

    #[test]
    fn tabela_nao_separa_barra_vertical_dentro_de_formula() {
        let blocks = parse("| Fórmula | valor |\n| --- | --- |\n| $a|b$ | 2 |");
        let Block::Table { rows, .. } = &blocks[0] else { panic!("tabela") };
        assert_eq!(rows[0][0], vec![Inline::Math { tex: "a|b".into(), display: false }]);
        assert_eq!(rows[0][1], vec![t("2")]);
    }

    #[test]
    fn destinos_de_link_seguros_para_web_editor_e_arquivos_locais() {
        assert_eq!(resolve_link_target("https://example.test/a", "C:/repo"), Some(LinkTarget::Browser("https://example.test/a".into())));
        assert_eq!(resolve_link_target("//example.test/a", "C:/repo"), Some(LinkTarget::Browser("https://example.test/a".into())));
        assert_eq!(resolve_link_target("mailto:dev@example.test", "C:/repo"), Some(LinkTarget::Browser("mailto:dev@example.test".into())));
        let Some(LinkTarget::Editor { path, line, column }) = resolve_link_target("src/main.ts:42:7", "C:/repo") else { panic!("arquivo local") };
        assert!(path.to_string_lossy().replace('\\', "/").ends_with("C:/repo/src/main.ts"));
        assert_eq!((line, column), (Some(42), Some(7)));
        let Some(LinkTarget::Editor { path, line, column }) = resolve_link_target("vscode://file/C:/repo/a.ts:24:9", "C:/repo") else { panic!("link do editor") };
        assert!(path.to_string_lossy().replace('\\', "/").ends_with("C:/repo/a.ts"));
        assert_eq!((line, column), (Some(24), Some(9)));
        let Some(LinkTarget::Editor { path, line, .. }) = resolve_link_target("file:///D:/repo/a%20b.ts#L69", "C:/repo") else { panic!("URI local") };
        assert!(path.to_string_lossy().replace('\\', "/").ends_with("D:/repo/a b.ts"));
        assert_eq!(line, Some(69));
        let Some(LinkTarget::Editor { line, .. }) = resolve_link_target("file://localhost/C:/repo/a.ts#L3C8", "C:/repo") else { panic!("URI localhost") };
        assert_eq!((line, resolve_link_target("file://localhost/C:/repo/a.ts#L3C8", "C:/repo").and_then(|target| match target { LinkTarget::Editor { column, .. } => column, _ => None })), (Some(3), Some(8)));
    }

    #[test]
    fn destinos_de_link_rejeitam_esquemas_rotas_e_remotos_nao_confiaveis() {
        for unsafe_href in ["javascript:alert(1)", "data:text/html,x", "ftp://example.test/a", "cursor://prompt/open", "vscode://file/user@host/path", "/chat/settings#L3", "example.com/index.html"] {
            assert_eq!(resolve_link_target(unsafe_href, "C:/repo"), None, "{unsafe_href}");
        }
        assert_eq!(resolve_link_target("file://attacker/share/a.ts", "\\\\server\\share\\repo"), None);
        assert!(matches!(resolve_link_target("file://server/share/a.ts", "\\\\server\\share\\repo"), Some(LinkTarget::Editor { .. })));
    }
}
