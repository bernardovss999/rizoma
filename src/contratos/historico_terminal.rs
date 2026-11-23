//! Histórico retido de um terminal para repetir num emulador novo (T3
//! `packages/client-runtime/src/state/terminalOutput.ts`, com `terminalSequenceStateAfter`,
//! `terminalSequenceEnd` e `retainedTerminalHistory` de `packages/contracts/src/terminal.ts`).
//!
//! A saída fica em pedaços de até 16 KiB (UTF-8), com deslocamentos em unidades UTF-16 como no
//! T3. Cortar o começo para caber no orçamento guarda o estado do analisador de sequências no
//! primeiro pedaço retido, para a repetição pular o resto de uma sequência cortada. Limpar a tela
//! anexa o apagamento sem despejar a saída que negociou os modos do programa.

use crate::contratos::saida_terminal::Units;

pub const TERMINAL_SEQUENCE_GROUND: u32 = 0;
const SEQ_ESCAPE: u32 = 1;
const SEQ_ESCAPE_INTERMEDIATE: u32 = 2;
const SEQ_CSI: u32 = 3;
const SEQ_DCS: u32 = 4;
const SEQ_SOS_PM_APC: u32 = 5;
const SEQ_OSC: u32 = 6;
pub const DEFAULT_TERMINAL_CHUNK_BYTES: usize = 16 * 1024;
pub const MAX_TERMINAL_OUTPUT_CHUNKS: usize = 1_024;

fn next_state(state: u32, unit: u16) -> u32 {
    let unit = unit as u32;
    if unit == 0x1b {
        return SEQ_ESCAPE;
    }
    if state == TERMINAL_SEQUENCE_GROUND || unit == 0x18 || unit == 0x1a {
        return TERMINAL_SEQUENCE_GROUND;
    }
    let mut mode = state & 7;
    if unit < 0x80 {
        return match mode {
            SEQ_ESCAPE => {
                if unit < 0x20 || unit == 0x7f {
                    mode
                } else if unit < 0x30 {
                    SEQ_ESCAPE_INTERMEDIATE
                } else if unit == 0x5b {
                    SEQ_CSI
                } else if unit == 0x5d {
                    SEQ_OSC
                } else if unit == 0x50 {
                    SEQ_DCS
                } else if unit == 0x58 || unit == 0x5e || unit == 0x5f {
                    SEQ_SOS_PM_APC
                } else {
                    TERMINAL_SEQUENCE_GROUND
                }
            }
            SEQ_ESCAPE_INTERMEDIATE => if unit >= 0x30 && unit != 0x7f { TERMINAL_SEQUENCE_GROUND } else { mode },
            SEQ_CSI => if unit >= 0x40 && unit != 0x7f { TERMINAL_SEQUENCE_GROUND } else { mode },
            SEQ_OSC => if unit == 0x07 { TERMINAL_SEQUENCE_GROUND } else { mode },
            _ => mode,
        };
    }
    if mode == SEQ_OSC {
        return mode;
    }
    if (0xd800..=0xdbff).contains(&unit) {
        return mode | (unit << 3);
    }
    let mut cp = unit;
    if (0xdc00..=0xdfff).contains(&unit) {
        if state < 8 {
            return mode;
        }
        cp = 0x10000 + (((state >> 3) - 0xd800) << 10) + (unit - 0xdc00);
    }
    // Fora do repouso e do OSC o analisador lê bytes UTF-8: um byte de continuação 0x80-0x9F age como C1.
    let mut shift: i32 = if cp > 0xffff { 12 } else if cp > 0x7ff { 6 } else { 0 };
    while shift >= 0 {
        let byte = 0x80 | ((cp >> shift) & 0x3f);
        shift -= 6;
        if byte >= 0xa0 {
            continue;
        }
        if byte == 0x9d {
            return SEQ_OSC;
        }
        if byte == 0x90 {
            mode = SEQ_DCS;
        } else if byte == 0x9b {
            mode = SEQ_CSI;
        } else if byte == 0x98 || byte >= 0x9e {
            mode = SEQ_SOS_PM_APC;
        } else {
            return TERMINAL_SEQUENCE_GROUND;
        }
    }
    mode
}

/// Estado do analisador depois de `text[start..end]`, para um terminal que entrou em `state`.
pub fn terminal_sequence_state_after(mut state: u32, text: &[u16], mut start: usize, end: usize) -> u32 {
    if end <= start {
        return state;
    }
    // ESC entra no estado de escape de qualquer estado: só importa o que vem depois do último.
    if let Some(esc) = text[..end].iter().rposition(|u| *u == 0x1b) {
        if esc >= start {
            state = SEQ_ESCAPE;
            start = esc + 1;
        }
    }
    let mut i = start;
    while i < end && state != TERMINAL_SEQUENCE_GROUND {
        state = next_state(state, text[i]);
        i += 1;
    }
    state
}

/// Onde em `text` um terminal que entrou em `state` volta ao repouso.
pub fn terminal_sequence_end(mut state: u32, text: &[u16]) -> usize {
    let mut i = 0;
    while state != TERMINAL_SEQUENCE_GROUND && i < text.len() {
        state = next_state(state, text[i]);
        i += 1;
    }
    i
}


/// Os últimos `max_bytes` de UTF-8, começando num ponto de código e fora de qualquer sequência cortada.
pub fn retained_terminal_history(history: &str, max_bytes: usize) -> String {
    if max_bytes == 0 {
        return String::new();
    }
    if history.len() <= max_bytes {
        return history.to_string();
    }
    let mut start = history.len() - max_bytes;
    while !history.is_char_boundary(start) {
        start += 1;
    }
    let retained = &history[start..];
    let hu: Units = history.encode_utf16().collect();
    let ru: Units = retained.encode_utf16().collect();
    let state = terminal_sequence_state_after(TERMINAL_SEQUENCE_GROUND, &hu, 0, hu.len() - ru.len());
    String::from_utf16_lossy(&ru[terminal_sequence_end(state, &ru)..])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputChunk {
    pub start_offset: usize,
    pub data: Units,
    pub byte_length: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TerminalHistory {
    pub generation: u64,
    pub chunks: Vec<OutputChunk>,
    pub retained_bytes: usize,
    pub reset_version: u64,
    pub next_offset: usize,
    /// Estado do analisador na primeira unidade retida.
    pub sequence_state: u32,
    /// Pedaços antes deste deslocamento são repetidos ao emulador mas não são mais texto exibido.
    pub text_start_offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub generation: u64,
    pub reset_version: u64,
    pub offset: usize,
    pub sequence_state: u32,
}

/// Cursor inicial: geração e versão -1 (nunca leu nada).
pub fn initial_cursor() -> Cursor {
    Cursor { generation: u64::MAX, reset_version: u64::MAX, offset: 0, sequence_state: TERMINAL_SEQUENCE_GROUND }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    None(Cursor),
    Reset(String, Cursor),
    Append(String, Cursor),
}

fn split_by_utf8(data: &str, max_bytes: usize) -> Vec<String> {
    if data.is_empty() {
        return Vec::new();
    }
    if data.len() <= max_bytes {
        return vec![data.to_string()];
    }
    let mut out = Vec::new();
    let mut offset = 0;
    while offset < data.len() {
        let mut end = (offset + max_bytes).min(data.len());
        while end < data.len() && !data.is_char_boundary(end) {
            end -= 1;
        }
        // Orçamento menor que um ponto de código ainda avança: inclui o ponto inteiro.
        if end == offset {
            end = (offset + max_bytes).min(data.len());
            while end < data.len() && !data.is_char_boundary(end) {
                end += 1;
            }
        }
        out.push(data[offset..end].to_string());
        offset = end;
    }
    out
}

fn split_output_chunks(data: &str, first_offset: usize, max_chunk_bytes: usize) -> (Vec<OutputChunk>, usize, usize) {
    let mut next = first_offset;
    let mut bytes = 0;
    let chunks = split_by_utf8(data, max_chunk_bytes)
        .into_iter()
        .map(|c| {
            let units: Units = c.encode_utf16().collect();
            let chunk = OutputChunk { start_offset: next, byte_length: c.len(), data: units };
            next += chunk.data.len();
            bytes += chunk.byte_length;
            chunk
        })
        .collect();
    (chunks, next, bytes)
}

fn compact(chunks: Vec<OutputChunk>) -> Vec<OutputChunk> {
    let mut out: Vec<OutputChunk> = Vec::new();
    for c in chunks {
        if let Some(p) = out.last_mut() {
            if p.start_offset + p.data.len() == c.start_offset && p.byte_length + c.byte_length <= DEFAULT_TERMINAL_CHUNK_BYTES {
                p.data.extend_from_slice(&c.data);
                p.byte_length += c.byte_length;
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn trim_chunk_start(chunk: &OutputChunk, bytes_to_drop: usize) -> OutputChunk {
    let mut offset = 0;
    let mut dropped = 0;
    while dropped < bytes_to_drop && offset < chunk.data.len() {
        let a = chunk.data[offset] as u32;
        let par = (0xd800..0xdc00).contains(&a) && chunk.data.get(offset + 1).is_some_and(|b| (0xdc00..0xe000).contains(b));
        let cp = if par { 0x10000 + ((a - 0xd800) << 10) + (chunk.data[offset + 1] as u32 - 0xdc00) } else { a };
        dropped += if cp <= 0x7f { 1 } else if cp <= 0x7ff { 2 } else if cp <= 0xffff { 3 } else { 4 };
        offset += if par { 2 } else { 1 };
    }
    OutputChunk { start_offset: chunk.start_offset + offset, data: chunk.data[offset..].to_vec(), byte_length: chunk.byte_length - dropped.min(chunk.byte_length) }
}

pub fn append_output(current: &TerminalHistory, data: &str, max_buffer_bytes: i64) -> TerminalHistory {
    if data.is_empty() {
        return current.clone();
    }
    let units = data.encode_utf16().count();
    if max_buffer_bytes <= 0 {
        return TerminalHistory {
            chunks: Vec::new(),
            retained_bytes: 0,
            reset_version: current.reset_version + 1,
            next_offset: current.next_offset + units,
            sequence_state: TERMINAL_SEQUENCE_GROUND,
            ..current.clone()
        };
    }
    let max = max_buffer_bytes as usize;
    let (novos, next_offset, bytes) = split_output_chunks(data, current.next_offset, DEFAULT_TERMINAL_CHUNK_BYTES.min(max.max(1)));
    let mut chunks: Vec<OutputChunk> = current.chunks.iter().cloned().chain(novos).collect();
    let mut retained = current.retained_bytes + bytes;
    let mut state = current.sequence_state;
    let mut first = 0;
    while retained > max && first < chunks.len() {
        let c = chunks[first].clone();
        let drop = retained - max;
        if drop < c.byte_length {
            let trimmed = trim_chunk_start(&c, drop);
            state = terminal_sequence_state_after(state, &c.data, 0, c.data.len() - trimmed.data.len());
            retained -= c.byte_length - trimmed.byte_length;
            if trimmed.byte_length > 0 {
                chunks[first] = trimmed;
            } else {
                first += 1;
            }
            break;
        }
        state = terminal_sequence_state_after(state, &c.data, 0, c.data.len());
        retained -= c.byte_length;
        first += 1;
    }
    let mut kept: Vec<OutputChunk> = chunks.split_off(first);
    if kept.len() > MAX_TERMINAL_OUTPUT_CHUNKS {
        kept = compact(kept);
        let excess = kept.len().saturating_sub(MAX_TERMINAL_OUTPUT_CHUNKS);
        for c in &kept[..excess] {
            state = terminal_sequence_state_after(state, &c.data, 0, c.data.len());
            retained -= c.byte_length;
        }
        kept.drain(..excess);
    }
    TerminalHistory { chunks: kept, retained_bytes: retained, next_offset, sequence_state: state, ..current.clone() }
}

pub fn reset_output(current: &TerminalHistory, data: &str, max_buffer_bytes: i64) -> TerminalHistory {
    let retained = retained_terminal_history(data, max_buffer_bytes.max(0) as usize);
    let (chunks, next_offset, bytes) = split_output_chunks(&retained, 0, DEFAULT_TERMINAL_CHUNK_BYTES.min((max_buffer_bytes.max(1)) as usize));
    TerminalHistory {
        generation: current.generation,
        chunks,
        retained_bytes: bytes,
        reset_version: current.reset_version + 1,
        next_offset,
        sequence_state: TERMINAL_SEQUENCE_GROUND,
        text_start_offset: 0,
    }
}

/// Apaga só tela e histórico rolado; um reset completo perderia os modos do programa.
pub const CLEAR_TERMINAL_TEXT: &str = "\u{1b}[H\u{1b}[2J\u{1b}[3J";

/// A saída anterior continua retida, para uma repetição desde o começo restaurar os modos.
pub fn clear_output(current: &TerminalHistory, max_buffer_bytes: i64) -> TerminalHistory {
    let orcamento = if max_buffer_bytes <= 0 { max_buffer_bytes } else { max_buffer_bytes.max((current.retained_bytes + CLEAR_TERMINAL_TEXT.len()) as i64) };
    let cleared = append_output(current, CLEAR_TERMINAL_TEXT, orcamento);
    TerminalHistory { text_start_offset: cleared.next_offset, ..cleared }
}

fn joined(h: &TerminalHistory) -> Units {
    h.chunks.iter().flat_map(|c| c.data.iter().copied()).collect()
}

/// Tudo o que um emulador novo repete: a saída retida, de fora de qualquer sequência.
pub fn terminal_output_replay(h: &TerminalHistory) -> String {
    let t = joined(h);
    String::from_utf16_lossy(&t[terminal_sequence_end(h.sequence_state, &t)..])
}

/// A saída como texto, para superfícies que não interpretam escapes.
pub fn terminal_output_text(h: &TerminalHistory) -> String {
    let t = joined(h);
    let first = h.chunks.first().map_or(h.next_offset, |c| c.start_offset);
    let start = terminal_sequence_end(h.sequence_state, &t).max(h.text_start_offset.saturating_sub(first));
    String::from_utf16_lossy(&t[start.min(t.len())..])
}

pub fn read_terminal_output_update(h: &TerminalHistory, cursor: &Cursor) -> Update {
    let pos = |state: u32| Cursor { generation: h.generation, reset_version: h.reset_version, offset: h.next_offset, sequence_state: state };
    let first = h.chunks.first().map_or(h.next_offset, |c| c.start_offset);
    if cursor.generation != h.generation || cursor.reset_version != h.reset_version || cursor.offset < first {
        let t = joined(h);
        let start = terminal_sequence_end(h.sequence_state, &t);
        return Update::Reset(String::from_utf16_lossy(&t[start..]), pos(terminal_sequence_state_after(h.sequence_state, &t, 0, start)));
    }
    // Acréscimos e compactação preservam a ordem: os não lidos formam um sufixo.
    let mut first_unread = h.chunks.len();
    while first_unread > 0 {
        let c = &h.chunks[first_unread - 1];
        if c.start_offset + c.data.len() <= cursor.offset {
            break;
        }
        first_unread -= 1;
    }
    let t: Units = h.chunks[first_unread..].iter().flat_map(|c| c.data[cursor.offset.saturating_sub(c.start_offset).min(c.data.len())..].iter().copied()).collect();
    let start = terminal_sequence_end(cursor.sequence_state, &t);
    let next = pos(terminal_sequence_state_after(cursor.sequence_state, &t, 0, start));
    if start == t.len() {
        Update::None(next)
    } else {
        Update::Append(String::from_utf16_lossy(&t[start..]), next)
    }
}
