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


// ------------------------------------------------------------------ largura

// ------------------------------------------------------------------ SGR

// ------------------------------------------------------------------ terminal

thread_local! {
    static PEN_TRANSITIONS: std::cell::RefCell<HashMap<String, String>> = std::cell::RefCell::new(HashMap::new());
}

// ------------------------------------------------------------------ spans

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

