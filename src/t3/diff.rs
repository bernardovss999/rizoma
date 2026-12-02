//! Diff do que o agente mudou: leitura do `git diff` unificado, árvore de arquivos compactada com as somas de cada
//! pasta, rótulo `+12 -3` e o estado do git (branch, à frente/atrás, arquivos sujos).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `apps/web/src/lib/turnDiffTree.ts` (árvore, ordenação numérica sem diferenciar maiúsculas e acentos, compactação
//!   de cadeias de uma pasta só, somas por pasta) e `turnDiffTree.test.ts` (casos dos testes abaixo);
//! - `apps/web/src/components/chat/DiffStatLabel.tsx` e `DiffStatLabel.test.ts` (`formatCompactDiffCount`);
//! - `apps/web/src/components/chat/ChangedFilesTree.tsx` e `DiffPanel.tsx` (o que a tela mostra de cada arquivo);
//! - `packages/client-runtime/src/state/vcsStatusRevalidation.ts` (branch, à frente/atrás e arquivos sujos).
//! O t3code lê o diff com a biblioteca `@pierre/diffs`; aqui o leitor do formato unificado foi escrito do zero.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
    path::Path,
    process::{Command, Stdio},
};

use crate::local::hidden;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Add,
    Del,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// A linha `@@ -a,b +c,d @@ contexto` inteira.
    pub header: String,
    pub old_start: u32,
    pub old_len: u32,
    pub new_start: u32,
    pub new_len: u32,
    /// O que vem depois do segundo `@@` (em geral a função ou a seção).
    pub section: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiff {
    /// `None` quando o arquivo é novo.
    pub old_path: Option<String>,
    /// `None` quando o arquivo foi apagado.
    pub new_path: Option<String>,
    pub status: FileStatus,
    pub binary: bool,
    pub hunks: Vec<Hunk>,
    pub additions: u32,
    pub deletions: u32,
}

impl FileDiff {
    /// O caminho que a tela mostra: o novo, ou o antigo se o arquivo foi apagado.
    pub fn path(&self) -> &str {
        self.new_path.as_deref().or(self.old_path.as_deref()).unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stat {
    pub additions: u32,
    pub deletions: u32,
}

impl Stat {
    pub fn is_zero(&self) -> bool {
        self.additions == 0 && self.deletions == 0
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Leitura do diff unificado
// ---------------------------------------------------------------------------------------------------------------------

mod unificado;
pub use unificado::{parse_unified, total};

// ---------------------------------------------------------------------------------------------------------------------
// Rótulo +12 -3
// ---------------------------------------------------------------------------------------------------------------------

fn compact_unit(value: f64, suffix: &str) -> String {
    if value < 10.0 {
        let text = format!("{:.1}", value);
        format!("{}{suffix}", text.strip_suffix(".0").unwrap_or(&text))
    } else {
        format!("{}{suffix}", value.round() as u64)
    }
}

/// `formatCompactDiffCount` do t3code: 999, 1.2k, 12k, 1m, 1b.
pub fn compact_count(value: u64) -> String {
    if value < 1000 {
        value.to_string()
    } else if value < 999_500 {
        compact_unit(value as f64 / 1000.0, "k")
    } else if value < 999_500_000 {
        compact_unit(value as f64 / 1_000_000.0, "m")
    } else {
        compact_unit(value as f64 / 1_000_000_000.0, "b")
    }
}

/// `+12 -3`, com números compactos.
pub fn stat_label(additions: u64, deletions: u64) -> String {
    format!("+{} -{}", compact_count(additions), compact_count(deletions))
}

// ---------------------------------------------------------------------------------------------------------------------
// Árvore de arquivos
// ---------------------------------------------------------------------------------------------------------------------

mod arvore;
mod git;
pub use arvore::*;
pub use git::*;

// ---------------------------------------------------------------------------------------------------------------------
// git status
// ---------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests;
