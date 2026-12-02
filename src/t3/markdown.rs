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

mod blocos;
use blocos::*;

// ---------------------------------------------------------------------------------------------------------------------
// Trechos (inline) e cache
// ---------------------------------------------------------------------------------------------------------------------

mod inline;
pub use inline::parse_inline;
mod cache;
pub use cache::parse_cached;
#[cfg(test)]
pub use cache::{parse_cache_tamanho, parse_misses, parse_trechos_lidos};

#[cfg(test)]
mod tests;
