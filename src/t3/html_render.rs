//! Respostas visuais (`docs/user/html-renders.md` do t3code): quando o agente responde com uma página HTML completa
//! (gráfico, tabela, diagrama, mockup), o Rizoma guarda a página num arquivo da conversa e abre no navegador, a
//! partir de um botão no bloco de código. Aqui só o que é decidido por código: reconhecer a página e dar nome ao
//! arquivo. Nada é executado dentro do Rizoma.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use std::path::{Path, PathBuf};

/// O bloco de código é uma página HTML completa para abrir? Exige a linguagem `html` e `<html` ou `<!doctype`,
/// ou ao menos `<body`: um trecho de marcação solto não vira página.
pub fn is_page(lang: &str, code: &str) -> bool {
    if !lang.trim().eq_ignore_ascii_case("html") {
        return false;
    }
    let head = code.trim_start().chars().take(4000).collect::<String>().to_lowercase();
    head.starts_with("<!doctype html") || head.contains("<html") || head.contains("<body")
}

/// Um nome de arquivo seguro para a página: `<conversa>-<n>.html`, sem caracteres que o Windows recusa.
pub fn file_name(thread_id: &str, n: usize) -> String {
    let clean: String = thread_id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let clean = clean.trim_matches('_');
    format!("{}-{n}.html", if clean.is_empty() { "pagina" } else { clean })
}

/// A página com a codificação declarada, para os acentos abrirem certo mesmo sem `<meta charset>`.
pub fn with_charset(code: &str) -> String {
    let lower = code.to_ascii_lowercase();
    if lower.contains("charset") {
        return code.to_owned();
    }
    match lower.find("<head>") {
        Some(at) => format!("{}<meta charset=\"utf-8\">{}", &code[..at + 6], &code[at + 6..]),
        None => format!("<meta charset=\"utf-8\">\n{code}"),
    }
}

/// Grava a página em `dir` e devolve o caminho.
pub fn write_page(dir: &Path, thread_id: &str, n: usize, code: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(file_name(thread_id, n));
    std::fs::write(&path, with_charset(code))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_pagina_html_completa_abre() {
        assert!(is_page("html", "<!DOCTYPE html><html><body>oi</body></html>"));
        assert!(is_page("HTML", "\n  <html lang=\"pt-BR\"><body></body></html>"));
        assert!(is_page("html", "<body><h1>Gráfico</h1></body>"));
        assert!(!is_page("html", "<div>trecho solto</div>"));
        assert!(!is_page("css", "<html></html>"));
        assert!(!is_page("", "<html></html>"));
    }

    #[test]
    fn nome_do_arquivo_e_seguro() {
        assert_eq!(file_name("t-12:34/ab", 2), "t-12_34_ab-2.html");
        assert_eq!(file_name("..", 1), "pagina-1.html");
    }

    #[test]
    fn declara_utf8_so_quando_falta_e_grava_o_arquivo() {
        assert_eq!(with_charset("<meta charset=\"utf-8\"><p>ok</p>"), "<meta charset=\"utf-8\"><p>ok</p>");
        assert_eq!(with_charset("<html><head><title>x</title></head></html>"), "<html><head><meta charset=\"utf-8\"><title>x</title></head></html>");
        assert!(with_charset("<p>ação</p>").starts_with("<meta charset=\"utf-8\">"));
        let dir = std::env::temp_dir().join(format!("rizoma-html-{}", std::process::id()));
        let path = write_page(&dir, "t1", 1, "<html><body>ação</body></html>").unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("ação"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
