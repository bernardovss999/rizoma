//! Tour do guia de revisão de PR (T3 `packages/client-runtime/src/reviewGuideTour.ts`).
//!
//! Linhas numeradas dos dois lados a partir do diff, o recorte de um trecho (com as linhas
//! substituídas junto), o patch de volta de um recorte (um bloco por bloco de origem), o conteúdo
//! antigo sintético para expandir o contexto e as notas com letras (A, B, ...). O T3 lê o patch com
//! `@pierre/diffs`; aqui há um leitor mínimo com o mesmo formato (linhas guardam o fim de linha).

use std::collections::BTreeMap;

use crate::contratos::guia_revisao::{Excerpt, Side, Stop};

/// Um pedaço do bloco: contexto, ou uma troca (remoções seguidas de adições).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HunkContent {
    Context { lines: usize, addition_line_index: usize, deletion_line_index: usize },
    Change { deletions: usize, additions: usize, addition_line_index: usize, deletion_line_index: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub deletion_start: u32,
    pub addition_start: u32,
    pub hunk_content: Vec<HunkContent>,
    /// O lado antigo termina sem fim de linha (`\ No newline at end of file`).
    pub no_eof_deletions: bool,
    pub no_eof_additions: bool,
}

/// `FileDiffMetadata` (o que o tour lê dele).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDiff {
    pub name: String,
    pub prev_name: String,
    pub hunks: Vec<Hunk>,
    pub addition_lines: Vec<String>,
    pub deletion_lines: Vec<String>,
}

fn linhas_com_fim(texto: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut ini = 0;
    for (i, c) in texto.char_indices() {
        if c == '\n' {
            out.push(&texto[ini..=i]);
            ini = i + 1;
        }
    }
    if ini < texto.len() {
        out.push(&texto[ini..]);
    }
    out
}

fn ler_cabecalho(linha: &str) -> Option<(u32, u32)> {
    let resto = linha.strip_prefix("@@ -")?;
    let (velho, resto) = resto.split_once(" +")?;
    let (novo, _) = resto.split_once(" @@")?;
    let inicio = |s: &str| s.split(',').next()?.trim().parse::<u32>().ok();
    Some((inicio(velho)?, inicio(novo)?))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ultima {
    Nenhuma,
    Contexto,
    Remocao,
    Adicao,
}

/// Lê o primeiro arquivo de um patch unificado.
pub fn parse_patch_file(patch: &str) -> Option<FileDiff> {
    let mut f = FileDiff::default();
    let mut atual: Option<Hunk> = None;
    let mut ultima = Ultima::Nenhuma;
    let mut viu_arquivo = false;
    for linha in linhas_com_fim(patch) {
        let sem_fim = linha.trim_end_matches(['\n', '\r']);
        if let Some(resto) = sem_fim.strip_prefix("diff --git ") {
            if viu_arquivo {
                break;
            }
            viu_arquivo = true;
            if let Some((a, b)) = resto.split_once(" b/") {
                f.prev_name = a.trim_start_matches("a/").to_string();
                f.name = b.to_string();
            }
            continue;
        }
        if atual.is_none() && (sem_fim.starts_with("--- ") || sem_fim.starts_with("+++ ")) {
            continue;
        }
        if sem_fim.starts_with("@@ ") {
            if let Some(h) = atual.take() {
                f.hunks.push(h);
            }
            let (d, a) = ler_cabecalho(sem_fim)?;
            atual = Some(Hunk { deletion_start: d, addition_start: a, hunk_content: Vec::new(), no_eof_deletions: false, no_eof_additions: false });
            ultima = Ultima::Nenhuma;
            continue;
        }
        let Some(h) = atual.as_mut() else { continue };
        if sem_fim.starts_with('\\') {
            let tirar = |v: &mut Vec<String>| {
                if let Some(u) = v.last_mut() {
                    if u.ends_with('\n') {
                        u.pop();
                    }
                }
            };
            match ultima {
                Ultima::Contexto => {
                    tirar(&mut f.addition_lines);
                    tirar(&mut f.deletion_lines);
                    h.no_eof_additions = true;
                    h.no_eof_deletions = true;
                }
                Ultima::Remocao => {
                    tirar(&mut f.deletion_lines);
                    h.no_eof_deletions = true;
                }
                Ultima::Adicao => {
                    tirar(&mut f.addition_lines);
                    h.no_eof_additions = true;
                }
                Ultima::Nenhuma => {}
            }
            continue;
        }
        let (tipo, texto) = match linha.chars().next() {
            Some(c @ (' ' | '-' | '+')) => (c, linha[1..].to_string()),
            _ => continue,
        };
        let (ai, di) = (f.addition_lines.len(), f.deletion_lines.len());
        match tipo {
            ' ' => {
                match h.hunk_content.last_mut() {
                    Some(HunkContent::Context { lines, .. }) => *lines += 1,
                    _ => h.hunk_content.push(HunkContent::Context { lines: 1, addition_line_index: ai, deletion_line_index: di }),
                }
                f.addition_lines.push(texto.clone());
                f.deletion_lines.push(texto);
                ultima = Ultima::Contexto;
            }
            '-' => {
                match h.hunk_content.last_mut() {
                    Some(HunkContent::Change { deletions, additions: 0, .. }) => *deletions += 1,
                    _ => h.hunk_content.push(HunkContent::Change { deletions: 1, additions: 0, addition_line_index: ai, deletion_line_index: di }),
                }
                f.deletion_lines.push(texto);
                ultima = Ultima::Remocao;
            }
            _ => {
                match h.hunk_content.last_mut() {
                    Some(HunkContent::Change { additions, .. }) => *additions += 1,
                    _ => h.hunk_content.push(HunkContent::Change { deletions: 0, additions: 1, addition_line_index: ai, deletion_line_index: di }),
                }
                f.addition_lines.push(texto);
                ultima = Ultima::Adicao;
            }
        }
    }
    if let Some(h) = atual {
        f.hunks.push(h);
    }
    viu_arquivo.then_some(f)
}

/// `stepTourPosition`.
pub fn step_tour_position(current: usize, delta: i32, stop_count: usize) -> usize {
    let alvo = current as i64 + delta as i64;
    alvo.min(stop_count as i64 - 1).max(0) as usize
}

/// `stopFilePaths`: os arquivos da parada, sem repetir, trechos primeiro.
pub fn stop_file_paths(stop: &Stop) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in stop.excerpts.iter().map(|e| &e.path).chain(stop.files.iter().map(|f| &f.path)) {
        if !out.contains(p) {
            out.push(p.clone());
        }
    }
    out
}

/// `stopSubline`.
pub fn stop_subline(stop: &Stop) -> String {
    match stop_file_paths(stop).len() {
        0 => "Context, no code".into(),
        1 => "1 file".into(),
        n => format!("{n} files"),
    }
}

fn marcador(i: usize) -> String {
    if i < 26 {
        ((b'A' + i as u8) as char).to_string()
    } else {
        (i + 1).to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Context,
    Addition,
    Deletion,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffRow {
    pub kind: RowKind,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub old_at: u32,
    pub new_at: u32,
    pub text: String,
    pub hunk: usize,
}

/// `fileDiffRows`.
pub fn file_diff_rows(file: &FileDiff) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    let linha = |v: &Vec<String>, i: usize| v.get(i).cloned().unwrap_or_default();
    for (hi, h) in file.hunks.iter().enumerate() {
        let (mut old_at, mut new_at) = (h.deletion_start, h.addition_start);
        for c in &h.hunk_content {
            match *c {
                HunkContent::Context { lines, addition_line_index, .. } => {
                    for o in 0..lines {
                        rows.push(DiffRow { kind: RowKind::Context, old_line: Some(old_at), new_line: Some(new_at), old_at, new_at, text: linha(&file.addition_lines, addition_line_index + o), hunk: hi });
                        old_at += 1;
                        new_at += 1;
                    }
                }
                HunkContent::Change { deletions, additions, addition_line_index, deletion_line_index } => {
                    for o in 0..deletions {
                        rows.push(DiffRow { kind: RowKind::Deletion, old_line: Some(old_at), new_line: None, old_at, new_at, text: linha(&file.deletion_lines, deletion_line_index + o), hunk: hi });
                        old_at += 1;
                    }
                    for o in 0..additions {
                        rows.push(DiffRow { kind: RowKind::Addition, old_line: None, new_line: Some(new_at), old_at, new_at, text: linha(&file.addition_lines, addition_line_index + o), hunk: hi });
                        new_at += 1;
                    }
                }
            }
        }
    }
    rows
}

/// `excerptRows`: as linhas do trecho; um trecho que começa numa adição leva as remoções que ela substitui.
pub fn excerpt_rows(rows: &[DiffRow], side: Side, start: u32, end: u32) -> Vec<DiffRow> {
    let linha = |r: &DiffRow| if side == Side::New { r.new_line } else { r.old_line };
    let dentro = |r: &DiffRow| linha(r).is_some_and(|l| l >= start && l <= end);
    let Some(mut first) = rows.iter().position(dentro) else { return Vec::new() };
    let mut last = rows.iter().rposition(dentro).unwrap_or(first);
    if side == Side::New && rows[first].kind == RowKind::Addition {
        while first > 0 && rows[first - 1].kind == RowKind::Deletion && rows[first - 1].hunk == rows[first].hunk {
            first -= 1;
        }
    }
    if side == Side::Old && rows[last].kind == RowKind::Deletion {
        while last + 1 < rows.len() && rows[last + 1].kind == RowKind::Addition && rows[last + 1].hunk == rows[last].hunk {
            last += 1;
        }
    }
    rows[first..=last].to_vec()
}

/// `excerptRows` com um trecho do guia.
pub fn excerpt_rows_for(rows: &[DiffRow], excerpt: &Excerpt) -> Vec<DiffRow> {
    excerpt_rows(rows, excerpt.side, excerpt.start, excerpt.end)
}

/// `rowsToPatch`: um bloco por bloco de origem; o lado vazio nomeia a linha anterior (`-9,0`).
pub fn rows_to_patch(path: &str, previous_path: &str, rows: &[DiffRow]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut lines = vec![format!("diff --git a/{previous_path} b/{path}"), format!("--- a/{previous_path}"), format!("+++ b/{path}")];
    let mut start = 0;
    while start < rows.len() {
        let mut end = start;
        while end + 1 < rows.len() && rows[end + 1].hunk == rows[start].hunk {
            end += 1;
        }
        let grupo = &rows[start..=end];
        let head = &grupo[0];
        let old_count = grupo.iter().filter(|r| r.old_line.is_some()).count();
        let new_count = grupo.iter().filter(|r| r.new_line.is_some()).count();
        let old_start = if old_count == 0 { head.old_at.saturating_sub(1) } else { head.old_at };
        let new_start = if new_count == 0 { head.new_at.saturating_sub(1) } else { head.new_at };
        lines.push(format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@"));
        for r in grupo {
            let prefixo = match r.kind {
                RowKind::Context => ' ',
                RowKind::Addition => '+',
                RowKind::Deletion => '-',
            };
            lines.push(format!("{prefixo}{}", r.text.strip_suffix('\n').unwrap_or(&r.text)));
            if !r.text.ends_with('\n') {
                lines.push("\\ No newline at end of file".into());
            }
        }
        start = end + 1;
    }
    format!("{}\n", lines.join("\n"))
}

/// `excerptExpansionOldContents`: o arquivo antigo sintético que concorda com o novo fora do trecho;
/// `None` quando o trecho atravessa blocos.
pub fn excerpt_expansion_old_contents(new_contents: &str, rows: &[DiffRow]) -> Option<String> {
    let head = rows.first()?;
    if rows.iter().any(|r| r.hunk != head.hunk) {
        return None;
    }
    let new_lines = linhas_com_fim(new_contents);
    let before = (head.new_at as usize).saturating_sub(1);
    let new_count = rows.iter().filter(|r| r.new_line.is_some()).count();
    let old_before = (head.old_at as usize).saturating_sub(1);
    let prefix: Vec<&str> = new_lines.iter().take(before).copied().collect();
    let mut out: Vec<String> = if old_before >= prefix.len() {
        let mut v: Vec<String> = std::iter::repeat_n("\n".to_string(), old_before - prefix.len()).collect();
        v.extend(prefix.iter().map(|s| s.to_string()));
        v
    } else {
        prefix[prefix.len() - old_before..].iter().map(|s| s.to_string()).collect()
    };
    let mut old_rows: Vec<String> = rows.iter().filter(|r| r.old_line.is_some()).map(|r| r.text.clone()).collect();
    let suffix: Vec<&str> = new_lines.iter().skip(before + new_count).copied().collect();
    if !suffix.is_empty() && old_rows.last().is_some_and(|t| !t.ends_with('\n')) {
        old_rows.push("\n".into());
    }
    out.extend(old_rows);
    out.extend(suffix.iter().map(|s| s.to_string()));
    Some(out.concat())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotaComLetra {
    pub marker: String,
    pub title: String,
    pub path: String,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarcadoresDaLinha {
    pub line: u32,
    /// (letra, título)
    pub markers: Vec<(String, String)>,
}

/// `letterStopNotes`: cada nota ganha uma letra; por trecho, as letras das notas que caem nele, por linha.
pub fn letter_stop_notes(stop: &Stop) -> (Vec<NotaComLetra>, Vec<Vec<MarcadoresDaLinha>>) {
    let lettered: Vec<NotaComLetra> = stop.notes.iter().enumerate().map(|(i, n)| NotaComLetra { marker: marcador(i), title: n.title.clone(), path: n.path.clone(), line: n.line }).collect();
    let by_excerpt = stop
        .excerpts
        .iter()
        .map(|e| {
            // Ordem de inserção, como o Map do T3.
            let mut ordem: Vec<u32> = Vec::new();
            let mut linhas: BTreeMap<u32, Vec<(String, String)>> = BTreeMap::new();
            for n in &lettered {
                if n.path != e.path || n.line < e.start || n.line > e.end {
                    continue;
                }
                if !linhas.contains_key(&n.line) {
                    ordem.push(n.line);
                }
                linhas.entry(n.line).or_default().push((n.marker.clone(), n.title.clone()));
            }
            ordem.into_iter().map(|l| MarcadoresDaLinha { line: l, markers: linhas.remove(&l).unwrap_or_default() }).collect()
        })
        .collect();
    (lettered, by_excerpt)
}
