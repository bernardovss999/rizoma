//! O diff de uma chamada de ferramenta que mudou arquivo (`file_change`), sem ler o repositório:
//! trechos soltos ganham cabeçalho, conteúdo de arquivo criado ou apagado vira um diff inteiro,
//! patches completos ficam como vieram, caminhos absolutos dentro do workspace viram relativos
//! (só nos cabeçalhos) e a marca de corte do transporte sai do texto.
//!
//! Portions adapted from t3code (`apps/web/src/lib/toolCallDiff.ts`), Copyright (c) 2026 T3 Tools
//! Inc., MIT. As regex do T3 viraram casadores manuais.

use crate::contratos::conteudo_diff::{ler_patch, resolve_file_diff_path};

/// Uma mudança registrada (`changes[i]`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MudancaArquivo {
    /// `add`, `delete`, `update`…
    pub operation: String,
    pub path: String,
    pub old_path: Option<String>,
}

/// O item `file_change` no recorte que o diff lê.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemMudanca {
    pub file_name: String,
    pub diff_str: Option<String>,
    pub changes: Option<Vec<MudancaArquivo>>,
    pub old_str: Option<String>,
    pub new_str: Option<String>,
}

/// O resultado: o patch, os conteúdos registrados (quando não há diff) e se algo veio cortado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffFerramenta {
    pub patch: Option<String>,
    pub content: Vec<(String, String)>,
    pub truncated: bool,
}

pub const ROTULO_ANTES: &str = "Conteúdo registrado antes";
pub const ROTULO_DEPOIS: &str = "Conteúdo registrado depois";
const SUFIXO_CORTE: &str = "\n… output truncated for transport";

fn json(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

fn tool_call_patch(item: &ItemMudanca, diff: Option<&str>) -> Option<String> {
    let patch = diff?;
    if patch.is_empty() {
        return Some(String::new());
    }
    let change = item.changes.as_ref().and_then(|c| c.first());
    let op = change.map(|c| c.operation.as_str());
    let bruto = op == Some("add") || op == Some("delete");
    let mut patch = patch.to_string();
    if patch.starts_with("diff --git ") || patch.starts_with("--- ") {
        if !bruto {
            return Some(patch);
        }
        let arquivos = ler_patch(&patch);
        let registradas = item.changes.as_deref().unwrap_or(&[]);
        let completo = !arquivos.is_empty()
            && arquivos.iter().all(|f| {
                let caminho = resolve_file_diff_path(f).replace('\\', "/");
                !f.hunks.is_empty()
                    && registradas.iter().any(|r| {
                        let rp = r.path.replace('\\', "/");
                        let lado = match r.operation.as_str() {
                            "add" => f.deletion_lines.is_empty(),
                            "delete" => f.addition_lines.is_empty(),
                            _ => true,
                        };
                        lado && (rp == caminho || rp.ends_with(&format!("/{caminho}")))
                    })
            });
        if completo {
            return Some(patch);
        }
    }
    // O Codex pode registrar o conteúdo do arquivo criado/apagado ou trechos soltos.
    if bruto || !patch.trim_start().starts_with("@@ ") {
        if !bruto {
            return Some(patch);
        }
        let mut linhas: Vec<&str> = patch.split('\n').collect();
        let final_nl = patch.ends_with('\n');
        if final_nl {
            linhas.pop();
        }
        let added = op == Some("add");
        let faixa = format!("1,{}", linhas.len());
        let sinal = if added { "+" } else { "-" };
        let corpo: Vec<String> = linhas.iter().map(|l| format!("{sinal}{l}")).collect();
        patch = format!(
            "@@ -{} +{} @@\n{}\n{}",
            if added { "0,0" } else { &faixa },
            if added { &faixa } else { "0,0" },
            corpo.join("\n"),
            if final_nl { "" } else { "\\ No newline at end of file\n" }
        );
    }
    let antigo = change.and_then(|c| c.old_path.clone()).unwrap_or_else(|| item.file_name.clone());
    let novo = change.map(|c| c.path.clone()).unwrap_or_else(|| item.file_name.clone());
    let antes = if op == Some("add") { "/dev/null".to_string() } else { json(&format!("a/{antigo}")) };
    let depois = if op == Some("delete") { "/dev/null".to_string() } else { json(&format!("b/{novo}")) };
    Some(format!(
        "diff --git {} {}\n--- {antes}\n+++ {depois}\n{}",
        json(&format!("a/{antigo}")),
        json(&format!("b/{novo}")),
        patch.trim_start()
    ))
}

struct Raiz {
    windows: bool,
    segmentos: Vec<String>,
}

fn eh_sep(c: char, windows: bool) -> bool {
    c == '/' || (windows && c == '\\')
}

impl Raiz {
    /// Casa a raiz no começo de `s` (seguida de separador); devolve o resto.
    fn casa<'s>(&self, s: &'s str) -> Option<&'s str> {
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        let sep = |i: &mut usize| {
            let ini = *i;
            while *i < c.len() && eh_sep(c[*i], self.windows) {
                *i += 1;
            }
            *i > ini
        };
        for (k, seg) in self.segmentos.iter().enumerate() {
            if k > 0 && !sep(&mut i) {
                return None;
            }
            for ch in seg.chars() {
                if !self.windows && ch == '\\' {
                    // No POSIX a barra invertida é do nome; o cabeçalho entre aspas a dobra.
                    if c.get(i) != Some(&'\\') {
                        return None;
                    }
                    i += 1;
                    if c.get(i) == Some(&'\\') {
                        i += 1;
                    }
                    continue;
                }
                let ok = match c.get(i) {
                    Some(x) if self.windows => x.to_lowercase().eq(ch.to_lowercase()),
                    Some(x) => *x == ch,
                    None => false,
                };
                if !ok {
                    return None;
                }
                i += 1;
            }
        }
        if !sep(&mut i) {
            return None;
        }
        let byte: usize = c[..i].iter().map(|x| x.len_utf8()).sum();
        Some(&s[byte..])
    }

    /// `relative`: tira a raiz logo depois de `"` e `a/`/`b/` opcionais.
    fn relativo(&self, nome: &str) -> String {
        let aspas = nome.starts_with('"');
        let tentativas: Vec<(usize, usize)> = {
            let q = if aspas { 1 } else { 0 };
            let resto = &nome[q..];
            let ab = if resto.starts_with("a/") || resto.starts_with("b/") { 2 } else { 0 };
            let mut v = vec![(q, ab)];
            if ab > 0 {
                v.push((q, 0));
            }
            if q > 0 {
                v.push((0, 0));
            }
            v
        };
        for (q, ab) in tentativas {
            let prefixo = &nome[..q + ab];
            if let Some(resto) = self.casa(&nome[q + ab..]) {
                return format!("{prefixo}{resto}");
            }
        }
        nome.to_string()
    }
}

/// Separa os nomes de `diff --git A B` como o leitor do Pierre (um nome com espaço fica inteiro).
fn nomes_diff_git(resto: &str) -> Option<(&str, &str)> {
    let fim_aspas = |s: &str| -> Option<usize> {
        let b = s.as_bytes();
        let mut i = 1;
        while i < b.len() {
            match b[i] {
                b'\\' => i += 2,
                b'"' => return Some(i + 1),
                _ => i += 1,
            }
        }
        None
    };
    let segundo_ok = |s: &str| -> bool {
        if s.starts_with("\"b/") {
            fim_aspas(s) == Some(s.len())
        } else {
            s.starts_with("b/") && s.len() > 2
        }
    };
    if resto.starts_with("\"a/") {
        let f = fim_aspas(resto)?;
        let (a, b) = resto.split_at(f);
        let b = b.strip_prefix(' ')?;
        return segundo_ok(b).then_some((a, b));
    }
    if !resto.starts_with("a/") {
        return None;
    }
    // `a\/.+?` preguiçoso: o primeiro espaço depois do qual o resto é um segundo nome.
    for (i, ch) in resto.char_indices().skip(3) {
        if ch == ' ' && segundo_ok(&resto[i + 1..]) {
            return Some((&resto[..i], &resto[i + 1..]));
        }
    }
    None
}

/// `relativeHeaderPaths`: só os cabeçalhos (do início ou de um `diff --git` até o primeiro trecho).
fn relative_header_paths(patch: Option<String>, workspace_root: Option<&str>) -> Option<String> {
    let raiz = workspace_root.unwrap_or("");
    let b = raiz.as_bytes();
    let windows = (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || raiz.starts_with("\\\\");
    let patch = patch?;
    // `split(/[\\/]+/)` (Windows) ou `split(/\/+/)`: uma sequência de separadores conta como um, então
    // só o começo pode dar segmento vazio (o fim vazio sai logo abaixo).
    let partes: Vec<&str> = if windows { raiz.split(['\\', '/']).collect() } else { raiz.split('/').collect() };
    let mut segmentos: Vec<String> = partes.iter().enumerate().filter(|(k, s)| *k == 0 || !s.is_empty()).map(|(_, s)| s.to_string()).collect();
    if partes.len() > 1 && partes.last().is_some_and(|s| s.is_empty()) {
        segmentos.push(String::new());
    }
    while segmentos.last().is_some_and(|s| s.is_empty()) {
        segmentos.pop();
    }
    if !segmentos.iter().any(|s| !s.is_empty()) {
        return Some(patch);
    }
    let r = Raiz { windows, segmentos };
    let mut cabecalho = true;
    let linhas: Vec<String> = patch
        .split('\n')
        .map(|l| {
            if let Some(resto) = l.strip_prefix("diff --git ") {
                cabecalho = true;
                return match nomes_diff_git(resto) {
                    Some((a, b)) => format!("diff --git {} {}", r.relativo(a), r.relativo(b)),
                    None => l.to_string(),
                };
            }
            if l.starts_with("@@") {
                cabecalho = false;
            }
            if cabecalho {
                for marca in ["---", "+++"] {
                    if let Some(depois) = l.strip_prefix(marca) {
                        let esp: usize = depois.chars().take_while(|c| c.is_whitespace()).map(char::len_utf8).sum();
                        if esp > 0 {
                            return format!("{marca}{}{}", &depois[..esp], r.relativo(&depois[esp..]));
                        }
                    }
                }
            }
            l.to_string()
        })
        .collect();
    Some(linhas.join("\n"))
}

fn texto_registrado(v: Option<&str>) -> (Option<String>, bool) {
    match v {
        Some(t) if t.ends_with(SUFIXO_CORTE) => (Some(t[..t.len() - SUFIXO_CORTE.len()].to_string()), true),
        Some(t) => (Some(t.to_string()), false),
        None => (None, false),
    }
}

/// `toolCallDiff`.
pub fn tool_call_diff(item: &ItemMudanca, workspace_root: Option<&str>) -> DiffFerramenta {
    let (diff, d_corte) = texto_registrado(item.diff_str.as_deref());
    let op = item.changes.as_ref().and_then(|c| c.first()).map(|c| c.operation.as_str());
    let vazio = if diff.as_deref() == Some("") { Some("") } else { None };
    let (antes, a_corte) = texto_registrado(item.old_str.as_deref().or(if op == Some("delete") { vazio } else { None }));
    let (depois, n_corte) = texto_registrado(item.new_str.as_deref().or(if op == Some("add") { vazio } else { None }));
    let content = if diff.as_deref().is_some_and(|d| !d.trim().is_empty()) {
        Vec::new()
    } else {
        [(ROTULO_ANTES, antes), (ROTULO_DEPOIS, depois)].into_iter().filter_map(|(r, t)| t.map(|t| (r.to_string(), t))).collect()
    };
    DiffFerramenta { patch: relative_header_paths(tool_call_patch(item, diff.as_deref()), workspace_root), content, truncated: d_corte || a_corte || n_corte }
}
