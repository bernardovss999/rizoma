//! Realce de sintaxe dos blocos de código (`HighlightedCodeLines.tsx` / `MarkdownCodeBlock.tsx` do t3code), com um
//! tokenizador leve em vez do Shiki. Só classifica trechos; a cor (tons de cinza) é escolhida na interface.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/lib/syntaxHighlighting.ts).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tom {
    Normal,
    Palavra,
    Texto,
    Numero,
    Comentario,
    Tipo,
    Pontuacao,
    Adicao,
    Remocao,
    Cabecalho,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Familia {
    Sem,
    C,
    Hash,
    Sql,
    Diff,
    Marca,
}

fn familia(lang: &str) -> (Familia, &'static [&'static str]) {
    const RUST: &[&str] = &["fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "trait", "for", "while", "loop", "if", "else", "match", "return", "self", "Self", "crate", "const", "static", "async", "await", "move", "where", "as", "in", "ref", "type", "unsafe", "dyn", "true", "false", "break", "continue"];
    const JS: &[&str] = &["function", "const", "let", "var", "return", "if", "else", "for", "while", "import", "from", "export", "default", "class", "extends", "new", "this", "async", "await", "try", "catch", "throw", "typeof", "interface", "type", "enum", "implements", "switch", "case", "break", "continue", "true", "false", "null", "undefined", "of", "in", "as", "readonly", "public", "private", "static"];
    const PY: &[&str] = &["def", "class", "return", "if", "elif", "else", "for", "while", "import", "from", "as", "with", "try", "except", "finally", "raise", "lambda", "yield", "pass", "break", "continue", "None", "True", "False", "and", "or", "not", "in", "is", "async", "await", "self"];
    const SH: &[&str] = &["if", "then", "else", "elif", "fi", "for", "do", "done", "while", "case", "esac", "function", "export", "local", "return", "echo", "cd", "set", "in", "source", "exit", "true", "false"];
    const GO: &[&str] = &["func", "package", "import", "var", "const", "type", "struct", "interface", "return", "if", "else", "for", "range", "switch", "case", "go", "defer", "chan", "map", "select", "nil", "true", "false", "break", "continue"];
    const CFAM: &[&str] = &["int", "char", "void", "return", "if", "else", "for", "while", "struct", "class", "public", "private", "static", "const", "new", "null", "true", "false", "using", "namespace", "include", "switch", "case", "break", "continue", "enum", "try", "catch", "throw", "final", "override", "string", "bool"];
    const SQL: &[&str] = &["select", "from", "where", "insert", "into", "update", "delete", "create", "table", "alter", "drop", "join", "left", "right", "inner", "outer", "on", "group", "by", "order", "limit", "values", "set", "and", "or", "not", "null", "as", "having", "distinct", "index", "primary", "key"];
    const DATA: &[&str] = &["true", "false", "null"];
    // T3 #29261: Verilog, SystemVerilog e VHDL.
    const VERILOG: &[&str] = &["module", "endmodule", "input", "output", "inout", "wire", "reg", "logic", "bit", "int", "integer", "always", "always_ff", "always_comb", "always_latch", "assign", "begin", "end", "if", "else", "case", "casez", "casex", "endcase", "default", "posedge", "negedge", "parameter", "localparam", "initial", "function", "endfunction", "task", "endtask", "generate", "endgenerate", "genvar", "for", "while", "typedef", "enum", "struct", "packed", "interface", "endinterface", "package", "endpackage", "import", "return"];
    const VHDL: &[&str] = &["entity", "is", "port", "in", "out", "inout", "buffer", "end", "architecture", "of", "begin", "signal", "variable", "constant", "process", "if", "then", "else", "elsif", "case", "when", "others", "library", "use", "all", "downto", "to", "component", "generic", "map", "type", "subtype", "function", "procedure", "return", "loop", "for", "while", "and", "or", "not", "xor", "rising_edge", "falling_edge", "std_logic", "std_logic_vector", "integer", "boolean"];
    match lang.trim().to_ascii_lowercase().as_str() {
        "rust" | "rs" => (Familia::C, RUST),
        "js" | "jsx" | "javascript" | "ts" | "tsx" | "typescript" | "mjs" | "cjs" => (Familia::C, JS),
        "go" | "golang" => (Familia::C, GO),
        "c" | "cpp" | "c++" | "h" | "hpp" | "java" | "cs" | "csharp" | "kotlin" | "swift" | "php" | "scala" | "dart" => (Familia::C, CFAM),
        "json" | "jsonc" | "json5" => (Familia::C, DATA),
        "css" | "scss" | "less" => (Familia::C, &[]),
        "py" | "python" | "rb" | "ruby" => (Familia::Hash, PY),
        "sh" | "bash" | "zsh" | "shell" | "console" | "powershell" | "ps1" | "pwsh" | "fish" => (Familia::Hash, SH),
        "toml" | "yaml" | "yml" | "ini" | "env" | "dotenv" | "makefile" | "dockerfile" => (Familia::Hash, DATA),
        "sql" | "postgres" | "mysql" | "sqlite" => (Familia::Sql, SQL),
        "verilog" | "v" | "vh" | "systemverilog" | "system-verilog" | "sv" | "svh" => (Familia::C, VERILOG),
        // VHDL não diferencia maiúsculas e comenta com `--`, como o SQL.
        "vhdl" | "vhd" => (Familia::Sql, VHDL),
        "diff" | "patch" => (Familia::Diff, &[]),
        "html" | "xml" | "svg" | "markup" | "vue" | "svelte" => (Familia::Marca, &[]),
        _ => (Familia::Sem, &[]),
    }
}

/// Há realce para esta linguagem?
pub fn conhece(lang: &str) -> bool {
    familia(lang).0 != Familia::Sem
}

/// Cada linha do código como trechos `(tom, texto)`. Concatenar os textos devolve a linha original.
pub fn linhas(lang: &str, code: &str) -> Vec<Vec<(Tom, String)>> {
    let (fam, palavras) = familia(lang);
    let mut em_bloco = false;
    code.lines().map(|linha| match fam {
        Familia::Sem => vec![(Tom::Normal, linha.to_owned())],
        Familia::Diff => vec![(tom_do_diff(linha), linha.to_owned())],
        _ => linha_com_regras(linha, fam, palavras, &mut em_bloco),
    }).collect()
}

/// Tom de uma linha de diff pelo prefixo (`+`, `-`, `@@`, cabeçalhos).
pub fn tom_do_diff(linha: &str) -> Tom {
    if linha.starts_with("+++") || linha.starts_with("---") || linha.starts_with("diff ") || linha.starts_with("index ") {
        Tom::Cabecalho
    } else if linha.starts_with("@@") {
        Tom::Tipo
    } else if linha.starts_with('+') {
        Tom::Adicao
    } else if linha.starts_with('-') {
        Tom::Remocao
    } else {
        Tom::Normal
    }
}

fn empurra(out: &mut Vec<(Tom, String)>, tom: Tom, texto: &str) {
    if texto.is_empty() {
        return;
    }
    if let Some((t, s)) = out.last_mut()
        && *t == tom
    {
        s.push_str(texto);
        return;
    }
    out.push((tom, texto.to_owned()));
}

fn linha_com_regras(linha: &str, fam: Familia, palavras: &[&str], em_bloco: &mut bool) -> Vec<(Tom, String)> {
    let c: Vec<char> = linha.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let sql = fam == Familia::Sql;
    let junta = |a: usize, b: usize| c[a..b].iter().collect::<String>();
    while i < c.len() {
        if *em_bloco {
            let mut j = i;
            while j < c.len() && !(c[j] == '*' && c.get(j + 1) == Some(&'/')) {
                j += 1;
            }
            if j < c.len() {
                *em_bloco = false;
                j += 2;
            }
            empurra(&mut out, Tom::Comentario, &junta(i, j));
            i = j;
            continue;
        }
        let ch = c[i];
        let prox = c.get(i + 1).copied();
        let comentario_linha = match fam {
            Familia::C => ch == '/' && prox == Some('/'),
            Familia::Hash => ch == '#',
            Familia::Sql => ch == '-' && prox == Some('-'),
            _ => false,
        };
        if comentario_linha {
            empurra(&mut out, Tom::Comentario, &junta(i, c.len()));
            return out;
        }
        if fam == Familia::C && ch == '/' && prox == Some('*') {
            *em_bloco = true;
            empurra(&mut out, Tom::Comentario, "/*");
            i += 2;
            continue;
        }
        if fam == Familia::Marca && ch == '<' {
            let mut j = i + 1;
            while j < c.len() && c[j] != '>' {
                j += 1;
            }
            let fim = (j + 1).min(c.len());
            empurra(&mut out, Tom::Palavra, &junta(i, fim));
            i = fim;
            continue;
        }
        if ch == '"' || ch == '\'' || ch == '`' {
            let mut j = i + 1;
            while j < c.len() && c[j] != ch {
                if c[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let fim = (j + 1).min(c.len());
            // Em Rust, 'a (tempo de vida) não fecha: trata como pontuação.
            if ch == '\'' && j >= c.len() {
                empurra(&mut out, Tom::Normal, &junta(i, i + 1));
                i += 1;
                continue;
            }
            empurra(&mut out, Tom::Texto, &junta(i, fim));
            i = fim;
            continue;
        }
        if ch.is_ascii_digit() {
            let mut j = i;
            while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '.' || c[j] == '_') {
                j += 1;
            }
            empurra(&mut out, Tom::Numero, &junta(i, j));
            i = j;
            continue;
        }
        if ch.is_alphabetic() || ch == '_' || (ch == '$' && fam == Familia::Hash) {
            let mut j = i + 1;
            while j < c.len() && (c[j].is_alphanumeric() || c[j] == '_') {
                j += 1;
            }
            let palavra = junta(i, j);
            let chave = if sql { palavra.to_ascii_lowercase() } else { palavra.clone() };
            let tom = if palavras.contains(&chave.as_str()) {
                Tom::Palavra
            } else if palavra.chars().next().is_some_and(|x| x.is_uppercase()) && palavra.len() > 1 && !palavra.chars().all(|x| x.is_uppercase() || x == '_') {
                Tom::Tipo
            } else {
                Tom::Normal
            };
            empurra(&mut out, tom, &palavra);
            i = j;
            continue;
        }
        let tom = if "{}[]()<>=+-*/%&|!?:;,.".contains(ch) { Tom::Pontuacao } else { Tom::Normal };
        empurra(&mut out, tom, &ch.to_string());
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tons(lang: &str, code: &str) -> Vec<(Tom, String)> {
        linhas(lang, code).remove(0)
    }

    #[test]
    fn concatenar_devolve_a_linha_original() {
        for (lang, code) in [("rust", "fn main() { let x = \"a\"; // oi\n}"), ("ts", "const a = `x${y}`; /* c */ b"), ("sql", "SELECT * FROM t -- fim"), ("py", "def f(x): # nota\n  return 1.5")] {
            for (original, linha) in code.lines().zip(linhas(lang, code)) {
                let junto: String = linha.iter().map(|(_, s)| s.as_str()).collect();
                assert_eq!(junto, original, "{lang}");
            }
        }
    }

    #[test]
    fn palavras_chave_texto_numero_e_comentario() {
        let t = tons("rust", "let x = \"a\" + 42; // fim");
        assert!(t.contains(&(Tom::Palavra, "let".into())));
        assert!(t.contains(&(Tom::Texto, "\"a\"".into())));
        assert!(t.contains(&(Tom::Numero, "42".into())));
        assert_eq!(t.last().unwrap(), &(Tom::Comentario, "// fim".into()));
    }

    #[test]
    fn comentario_de_bloco_atravessa_linhas() {
        let l = linhas("js", "a /* x\n y */ b");
        assert_eq!(l[1][0].0, Tom::Comentario);
        assert!(l[1].iter().any(|(t, s)| *t == Tom::Normal && s.trim() == "b"));
    }

    #[test]
    fn diff_colore_pelo_prefixo() {
        let l = linhas("diff", "--- a\n+++ b\n@@ -1 +1 @@\n-velho\n+novo\n igual");
        let t: Vec<Tom> = l.iter().map(|x| x[0].0).collect();
        assert_eq!(t, [Tom::Cabecalho, Tom::Cabecalho, Tom::Tipo, Tom::Remocao, Tom::Adicao, Tom::Normal]);
    }

    #[test]
    fn tempo_de_vida_do_rust_nao_vira_texto_ate_o_fim() {
        let t = tons("rust", "fn f<'a>(x: &'a str) {}");
        assert!(!t.iter().any(|(tom, s)| *tom == Tom::Texto && s.contains("str")));
    }

    #[test]
    fn linguagem_desconhecida_sem_realce() {
        assert!(!conhece("brainfuck"));
        assert_eq!(tons("brainfuck", "+++"), vec![(Tom::Normal, "+++".to_owned())]);
    }
}
