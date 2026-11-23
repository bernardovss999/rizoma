//! Saída de terminal das linhas de comando (T3 `packages/shared/src/terminalOutput.ts`).
//!
//! Um terminal mínimo sem quebra de linha: só as últimas `LIVE_LINES` linhas aceitam cursor; o
//! que rola para fora vira texto fixo. O texto final só tem SGR (cor/estilo), com reset em cada
//! fim de linha para que um corte na cauda seja seguro; escape incompleto (ou surrogate alto) fica
//! pendente para o próximo pedaço. Tamanhos e cortes em unidades UTF-16, como no T3, e colunas
//! pela largura do Leste Asiático (marcas combinantes têm largura 0, ideogramas e emoji 2).
//!
//! Também: `terminal_output_tail` (cauda limitada que prefere começar numa linha nova),
//! `terminal_output_resume_text` (texto que reconstrói o estado do zero, cursor e estilo
//! incluídos), `terminal_output_spans` (trechos com estilo resolvido na paleta, contraste mínimo
//! de 3:1 em selos coloridos) e `terminal_output_plain_text`.

use std::collections::HashMap;

use crate::contratos::json_js::js_number_to_string;

pub type Units = Vec<u16>;

pub const TERMINAL_OUTPUT_TAIL_CHARS: usize = 64 * 1024;
const LIVE_LINES: usize = 64;
const MAX_PENDING_ESCAPE: usize = 64;
const MAX_LINE_RUNS: usize = 2_048;
const ESC: u16 = 0x1b;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Run {
    /// Parâmetros SGR canônicos; vazio é o estilo padrão.
    pub pen: String,
    pub text: Units,
}

pub type Line = Vec<Run>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalScreen {
    /// Linhas que rolaram para fora, cada uma terminada em `\n`, como cabeça + cauda.
    pub settled: (Units, Units),
    /// Nunca vazio.
    pub lines: Vec<Line>,
    pub row: usize,
    pub col: usize,
    pub pen: String,
    pub saved: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalOutputState {
    /// Linhas fixas seguidas da janela viva; só contém escapes SGR.
    pub text: Units,
    pub truncated: bool,
    /// Escape incompleto ou surrogate alto esperando o próximo pedaço.
    pub pending: Units,
    pub screen: TerminalScreen,
}

impl TerminalOutputState {
    pub fn empty() -> Self {
        Self {
            text: Vec::new(),
            truncated: false,
            pending: Vec::new(),
            screen: TerminalScreen { settled: (Vec::new(), Vec::new()), lines: vec![Vec::new()], row: 0, col: 0, pen: String::new(), saved: None },
        }
    }

    pub fn text_string(&self) -> String {
        String::from_utf16_lossy(&self.text)
    }
}

impl Default for TerminalOutputState {
    fn default() -> Self {
        Self::empty()
    }
}

pub fn u(s: &str) -> Units {
    s.encode_utf16().collect()
}

fn sgr(pen: &str) -> Units {
    if pen.is_empty() {
        u("\u{1b}[0m")
    } else {
        u(&format!("\u{1b}[0;{pen}m"))
    }
}

// ------------------------------------------------------------------ largura

const ZERO_WIDTH: &[(u32, u32)] = &[
    (0x00AD, 0x00AD), (0x0300, 0x036F), (0x0483, 0x0489), (0x0591, 0x05BD), (0x05BF, 0x05BF), (0x05C1, 0x05C2),
    (0x05C4, 0x05C5), (0x05C7, 0x05C7), (0x0610, 0x061A), (0x061C, 0x061C), (0x064B, 0x065F), (0x0670, 0x0670),
    (0x06D6, 0x06DC), (0x06DF, 0x06E4), (0x06E7, 0x06E8), (0x06EA, 0x06ED), (0x0711, 0x0711), (0x0730, 0x074A),
    (0x07A6, 0x07B0), (0x07EB, 0x07F3), (0x0816, 0x082D), (0x0859, 0x085B), (0x08D3, 0x08E1), (0x08E3, 0x0903),
    (0x093A, 0x093C), (0x093E, 0x094F), (0x0951, 0x0957), (0x0962, 0x0963), (0x0981, 0x0983), (0x09BC, 0x09BC),
    (0x09BE, 0x09CD), (0x09D7, 0x09D7), (0x09E2, 0x09E3), (0x0A01, 0x0A03), (0x0A3C, 0x0A51), (0x0A70, 0x0A71),
    (0x0A75, 0x0A75), (0x0A81, 0x0A83), (0x0ABC, 0x0ABC), (0x0ABE, 0x0ACD), (0x0AE2, 0x0AE3), (0x0B01, 0x0B03),
    (0x0B3C, 0x0B3C), (0x0B3E, 0x0B57), (0x0B62, 0x0B63), (0x0B82, 0x0B82), (0x0BBE, 0x0BCD), (0x0BD7, 0x0BD7),
    (0x0C00, 0x0C04), (0x0C3E, 0x0C56), (0x0C62, 0x0C63), (0x0C81, 0x0C83), (0x0CBC, 0x0CBC), (0x0CBE, 0x0CD6),
    (0x0CE2, 0x0CE3), (0x0D00, 0x0D03), (0x0D3B, 0x0D3C), (0x0D3E, 0x0D4D), (0x0D57, 0x0D57), (0x0D62, 0x0D63),
    (0x0D82, 0x0D83), (0x0DCA, 0x0DDF), (0x0DF2, 0x0DF3), (0x0E31, 0x0E31), (0x0E34, 0x0E3A), (0x0E47, 0x0E4E),
    (0x0EB1, 0x0EB1), (0x0EB4, 0x0EBC), (0x0EC8, 0x0ECD), (0x0F18, 0x0F19), (0x0F35, 0x0F35), (0x0F37, 0x0F37),
    (0x0F39, 0x0F39), (0x0F3E, 0x0F3F), (0x0F71, 0x0F84), (0x0F86, 0x0F87), (0x0F8D, 0x0FBC), (0x0FC6, 0x0FC6),
    (0x102B, 0x103E), (0x1056, 0x1059), (0x105E, 0x1060), (0x1062, 0x1064), (0x1067, 0x106D), (0x1071, 0x1074),
    (0x1082, 0x108D), (0x108F, 0x108F), (0x109A, 0x109D), (0x115F, 0x1160), (0x135D, 0x135F), (0x1712, 0x1714),
    (0x1732, 0x1734), (0x1752, 0x1753), (0x1772, 0x1773), (0x17B4, 0x17D3), (0x17DD, 0x17DD), (0x180B, 0x180F),
    (0x1885, 0x1886), (0x18A9, 0x18A9), (0x1920, 0x193B), (0x1A17, 0x1A1B), (0x1A55, 0x1A7F), (0x1AB0, 0x1AFF),
    (0x1B00, 0x1B04), (0x1B34, 0x1B44), (0x1B6B, 0x1B73), (0x1B80, 0x1B82), (0x1BA1, 0x1BAD), (0x1BE6, 0x1BF3),
    (0x1C24, 0x1C37), (0x1CD0, 0x1CD2), (0x1CD4, 0x1CE8), (0x1CED, 0x1CED), (0x1CF4, 0x1CF4), (0x1CF7, 0x1CF9),
    (0x1DC0, 0x1DFF), (0x200B, 0x200F), (0x202A, 0x202E), (0x2060, 0x206F), (0x20D0, 0x20F0), (0x2CEF, 0x2CF1),
    (0x2D7F, 0x2D7F), (0x2DE0, 0x2DFF), (0x302A, 0x302F), (0x3099, 0x309A), (0x3164, 0x3164), (0xA66F, 0xA672),
    (0xA674, 0xA67D), (0xA69E, 0xA69F), (0xA6F0, 0xA6F1), (0xA802, 0xA802), (0xA806, 0xA806), (0xA80B, 0xA80B),
    (0xA823, 0xA827), (0xA880, 0xA881), (0xA8B4, 0xA8C5), (0xA8E0, 0xA8F1), (0xA926, 0xA92D), (0xA947, 0xA953),
    (0xA980, 0xA983), (0xA9B3, 0xA9C0), (0xAA29, 0xAA36), (0xAA43, 0xAA43), (0xAA4C, 0xAA4D), (0xAAEB, 0xAAEF),
    (0xAAF5, 0xAAF6), (0xABE3, 0xABEA), (0xABEC, 0xABED), (0xFB1E, 0xFB1E), (0xFE00, 0xFE0F), (0xFE20, 0xFE2F),
    (0xFEFF, 0xFEFF), (0xFFA0, 0xFFA0), (0xFFF0, 0xFFF8), (0x101FD, 0x101FD), (0x10A01, 0x10A0F), (0x10A38, 0x10A3F),
    (0x11000, 0x11002), (0x11038, 0x11046), (0x1107F, 0x11082), (0x110B0, 0x110BA), (0x11100, 0x11102), (0x11127, 0x11134),
    (0x1BCA0, 0x1BCA3), (0x1D165, 0x1D169), (0x1D16D, 0x1D182), (0x1D185, 0x1D18B), (0x1D1AA, 0x1D1AD), (0x1E8D0, 0x1E8D6),
    (0x1E944, 0x1E94A), (0xE0000, 0xE0FFF),
];

const WIDE: &[(u32, u32)] = &[
    (0x1100, 0x115F), (0x231A, 0x231B), (0x2329, 0x232A), (0x23E9, 0x23EC), (0x23F0, 0x23F0), (0x23F3, 0x23F3),
    (0x25FD, 0x25FE), (0x2614, 0x2615), (0x2648, 0x2653), (0x267F, 0x267F), (0x2693, 0x2693), (0x26A1, 0x26A1),
    (0x26AA, 0x26AB), (0x26BD, 0x26BE), (0x26C4, 0x26C5), (0x26CE, 0x26CE), (0x26D4, 0x26D4), (0x26EA, 0x26EA),
    (0x26F2, 0x26F3), (0x26F5, 0x26F5), (0x26FA, 0x26FA), (0x26FD, 0x26FD), (0x2705, 0x2705), (0x270A, 0x270B),
    (0x2728, 0x2728), (0x274C, 0x274C), (0x274E, 0x274E), (0x2753, 0x2755), (0x2757, 0x2757), (0x2795, 0x2797),
    (0x27B0, 0x27B0), (0x27BF, 0x27BF), (0x2B1B, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55), (0x2E80, 0x303E),
    (0x3041, 0x33FF), (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xA000, 0xA4CF), (0xA960, 0xA97F), (0xAC00, 0xD7A3),
    (0xF900, 0xFAFF), (0xFE10, 0xFE19), (0xFE30, 0xFE6F), (0xFF00, 0xFF60), (0xFFE0, 0xFFE6), (0x16FE0, 0x16FE4),
    (0x17000, 0x18AFF), (0x1B000, 0x1B2FF), (0x1F004, 0x1F004), (0x1F0CF, 0x1F0CF), (0x1F18E, 0x1F18E), (0x1F191, 0x1F19A),
    (0x1F200, 0x1F202), (0x1F210, 0x1F23B), (0x1F240, 0x1F248), (0x1F250, 0x1F251), (0x1F260, 0x1F265), (0x1F300, 0x1F320),
    (0x1F32D, 0x1F335), (0x1F337, 0x1F37C), (0x1F37E, 0x1F393), (0x1F3A0, 0x1F3CA), (0x1F3CF, 0x1F3D3), (0x1F3E0, 0x1F3F0),
    (0x1F3F4, 0x1F3F4), (0x1F3F8, 0x1F43E), (0x1F440, 0x1F440), (0x1F442, 0x1F4FC), (0x1F4FF, 0x1F53D), (0x1F54B, 0x1F54E),
    (0x1F550, 0x1F567), (0x1F57A, 0x1F57A), (0x1F595, 0x1F596), (0x1F5A4, 0x1F5A4), (0x1F5FB, 0x1F64F), (0x1F680, 0x1F6C5),
    (0x1F6CC, 0x1F6CC), (0x1F6D0, 0x1F6D2), (0x1F6D5, 0x1F6D7), (0x1F6EB, 0x1F6EC), (0x1F6F4, 0x1F6FC), (0x1F7E0, 0x1F7EB),
    (0x1F90C, 0x1F93A), (0x1F93C, 0x1F945), (0x1F947, 0x1F9FF), (0x1FA70, 0x1FAFF), (0x20000, 0x2FFFD), (0x30000, 0x3FFFD),
];

fn in_ranges(cp: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.binary_search_by(|(a, b)| if cp < *a { std::cmp::Ordering::Greater } else if cp > *b { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }).is_ok()
}

/// Largura em colunas de um ponto de código (0, 1 ou 2).
pub fn character_width(cp: u32) -> usize {
    if in_ranges(cp, ZERO_WIDTH) {
        0
    } else if in_ranges(cp, WIDE) {
        2
    } else {
        1
    }
}

/// Pontos de código de um texto UTF-16 (surrogate solto vale por si), com o tamanho em unidades.
fn code_points(text: &[u16]) -> impl Iterator<Item = (u32, usize)> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || {
        if i >= text.len() {
            return None;
        }
        let a = text[i];
        if (0xD800..0xDC00).contains(&a) && i + 1 < text.len() && (0xDC00..0xE000).contains(&text[i + 1]) {
            let cp = 0x10000 + (((a as u32) - 0xD800) << 10) + ((text[i + 1] as u32) - 0xDC00);
            i += 2;
            Some((cp, 2))
        } else {
            i += 1;
            Some((a as u32, 1))
        }
    })
}

fn is_ascii(text: &[u16]) -> bool {
    text.iter().all(|c| *c < 0x80)
}

pub fn text_width(text: &[u16]) -> usize {
    if is_ascii(text) {
        return text.len();
    }
    code_points(text).map(|(cp, _)| character_width(cp)).sum()
}

fn line_length(line: &[Run]) -> usize {
    line.iter().map(|r| r.text.len()).sum()
}

fn line_width(line: &[Run]) -> usize {
    line.iter().map(|r| text_width(&r.text)).sum()
}

fn push_run(runs: &mut Vec<Run>, run: Run) {
    if run.text.is_empty() {
        return;
    }
    if let Some(last) = runs.last_mut() {
        if last.pen == run.pen {
            last.text.extend_from_slice(&run.text);
            return;
        }
    }
    runs.push(run);
}

fn spaces(n: usize) -> Units {
    vec![b' ' as u16; n]
}

fn slice_line(line: &[Run], start: usize, end: usize) -> Vec<Run> {
    let mut out = Vec::new();
    let mut col = 0usize;
    let mut base = 0usize;
    let mut base_end = 0usize;
    for run in line {
        if is_ascii(&run.text) {
            let run_end = col + run.text.len();
            if run_end > start && col < end {
                let a = start.saturating_sub(col);
                let b = run.text.len().min(end - col);
                push_run(&mut out, Run { pen: run.pen.clone(), text: run.text[a..b].to_vec() });
            }
            base = run_end.saturating_sub(1);
            base_end = run_end;
            col = run_end;
            continue;
        }
        let mut text: Units = Vec::new();
        let mut i = 0;
        for (cp, n) in code_points(&run.text) {
            let ch = &run.text[i..i + n];
            i += n;
            let width = character_width(cp);
            if width > 0 {
                base = col;
                base_end = col + width;
            }
            if width == 0 {
                if base >= start && base < end && base_end <= end {
                    text.extend_from_slice(ch);
                }
            } else if col < end && col + width > start {
                // Sobrescrever metade de um glifo largo limpa a outra célula dele.
                if col >= start && col + width <= end {
                    text.extend_from_slice(ch);
                } else {
                    text.extend(spaces(end.min(col + width) - start.max(col)));
                }
            }
            col += width;
        }
        push_run(&mut out, Run { pen: run.pen.clone(), text });
    }
    out
}

/// Remove `count` unidades do começo (até um caractere completo); devolve a largura removida.
fn trim_line_start(runs: &mut Vec<Run>, count: usize) -> usize {
    let mut removed_width = 0;
    let mut dropped = 0;
    let mut remaining = count;
    while dropped < runs.len() {
        let text = &runs[dropped].text;
        let mut cut = remaining.min(text.len());
        // A cauda mantida começa num caractere completo, sem marcas soltas.
        while cut < text.len() {
            let code = text[cut];
            let (cp, n) = code_points(&text[cut..]).next().unwrap();
            if !(0xDC00..=0xDFFF).contains(&code) && character_width(cp) != 0 {
                break;
            }
            cut += n;
        }
        removed_width += text_width(&text[..cut]);
        remaining = remaining.saturating_sub(cut);
        if cut < text.len() {
            let resto = text[cut..].to_vec();
            runs[dropped].text = resto;
            break;
        }
        dropped += 1;
    }
    if dropped > 0 {
        runs.drain(0..dropped);
    }
    removed_width
}

fn write_line(line: &[Run], col: usize, text: &[u16], pen: &str) -> Line {
    let length = line_width(line);
    if col == length {
        let mut runs = line.to_vec();
        push_run(&mut runs, Run { pen: pen.to_string(), text: text.to_vec() });
        return runs;
    }
    let mut runs = Vec::new();
    for r in slice_line(line, 0, col.min(length)) {
        push_run(&mut runs, r);
    }
    if col > length {
        push_run(&mut runs, Run { pen: String::new(), text: spaces(col - length) });
    }
    push_run(&mut runs, Run { pen: pen.to_string(), text: text.to_vec() });
    for r in slice_line(line, col + text_width(text), length) {
        push_run(&mut runs, r);
    }
    runs
}

/// Apagar na linha: 0 do cursor ao fim, 1 do começo ao cursor, 2 a linha toda.
fn erase_line(line: &[Run], col: usize, mode: f64) -> Line {
    let length = line_width(line);
    if mode == 0.0 {
        return slice_line(line, 0, col);
    }
    if mode == 1.0 {
        let mut runs = Vec::new();
        push_run(&mut runs, Run { pen: String::new(), text: spaces((col + 1).min(length)) });
        for r in slice_line(line, col + 1, length) {
            push_run(&mut runs, r);
        }
        return runs;
    }
    if mode == 2.0 {
        Vec::new()
    } else {
        line.to_vec()
    }
}

fn serialize_line(line: &[Run]) -> Units {
    let mut out = Vec::new();
    let mut current = "";
    for run in line {
        if run.pen != current {
            out.extend(sgr(&run.pen));
            current = &run.pen;
        }
        out.extend_from_slice(&run.text);
    }
    if !current.is_empty() {
        out.extend(sgr(""));
    }
    out
}

// ------------------------------------------------------------------ SGR

#[derive(Clone, Debug, Default, PartialEq)]
struct Attributes {
    bold: bool,
    dim: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    inverse: bool,
    fg: String,
    bg: String,
}

/// `Number(texto)` do JS para os pedaços numéricos dos parâmetros (vazio vale 0).
fn js_number(t: &str) -> f64 {
    let t = t.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

fn to_int32(v: f64) -> i64 {
    if !v.is_finite() {
        return 0;
    }
    let m = v.trunc().rem_euclid(4_294_967_296.0);
    let m = if m >= 2_147_483_648.0 { m - 4_294_967_296.0 } else { m };
    m as i64
}

fn n(v: f64) -> String {
    js_number_to_string(v)
}

fn parse_pen(pen: &str) -> Attributes {
    let mut a = Attributes::default();
    if !pen.is_empty() {
        let params: Vec<f64> = pen.split(';').map(js_number).collect();
        apply_sgr(&mut a, &params);
    }
    a
}

fn format_pen(a: &Attributes) -> String {
    let mut parts: Vec<String> = Vec::new();
    if a.bold {
        parts.push("1".into());
    }
    if a.dim {
        parts.push("2".into());
    }
    if a.italic {
        parts.push("3".into());
    }
    if a.underline {
        parts.push("4".into());
    }
    if a.inverse {
        parts.push("7".into());
    }
    if a.strike {
        parts.push("9".into());
    }
    if !a.fg.is_empty() {
        parts.push(a.fg.clone());
    }
    if !a.bg.is_empty() {
        parts.push(a.bg.clone());
    }
    parts.join(";")
}

/// Lê cores `5;n` ou `2;r;g;b`; devolve o código e o próximo índice.
fn extended_color(code: f64, params: &[f64], index: usize) -> (Option<String>, usize) {
    let mode = params.get(index + 1).copied();
    if mode == Some(5.0) {
        return match params.get(index + 2) {
            Some(v) if !(*v > 255.0) => (Some(format!("{};5;{}", n(code), n(*v))), index + 3),
            _ => (None, index + 3),
        };
    }
    if mode == Some(2.0) {
        let (r, g, b) = (params.get(index + 2), params.get(index + 3), params.get(index + 4));
        return match (r, g, b) {
            (Some(r), Some(g), Some(b)) => (Some(format!("{};2;{};{};{}", n(code), to_int32(*r) & 255, to_int32(*g) & 255, to_int32(*b) & 255)), index + 5),
            _ => (None, index + 5),
        };
    }
    (None, index + 2)
}

fn apply_sgr(a: &mut Attributes, params: &[f64]) {
    let zero = [0.0];
    let params = if params.is_empty() { &zero[..] } else { params };
    let mut index = 0;
    while index < params.len() {
        let code = params[index];
        let in_r = |lo: f64, hi: f64| code >= lo && code <= hi;
        if code == 0.0 || code.is_nan() {
            *a = Attributes::default();
        } else if code == 1.0 {
            a.bold = true;
        } else if code == 2.0 {
            a.dim = true;
        } else if code == 3.0 {
            a.italic = true;
        } else if code == 4.0 {
            a.underline = true;
        } else if code == 7.0 {
            a.inverse = true;
        } else if code == 9.0 {
            a.strike = true;
        } else if code == 22.0 {
            a.bold = false;
            a.dim = false;
        } else if code == 23.0 {
            a.italic = false;
        } else if code == 24.0 {
            a.underline = false;
        } else if code == 27.0 {
            a.inverse = false;
        } else if code == 29.0 {
            a.strike = false;
        } else if (in_r(30.0, 37.0) || in_r(90.0, 97.0)) && code.fract() == 0.0 {
            a.fg = n(code);
        } else if (in_r(40.0, 47.0) || in_r(100.0, 107.0)) && code.fract() == 0.0 {
            a.bg = n(code);
        } else if code == 39.0 {
            a.fg.clear();
        } else if code == 49.0 {
            a.bg.clear();
        } else if code == 38.0 || code == 48.0 || code == 58.0 {
            // 58 (cor do sublinhado) é consumido mas não guardado: nada o desenha.
            let (color, next) = extended_color(code, params, index);
            if let Some(c) = color {
                if code == 38.0 {
                    a.fg = c;
                } else if code == 48.0 {
                    a.bg = c;
                }
            }
            index = next;
            continue;
        }
        index += 1;
    }
}

fn is_string_introducer(c: u16) -> bool {
    matches!(c, 0x5D | 0x50 | 0x58 | 0x5F | 0x5E) // ] P X _ ^
}

/// Tamanho do escape completo que começa em `index` (um ESC), ou `None` se incompleto.
fn escape_length(input: &[u16], index: usize) -> Option<usize> {
    let next = *input.get(index + 1)?;
    // Um segundo ESC recomeça a sequência.
    if next == ESC {
        return Some(1);
    }
    if next == b'[' as u16 {
        for cursor in index + 2..input.len() {
            let code = input[cursor];
            if (0x40..=0x7e).contains(&code) {
                return Some(cursor - index + 1);
            }
        }
        return None;
    }
    if is_string_introducer(next) {
        // BEL/ST encerram; para também em `\n`, para um introdutor solto não esconder a saída seguinte.
        for cursor in index + 2..input.len() {
            let c = input[cursor];
            if c == 0x07 {
                return Some(cursor - index + 1);
            }
            if c == 0x0a {
                return Some(cursor - index);
            }
            // Como o xterm.js: um ESC que não começa ST encerra a string e inicia a próxima sequência.
            if c == ESC {
                if cursor + 1 >= input.len() {
                    return None;
                }
                return Some(if input[cursor + 1] == b'\\' as u16 { cursor - index + 2 } else { cursor - index });
            }
        }
        return None;
    }
    // ECMA-35: bytes intermediários (0x20-0x2F) antes de um byte final.
    let mut cursor = index + 1;
    while cursor < input.len() && (0x20..=0x2f).contains(&input[cursor]) {
        cursor += 1;
    }
    if cursor >= input.len() {
        return None;
    }
    let fin = input[cursor];
    if cursor > index + 1 && !(0x30..=0x7e).contains(&fin) {
        return Some(cursor - index);
    }
    Some(cursor - index + 1)
}

/// Sub-parâmetros com `:` trazem um id de espaço de cor que a forma com `;` não tem.
fn csi_params(params: &str) -> Vec<f64> {
    #[derive(Clone, Copy, PartialEq)]
    enum P {
        Code,
        Mode,
        N(u32),
    }
    let mut numbers = Vec::new();
    let mut pending = P::Code;
    for part in params.split(';') {
        let mut sub: Vec<f64> = part.split(':').map(js_number).collect();
        let head = sub[0];
        if let P::N(k) = pending {
            numbers.push(head);
            pending = if k > 1 { P::N(k - 1) } else { P::Code };
            continue;
        }
        if pending == P::Mode {
            pending = P::Code;
            if sub.len() == 1 {
                numbers.push(head);
                if head == 5.0 || head == 2.0 {
                    pending = P::N(if head == 5.0 { 1 } else { 3 });
                }
                continue;
            }
            // O xterm também aceita os campos do modo depois de `:` (`38;2:255:0:0`).
            if head == 2.0 && sub.len() >= 5 {
                sub.remove(1);
            }
            let k = if head == 5.0 { 2 } else if head == 2.0 { 4 } else { 1 };
            numbers.extend(sub.iter().take(k));
            continue;
        }
        if sub.len() == 1 {
            numbers.push(head);
            if head == 38.0 || head == 48.0 || head == 58.0 {
                pending = P::Mode;
            }
            continue;
        }
        if head != 38.0 && head != 48.0 && head != 58.0 {
            // Outros sub-parâmetros escolhem variante (`4:3` sublinhado ondulado); `4:0` desliga.
            numbers.push(if head == 4.0 && sub[1] == 0.0 { 24.0 } else { head });
            continue;
        }
        if sub[1] == 2.0 && sub.len() >= 6 {
            sub.remove(2);
        }
        let k = if sub[1] == 5.0 { 3 } else if sub[1] == 2.0 { 5 } else { 2 };
        numbers.extend(sub.iter().take(k));
    }
    numbers
}

// ------------------------------------------------------------------ terminal

struct Terminal {
    settled_head: Units,
    settled_tail: Units,
    lines: Vec<Line>,
    row: usize,
    col: usize,
    pen: String,
    saved: Option<(usize, usize)>,
    dropped: bool,
    max_chars: usize,
}

thread_local! {
    static PEN_TRANSITIONS: std::cell::RefCell<HashMap<String, String>> = std::cell::RefCell::new(HashMap::new());
}

fn is_csi_params(p: &str) -> bool {
    p.chars().all(|c| c.is_ascii_digit() || c == ';' || c == ':')
}

impl Terminal {
    fn new(screen: &TerminalScreen, max_chars: usize) -> Self {
        Self {
            settled_head: screen.settled.0.clone(),
            settled_tail: screen.settled.1.clone(),
            lines: screen.lines.clone(),
            row: screen.row,
            col: screen.col,
            pen: screen.pen.clone(),
            saved: screen.saved,
            dropped: false,
            max_chars,
        }
    }

    fn write(&mut self, text: &[u16]) {
        let width = text_width(text);
        let mut line = write_line(&self.lines[self.row], self.col, text, &self.pen);
        self.col += width;
        if line.len() > MAX_LINE_RUNS {
            // Achata as corridas antigas para o corte seguinte continuar barato.
            let keep = line.len() - MAX_LINE_RUNS / 8;
            let plain: Units = line[..keep].iter().flat_map(|r| r.text.iter().copied()).collect();
            let mut nova = vec![Run { pen: String::new(), text: plain }];
            nova.extend_from_slice(&line[keep..]);
            line = nova;
        }
        // O orçamento é em unidades UTF-16; o cursor é em colunas.
        let current = line_length(&line);
        if current > self.max_chars {
            let removed = trim_line_start(&mut line, current - self.max_chars);
            self.dropped = true;
            self.col = self.col.saturating_sub(removed);
            if let Some((r, c)) = self.saved {
                if r == self.row {
                    self.saved = Some((r, c.saturating_sub(removed)));
                }
            }
        }
        self.lines[self.row] = line;
    }

    fn newline(&mut self) {
        self.row += 1;
        self.col = 0;
        if self.row == self.lines.len() {
            self.lines.push(Vec::new());
        }
        while self.lines.len() > LIVE_LINES {
            self.scroll_out();
        }
    }

    fn scroll_out(&mut self) -> usize {
        let line = self.lines.remove(0);
        self.settle(&line);
        self.row = self.row.saturating_sub(1);
        if let Some((r, c)) = self.saved {
            self.saved = Some((r.saturating_sub(1), c));
        }
        line_length(&line)
    }

    fn settle(&mut self, line: &[Run]) {
        self.settled_tail.extend(serialize_line(line));
        self.settled_tail.push(b'\n' as u16);
        if self.settled_head.len() + self.settled_tail.len() > 2 * self.max_chars {
            let parts = terminal_output_tail_parts(vec![std::mem::take(&mut self.settled_head), std::mem::take(&mut self.settled_tail)], self.max_chars).0;
            let mut it = parts.into_iter();
            self.settled_head = it.next().unwrap_or_default();
            self.settled_tail = it.next().unwrap_or_default();
            self.dropped = true;
        }
    }

    fn move_to(&mut self, row: f64, col: f64) {
        let max_row = (self.lines.len() - 1) as f64;
        self.row = row.min(max_row).max(0.0) as usize;
        // Uma coluna enorme (ESC[999999999C) encheria a linha além de qualquer limite.
        self.col = col.min((2 * TERMINAL_OUTPUT_TAIL_CHARS) as f64).max(0.0) as usize;
    }

    fn csi(&mut self, params: &str, fin: char) {
        if !is_csi_params(params) || (fin != 'm' && params.contains(':')) {
            return;
        }
        if fin == 'm' {
            let key = format!("{}|{}", self.pen, params);
            let pen = PEN_TRANSITIONS.with(|m| m.borrow().get(&key).cloned());
            let pen = match pen {
                Some(p) => p,
                None => {
                    let mut a = parse_pen(&self.pen);
                    let nums = if params.is_empty() { Vec::new() } else { csi_params(params) };
                    apply_sgr(&mut a, &nums);
                    let p = format_pen(&a);
                    PEN_TRANSITIONS.with(|m| {
                        let mut m = m.borrow_mut();
                        if m.len() >= 512 {
                            m.clear();
                        }
                        m.insert(key, p.clone());
                    });
                    p
                }
            };
            self.pen = pen;
            return;
        }
        let numbers = if params.is_empty() { Vec::new() } else { csi_params(params) };
        let first = numbers.first().copied().unwrap_or(0.0);
        let count = if first == 0.0 || first.is_nan() { 1.0 } else { first.max(1.0) };
        let (row, col) = (self.row as f64, self.col as f64);
        match fin {
            'A' => self.move_to(row - count, col),
            'B' => self.move_to(row + count, col),
            'C' => self.move_to(row, col + count),
            'D' => self.move_to(row, col - count),
            'E' => self.move_to(row + count, 0.0),
            'F' => self.move_to(row - count, 0.0),
            'G' => self.move_to(row, count - 1.0),
            'H' | 'f' => {
                // As linhas contam do topo da janela: não há altura fixa de tela.
                let second = numbers.get(1).copied().unwrap_or(0.0);
                let c = if second == 0.0 || second.is_nan() { 1.0 } else { second.max(1.0) };
                self.move_to(count - 1.0, c - 1.0)
            }
            'K' => {
                let mode = numbers.first().copied().unwrap_or(0.0);
                self.lines[self.row] = erase_line(&self.lines[self.row], self.col, mode);
            }
            'J' => {
                let mode = numbers.first().copied().unwrap_or(0.0);
                if mode == 0.0 {
                    self.lines[self.row] = erase_line(&self.lines[self.row], self.col, 0.0);
                    self.lines.truncate(self.row + 1);
                } else if mode == 1.0 {
                    for r in 0..self.row {
                        self.lines[r] = Vec::new();
                    }
                    self.lines[self.row] = erase_line(&self.lines[self.row], self.col, 1.0);
                } else if mode == 3.0 {
                    if !self.settled_head.is_empty() || !self.settled_tail.is_empty() {
                        self.dropped = true;
                    }
                    self.settled_head.clear();
                    self.settled_tail.clear();
                } else if mode == 2.0 {
                    self.lines = vec![Vec::new()];
                    self.row = 0;
                    self.col = 0;
                }
            }
            's' => self.saved = Some((self.row, self.col)),
            'u' => {
                if let Some((r, c)) = self.saved {
                    self.move_to(r as f64, c as f64);
                }
            }
            _ => {}
        }
    }

    fn escape(&mut self, seq: &[u16]) {
        if seq.get(1) == Some(&(b'[' as u16)) {
            let params = String::from_utf16_lossy(&seq[2..seq.len() - 1]);
            let fin = char::from_u32(*seq.last().unwrap() as u32).unwrap_or('\0');
            self.csi(&params, fin);
        } else if seq == [ESC, b'7' as u16] {
            self.saved = Some((self.row, self.col));
        } else if seq == [ESC, b'8' as u16] {
            if let Some((r, c)) = self.saved {
                self.move_to(r as f64, c as f64);
            }
        } else if seq == [ESC, b'M' as u16] {
            self.move_to(self.row as f64 - 1.0, self.col as f64);
        }
    }

    /// Aplica `input`; devolve o escape incompleto deixado no fim.
    fn feed(&mut self, input: &[u16]) -> Units {
        let mut printable = 0;
        let mut index = 0;
        while index < input.len() {
            let code = input[index];
            if code == 0x09 || (code >= 0x20 && code != 0x7f && !(0x80..=0x9f).contains(&code)) {
                index += 1;
                continue;
            }
            if index > printable {
                self.write(&input[printable..index]);
            }
            printable = index + 1;
            if code == 0x0a {
                self.newline();
            } else if code == 0x0d {
                self.col = 0;
            } else if code == 0x08 {
                self.col = self.col.saturating_sub(1);
            } else if code == ESC {
                match escape_length(input, index) {
                    None => {
                        let fragment = &input[index..];
                        if fragment.len() <= MAX_PENDING_ESCAPE {
                            return fragment.to_vec();
                        }
                        // Guarda o introdutor (e um possível começo de ST) para a carga longa continuar oculta.
                        if is_string_introducer(fragment[1]) {
                            let mut out = fragment[..2].to_vec();
                            if fragment.last() == Some(&ESC) {
                                out.push(ESC);
                            }
                            return out;
                        }
                        return Vec::new();
                    }
                    Some(length) => {
                        self.escape(&input[index..index + length]);
                        index += length - 1;
                        printable = index + 1;
                    }
                }
            }
            index += 1;
        }
        if let Some(&last) = input.last() {
            if (0xD800..=0xDBFF).contains(&last) {
                if input.len() - 1 > printable {
                    self.write(&input[printable..input.len() - 1]);
                }
                return vec![last];
            }
        }
        if input.len() > printable {
            self.write(&input[printable..]);
        }
        Vec::new()
    }
}

fn index_of(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(hay.len()));
    }
    if from >= hay.len() {
        return None;
    }
    hay[from..].windows(needle.len()).position(|w| w == needle).map(|p| p + from)
}

fn index_of_unit(hay: &[u16], c: u16, from: usize) -> Option<usize> {
    hay.get(from..)?.iter().position(|x| *x == c).map(|p| p + from)
}

/// O estilo ativo em `index` e onde um corte ali pode começar com segurança.
fn style_at(text: &[u16], index: usize) -> (usize, Units) {
    let line_start = if index == 0 { 0 } else { text[..index].iter().rposition(|c| *c == b'\n' as u16).map_or(0, |p| p + 1) };
    let csi = [ESC, b'[' as u16];
    let mut prefix: Units = Vec::new();
    let mut cursor = line_start;
    while cursor < index {
        let Some(found) = index_of(text, &csi, cursor).filter(|f| *f < index) else { break };
        let Some(end) = index_of_unit(text, b'm' as u16, found) else { break };
        if end >= index {
            return (end + 1, text[found..=end].to_vec());
        }
        prefix = text[found..=end].to_vec();
        cursor = end + 1;
    }
    if prefix == sgr("") {
        prefix.clear();
    }
    (index, prefix)
}

/// Guarda os últimos `max_chars`, preferindo começar numa linha nova.
pub fn terminal_output_tail(text: &[u16], max_chars: usize) -> (Units, bool) {
    if text.len() <= max_chars {
        return (text.to_vec(), false);
    }
    let mut start = text.len() - max_chars;
    if let Some(newline) = index_of_unit(text, b'\n' as u16, start) {
        // Larga a primeira linha parcial, salvo se isso descartar a maior parte da cauda.
        if ((newline - start) as f64) < max_chars as f64 / 4.0 {
            return (text[newline + 1..].to_vec(), true);
        }
    }
    // Corte dentro da linha: nunca parte um escape e mantém a cor em vigor.
    let (s, prefix) = style_at(text, start);
    start = s;
    // Nunca começa num surrogate baixo solto.
    if text.get(start).is_some_and(|c| (0xDC00..=0xDFFF).contains(c)) {
        start += 1;
    }
    let mut out = prefix;
    out.extend_from_slice(&text[start.min(text.len())..]);
    (out, true)
}

/// `terminal_output_tail` da concatenação das partes, mantida em partes.
fn terminal_output_tail_parts(parts: Vec<Units>, max_chars: usize) -> (Vec<Units>, bool) {
    let total: usize = parts.iter().map(Vec::len).sum();
    if total <= max_chars {
        return (parts, false);
    }
    let start = total - max_chars;
    let mut offset = 0;
    for (index, part) in parts.iter().enumerate() {
        if offset + part.len() > start {
            if let Some(newline) = index_of_unit(part, b'\n' as u16, start.saturating_sub(offset)) {
                if (offset + newline - start) as f64 >= max_chars as f64 / 4.0 {
                    break;
                }
                let mut out = vec![part[newline + 1..].to_vec()];
                out.extend(parts[index + 1..].iter().cloned());
                return (out, true);
            }
        }
        offset += part.len();
    }
    let joined: Units = parts.concat();
    (vec![terminal_output_tail(&joined, max_chars).0], true)
}

pub fn append_terminal_output(state: &TerminalOutputState, chunk: &[u16], max_chars: usize) -> TerminalOutputState {
    let mut input = state.pending.clone();
    input.extend_from_slice(chunk);
    if input.is_empty() {
        return state.clone();
    }
    let mut t = Terminal::new(&state.screen, max_chars);
    let pending = t.feed(&input);
    let mut truncated = state.truncated;
    let mut window_chars: usize = t.lines.iter().map(|l| line_length(l)).sum();
    while window_chars > max_chars && t.row > 0 {
        window_chars -= t.scroll_out();
    }
    // Linhas abaixo de um cursor que subiu não podem rolar para fora: guardam só o fim.
    if window_chars > max_chars {
        let mut budget = max_chars as i64;
        for row in 0..=t.row {
            budget -= line_length(&t.lines[row]) as i64;
        }
        for row in t.row + 1..t.lines.len() {
            let length = line_length(&t.lines[row]);
            let keep = budget.clamp(0, length as i64) as usize;
            if keep < length {
                truncated = true;
                let mut runs = t.lines[row].clone();
                let removed = trim_line_start(&mut runs, length - keep);
                t.lines[row] = runs;
                if let Some((r, c)) = t.saved {
                    if r == row {
                        t.saved = Some((r, c.saturating_sub(removed)));
                    }
                }
            }
            budget -= line_length(&t.lines[row]) as i64;
        }
    }
    if t.dropped {
        truncated = true;
    }
    let (settled, settled_trunc) = terminal_output_tail_parts(vec![t.settled_head.clone(), t.settled_tail.clone()], max_chars);
    let mut window: Units = Vec::new();
    for (i, l) in t.lines.iter().enumerate() {
        if i > 0 {
            window.push(b'\n' as u16);
        }
        window.extend(serialize_line(l));
    }
    let mut todas = settled.clone();
    todas.push(window);
    let (tail, tail_trunc) = terminal_output_tail_parts(todas, max_chars);
    let mut it = settled.into_iter();
    TerminalOutputState {
        text: tail.concat(),
        truncated: truncated || settled_trunc || tail_trunc,
        pending,
        screen: TerminalScreen {
            settled: (it.next().unwrap_or_default(), it.next().unwrap_or_default()),
            lines: t.lines,
            row: t.row,
            col: t.col,
            pen: t.pen,
            saved: t.saved,
        },
    }
}

/// Atalho com texto Rust e o limite padrão.
pub fn append_terminal_output_str(state: &TerminalOutputState, chunk: &str) -> TerminalOutputState {
    append_terminal_output(state, &u(chunk), TERMINAL_OUTPUT_TAIL_CHARS)
}

/// Reconstrói o estado do zero (cursor, estilo e escape pendente) para os pedaços seguintes
/// darem o mesmo resultado.
pub fn terminal_output_resume_text(state: &TerminalOutputState) -> Units {
    let screen = &state.screen;
    let last_row = screen.lines.len() - 1;
    // Os movimentos são relativos à última linha, e quem vê só tem as linhas de `text`.
    let mut reachable = 0usize;
    let mut cursor = 0usize;
    while reachable < LIVE_LINES - 1 {
        let Some(newline) = index_of_unit(&state.text, b'\n' as u16, cursor) else { break };
        reachable += 1;
        cursor = newline + 1;
    }
    let up = |row: usize| (last_row - row).min(reachable);
    let go_to = |row: usize, col: usize| {
        let mut s = String::new();
        if up(row) > 0 {
            s.push_str(&format!("\u{1b}[{}A", up(row)));
        }
        s.push_str(&format!("\u{1b}[{}G", col + 1));
        s
    };
    let mut suffix = String::new();
    if let Some((r, c)) = screen.saved {
        suffix.push_str(&go_to(r, c));
        suffix.push_str("\u{1b}7");
        if up(r) > 0 {
            suffix.push_str(&format!("\u{1b}[{}B", up(r)));
        }
    }
    if screen.saved.is_some() || screen.row < last_row || screen.col != line_width(&screen.lines[screen.row]) {
        suffix.push_str(&go_to(screen.row, screen.col));
    }
    let mut out = state.text.clone();
    out.extend(u(&suffix));
    if !screen.pen.is_empty() {
        out.extend(sgr(&screen.pen));
    }
    out.extend_from_slice(&state.pending);
    out
}

pub fn normalize_terminal_output(text: &str, max_chars: usize) -> (String, bool) {
    let state = append_terminal_output(&TerminalOutputState::empty(), &u(text), max_chars);
    (state.text_string(), state.truncated)
}

// ------------------------------------------------------------------ spans

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerminalSpanStyle {
    pub color: Option<String>,
    pub background_color: Option<String>,
    /// `fontWeight: "600"`.
    pub bold: bool,
    pub opacity: Option<f64>,
    pub italic: bool,
    pub text_decoration_line: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalSpan {
    pub text: String,
    pub style: Option<TerminalSpanStyle>,
}

pub const TERMINAL_PALETTE_DARK: [&str; 16] = [
    "#3b4048", "#f47067", "#57ab5a", "#c69026", "#539bf5", "#b083f0", "#39c5cf", "#adbac7", "#768390", "#ff938a", "#6bc46d", "#daaa3f", "#6cb6ff",
    "#dcbdfb", "#56d4dd", "#cdd9e5",
];
pub const TERMINAL_PALETTE_LIGHT: [&str; 16] = [
    "#24292f", "#cf222e", "#116329", "#7d4e00", "#0550ae", "#8250df", "#1b7c83", "#6e7781", "#57606a", "#a40e26", "#1a7f37", "#633c01", "#0969da",
    "#6639ba", "#3192aa", "#8c959f",
];

fn xterm_color(index: i64, palette: &[&str]) -> String {
    if (0..16).contains(&index) {
        return palette[index as usize].to_string();
    }
    if index >= 232 {
        let level = 8 + (index - 232) * 10;
        return format!("rgb({level},{level},{level})");
    }
    let cube = index - 16;
    let ch = |v: i64| if v == 0 { 0 } else { 55 + v * 40 };
    format!("rgb({},{},{})", ch(cube.div_euclid(36)), ch(cube.div_euclid(6) % 6), ch(cube % 6))
}

fn resolve_color(code: &str, base: f64, palette: &[&str]) -> Option<String> {
    let parts: Vec<f64> = code.split(';').map(js_number).collect();
    let head = parts[0];
    if head == base + 8.0 {
        if parts.get(1) == Some(&5.0) {
            return Some(xterm_color(parts[2] as i64, palette));
        }
        let p = |i: usize| parts.get(i).map(|v| n(*v)).unwrap_or_else(|| "undefined".into());
        return Some(format!("rgb({},{},{})", p(2), p(3), p(4)));
    }
    if head >= base && head <= base + 7.0 {
        return palette.get((head - base) as usize).map(|s| s.to_string());
    }
    if head >= base + 60.0 && head <= base + 67.0 {
        return palette.get((head - base - 52.0) as usize).map(|s| s.to_string());
    }
    None
}

type Rgb = (f64, f64, f64);

fn parse_css_color(color: &str) -> Option<Rgb> {
    if color.starts_with('#') && color.len() == 7 {
        let h = |o: usize| u8::from_str_radix(&color[o..o + 2], 16).map(f64::from).unwrap_or(f64::NAN);
        return Some((h(1), h(3), h(5)));
    }
    let inner = color.strip_prefix("rgb(")?.strip_suffix(')')?;
    let v: Vec<&str> = inner.split(',').collect();
    if v.len() != 3 || !v.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    Some((v[0].parse().ok()?, v[1].parse().ok()?, v[2].parse().ok()?))
}

fn luminance((r, g, b): Rgb) -> f64 {
    let ch = |v: f64| {
        let s = v / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
}

fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn span_style(pen: &str, palette: &[&str]) -> Option<TerminalSpanStyle> {
    if pen.is_empty() {
        return None;
    }
    let a = parse_pen(pen);
    let mut color = if a.fg.is_empty() { None } else { resolve_color(&a.fg, 30.0, palette) };
    let mut background = if a.bg.is_empty() { None } else { resolve_color(&a.bg, 40.0, palette) };
    if a.inverse {
        let novo_bg = color.clone().or_else(|| Some(palette[7].to_string()));
        color = background;
        background = novo_bg;
    }
    // Selos como "PASS" no verde contam com a paleta do terminal: o texto continua legível.
    if let Some(bg) = &background {
        if let Some(bgc) = parse_css_color(bg) {
            let fg = color.as_deref().and_then(parse_css_color);
            if fg.map_or(true, |f| contrast_ratio(f, bgc) < 3.0) {
                color = Some(if luminance(bgc) > 0.3 { "#1f2328".into() } else { "#ffffff".into() });
            }
        }
    }
    let decoration = match (a.underline, a.strike) {
        (true, true) => Some("underline line-through"),
        (true, false) => Some("underline"),
        (false, true) => Some("line-through"),
        _ => None,
    };
    Some(TerminalSpanStyle {
        color,
        background_color: background,
        bold: a.bold,
        opacity: a.dim.then_some(0.65),
        italic: a.italic,
        text_decoration_line: decoration,
    })
}

/// Limita os trechos com estilo a `max_spans` e emite o resto como um trecho simples.
pub fn terminal_output_spans(text: &str, palette: &[&str], max_spans: usize) -> Vec<TerminalSpan> {
    let mut spans: Vec<TerminalSpan> = Vec::new();
    let mut styles: HashMap<String, Option<TerminalSpanStyle>> = HashMap::new();
    let mut pen = String::new();
    let mut cursor = 0usize;
    let push = |spans: &mut Vec<TerminalSpan>, styles: &mut HashMap<String, Option<TerminalSpanStyle>>, pen: &str, cursor: usize, end: usize| {
        if end <= cursor {
            return;
        }
        let style = styles.entry(pen.to_string()).or_insert_with(|| span_style(pen, palette)).clone();
        spans.push(TerminalSpan { text: text[cursor..end].to_string(), style });
    };
    while cursor < text.len() {
        let Some(escape) = text[cursor..].find("\u{1b}[").map(|p| p + cursor) else { break };
        if spans.len() >= max_spans {
            break;
        }
        push(&mut spans, &mut styles, &pen, cursor, escape);
        let Some(end) = text[escape..].find('m').map(|p| p + escape) else { break };
        let params = &text[escape + 2..end];
        pen = if params == "0" { String::new() } else { params.strip_prefix("0;").unwrap_or(params).to_string() };
        cursor = end + 1;
    }
    if cursor < text.len() {
        if spans.len() >= max_spans {
            spans.push(TerminalSpan { text: terminal_output_plain_text(&text[cursor..]), style: None });
        } else {
            push(&mut spans, &mut styles, &pen, cursor, text.len());
        }
    }
    spans
}

/// Tira os SGR (`ESC[...m` só com dígitos, `;` e `:`).
pub fn terminal_output_plain_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(p) = rest.find("\u{1b}[") {
        let after = &rest[p + 2..];
        let k = after.find(|c: char| !(c.is_ascii_digit() || c == ';' || c == ':')).unwrap_or(after.len());
        if after[k..].starts_with('m') {
            out.push_str(&rest[..p]);
            rest = &after[k + 1..];
        } else {
            out.push_str(&rest[..p + 2]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

// ------------------------------------------------------------------ client-runtime/state/commandOutput

/// A saída de uma linha de comando como o cliente a guarda.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandOutputView {
    pub output: TerminalOutputState,
    /// Falso quando o comando terminou e `output` é final.
    pub running: bool,
}

impl CommandOutputView {
    pub fn empty() -> Self {
        Self { output: TerminalOutputState::empty(), running: true }
    }
}

/// Quadro de saída (`OrchestrationV2CommandOutputFrame`): `replace` traz a cauda inteira; `append`
/// é texto cru de terminal normalizado com as mesmas regras.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandOutputFrame {
    pub replace: bool,
    pub text: String,
    pub truncated: bool,
    pub running: bool,
}

pub fn apply_command_output_frame(view: &CommandOutputView, frame: &CommandOutputFrame) -> CommandOutputView {
    let mut base = if frame.replace { TerminalOutputState::empty() } else { view.output.clone() };
    base.truncated = base.truncated || frame.truncated;
    CommandOutputView { output: append_terminal_output(&base, &u(&frame.text), TERMINAL_OUTPUT_TAIL_CHARS), running: frame.running }
}
