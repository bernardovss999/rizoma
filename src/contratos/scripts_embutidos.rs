//! Scripts embutidos num comando de shell do log de trabalho (`python3 -c '...'`, heredoc para um
//! interpretador, `bash -lc "..."` com outro script dentro), com o mapa de cada caractere do script
//! de volta ao texto do comando, para colorir cada um com a gramática da sua linguagem.
//!
//! Portions adapted from t3code (`packages/client-runtime/src/work-log/embeddedScripts.ts`),
//! Copyright (c) 2026 T3 Tools Inc., MIT.
//!
//! O T3 usa o analisador `unbash`; aqui há um leitor mínimo de bash com o que a regra precisa:
//! palavras com aspas simples, duplas e `$'...'`, `$(...)`, crases, `${...}`, `$nome`, heredoc
//! (`<<`, `<<-`, delimitador entre aspas ou não), `<<<`, redirecionamentos com descritor, `&&`,
//! `||`, `|`, `;`, `&`, quebras de linha, comentários e palavras reservadas. Aspas, parênteses ou
//! crases sem fechar contam como erro, e um comando com erro não confia em nada (como no T3).
//! Posições são índices de caractere.

const MAX_DEPTH: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Filho {
    Literal { pos: usize, text: String, value: String },
    Outro { pos: usize, text: String, script: Option<Box<Script>> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Parte {
    Literal { pos: usize, text: String, value: String },
    Simples { pos: usize, value: String },
    Dupla { filhos: Vec<Filho> },
    AnsiC { pos: usize, text: String, value: String },
    Expansao { pos: usize, end: usize, script: Option<Box<Script>> },
    Outro { pos: usize, end: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Palavra {
    text: String,
    value: String,
    partes: Vec<Parte>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Redir {
    Comum { operador: String, fd: Option<u32>, alvo: Option<Palavra> },
    HereString { fd: Option<u32>, alvo: Option<Palavra> },
    HereDoc { fd: Option<u32>, delimitador: String, corpo: (usize, usize) },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Comando {
    palavras: Vec<Palavra>,
    redirs: Vec<Redir>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Script {
    comandos: Vec<Comando>,
    erro: bool,
}

/// `EmbeddedScript`: `starts[i]..ends[i]` cobre a grafia original de `text[i]`, escapes inclusive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptEmbutido {
    pub language: String,
    pub text: String,
    pub starts: Vec<usize>,
    pub ends: Vec<usize>,
}

const RESERVADAS: &[&str] = &["if", "then", "else", "elif", "fi", "do", "done", "while", "until", "for", "in", "case", "esac", "function", "{", "}", "!", "time"];

struct Leitor<'a> {
    c: &'a [char],
    i: usize,
    erro: bool,
}

fn eh_operador(ch: char) -> bool {
    matches!(ch, ';' | '&' | '|' | '(' | ')' | '<' | '>')
}

/// O trecho `a..b` com o resto em branco: o script de dentro guarda as posições do de fora.
fn recorte(c: &[char], a: usize, b: usize) -> Vec<char> {
    c.iter().enumerate().map(|(k, ch)| if k >= a && k < b { *ch } else { ' ' }).collect()
}

fn texto(c: &[char], a: usize, b: usize) -> String {
    c[a..b.min(c.len())].iter().collect()
}

impl<'a> Leitor<'a> {
    fn ve(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }

    /// O fim de `$(...)` a partir do `(`, respeitando aspas; `None` sem fechar.
    fn fim_parenteses(&self, abre: usize) -> Option<usize> {
        let mut nivel = 0usize;
        let mut j = abre;
        while j < self.c.len() {
            match self.c[j] {
                '\\' => j += 1,
                '\'' => {
                    j += 1;
                    while j < self.c.len() && self.c[j] != '\'' {
                        j += 1;
                    }
                }
                '"' => {
                    j += 1;
                    while j < self.c.len() && self.c[j] != '"' {
                        if self.c[j] == '\\' {
                            j += 1;
                        }
                        j += 1;
                    }
                }
                '(' => nivel += 1,
                ')' => {
                    nivel -= 1;
                    if nivel == 0 {
                        return Some(j);
                    }
                }
                _ => {}
            }
            j += 1;
        }
        None
    }

    fn fim_chaves(&self, abre: usize) -> Option<usize> {
        let mut nivel = 0usize;
        for j in abre..self.c.len() {
            match self.c[j] {
                '{' => nivel += 1,
                '}' => {
                    nivel -= 1;
                    if nivel == 0 {
                        return Some(j);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Uma expansão com `$` em `i`: devolve (fim exclusivo, script de `$(...)` quando há).
    fn expansao(&mut self) -> (usize, Option<Box<Script>>, bool) {
        let ini = self.i;
        match self.ve(1) {
            Some('(') if self.ve(2) == Some('(') => match self.fim_parenteses(ini + 1) {
                Some(f) => (f + 1, None, false),
                None => {
                    self.erro = true;
                    (self.c.len(), None, false)
                }
            },
            Some('(') => match self.fim_parenteses(ini + 1) {
                Some(f) => {
                    (f + 1, Some(Box::new(analisa(&recorte(self.c, ini + 2, f)))), true)
                }
                None => {
                    self.erro = true;
                    (self.c.len(), None, true)
                }
            },
            Some('{') => match self.fim_chaves(ini + 1) {
                Some(f) => (f + 1, None, false),
                None => {
                    self.erro = true;
                    (self.c.len(), None, false)
                }
            },
            Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => {
                let mut j = ini + 1;
                while j < self.c.len() && (self.c[j].is_ascii_alphanumeric() || self.c[j] == '_') {
                    j += 1;
                }
                (j, None, false)
            }
            Some(ch) if ch.is_ascii_digit() || "@*#?$!-".contains(ch) => (ini + 2, None, false),
            _ => (ini + 1, None, false),
        }
    }

    fn crase(&mut self) -> (usize, Option<Box<Script>>) {
        let ini = self.i;
        let mut j = ini + 1;
        while j < self.c.len() && self.c[j] != '`' {
            if self.c[j] == '\\' {
                j += 1;
            }
            j += 1;
        }
        if j >= self.c.len() {
            self.erro = true;
            return (self.c.len(), None);
        }
        (j + 1, Some(Box::new(analisa(&recorte(self.c, ini + 1, j)))))
    }

    fn palavra(&mut self) -> Palavra {
        let ini = self.i;
        let mut partes: Vec<Parte> = vec![];
        let mut lit: Option<(usize, String, String)> = None;
        let fecha = |lit: &mut Option<(usize, String, String)>, partes: &mut Vec<Parte>| {
            if let Some((pos, text, value)) = lit.take() {
                partes.push(Parte::Literal { pos, text, value });
            }
        };
        while let Some(ch) = self.ve(0) {
            if ch.is_whitespace() || eh_operador(ch) {
                break;
            }
            match ch {
                '\'' => {
                    fecha(&mut lit, &mut partes);
                    let pos = self.i;
                    let mut j = pos + 1;
                    while j < self.c.len() && self.c[j] != '\'' {
                        j += 1;
                    }
                    if j >= self.c.len() {
                        self.erro = true;
                        self.i = self.c.len();
                        break;
                    }
                    partes.push(Parte::Simples { pos, value: texto(self.c, pos + 1, j) });
                    self.i = j + 1;
                }
                '"' => {
                    fecha(&mut lit, &mut partes);
                    self.i += 1;
                    let mut filhos: Vec<Filho> = vec![];
                    let mut l: Option<(usize, String, String)> = None;
                    let mut fechou = false;
                    while let Some(d) = self.ve(0) {
                        match d {
                            '"' => {
                                fechou = true;
                                self.i += 1;
                                break;
                            }
                            '\\' => {
                                let prox = self.ve(1);
                                let e = l.get_or_insert((self.i, String::new(), String::new()));
                                e.1.push('\\');
                                match prox {
                                    Some(n) if "$`\"\\\n".contains(n) => {
                                        e.1.push(n);
                                        if n != '\n' {
                                            e.2.push(n);
                                        }
                                        self.i += 2;
                                    }
                                    Some(n) => {
                                        e.1.push(n);
                                        e.2.push('\\');
                                        e.2.push(n);
                                        self.i += 2;
                                    }
                                    None => self.i += 1,
                                }
                            }
                            '$' | '`' => {
                                if let Some((pos, text, value)) = l.take() {
                                    filhos.push(Filho::Literal { pos, text, value });
                                }
                                let pos = self.i;
                                let (fim, script) = if d == '$' {
                                    let (f, s, _) = self.expansao();
                                    (f, s)
                                } else {
                                    self.crase()
                                };
                                filhos.push(Filho::Outro { pos, text: texto(self.c, pos, fim), script });
                                self.i = fim;
                            }
                            _ => {
                                let e = l.get_or_insert((self.i, String::new(), String::new()));
                                e.1.push(d);
                                e.2.push(d);
                                self.i += 1;
                            }
                        }
                    }
                    if let Some((pos, text, value)) = l.take() {
                        filhos.push(Filho::Literal { pos, text, value });
                    }
                    if !fechou {
                        self.erro = true;
                    }
                    partes.push(Parte::Dupla { filhos });
                }
                '$' if self.ve(1) == Some('\'') => {
                    fecha(&mut lit, &mut partes);
                    let pos = self.i;
                    let mut j = pos + 2;
                    let mut valor = String::new();
                    while j < self.c.len() && self.c[j] != '\'' {
                        if self.c[j] == '\\' && j + 1 < self.c.len() {
                            let n = self.c[j + 1];
                            valor.push(match n {
                                'n' => '\n',
                                't' => '\t',
                                'r' => '\r',
                                '0' => '\0',
                                'a' => '\u{7}',
                                'e' | 'E' => '\u{1b}',
                                other => other,
                            });
                            if n == 'x' {
                                valor.pop();
                                valor.push('\u{fffd}');
                            }
                            j += 2;
                            continue;
                        }
                        valor.push(self.c[j]);
                        j += 1;
                    }
                    if j >= self.c.len() {
                        self.erro = true;
                        self.i = self.c.len();
                        break;
                    }
                    partes.push(Parte::AnsiC { pos, text: texto(self.c, pos, j + 1), value: valor });
                    self.i = j + 1;
                }
                '$' | '`' => {
                    fecha(&mut lit, &mut partes);
                    let pos = self.i;
                    if ch == '$' {
                        let (fim, script, eh_cmd) = self.expansao();
                        partes.push(if eh_cmd { Parte::Expansao { pos, end: fim, script } } else { Parte::Outro { pos, end: fim } });
                        self.i = fim;
                    } else {
                        let (fim, script) = self.crase();
                        partes.push(Parte::Expansao { pos, end: fim, script });
                        self.i = fim;
                    }
                }
                '\\' => {
                    let e = lit.get_or_insert((self.i, String::new(), String::new()));
                    e.1.push('\\');
                    match self.ve(1) {
                        Some(n) => {
                            e.1.push(n);
                            if n != '\n' {
                                e.2.push(n);
                            }
                            self.i += 2;
                        }
                        None => self.i += 1,
                    }
                }
                _ => {
                    let e = lit.get_or_insert((self.i, String::new(), String::new()));
                    e.1.push(ch);
                    e.2.push(ch);
                    self.i += 1;
                }
            }
        }
        fecha(&mut lit, &mut partes);
        let value = partes
            .iter()
            .map(|p| match p {
                Parte::Literal { value, .. } | Parte::Simples { value, .. } | Parte::AnsiC { value, .. } => value.clone(),
                Parte::Dupla { filhos } => filhos.iter().map(|f| match f {
                    Filho::Literal { value, .. } => value.clone(),
                    Filho::Outro { text, .. } => text.clone(),
                }).collect(),
                Parte::Expansao { pos, end, .. } | Parte::Outro { pos, end } => texto(self.c, *pos, *end),
            })
            .collect();
        Palavra { text: texto(self.c, ini, self.i), value, partes }
    }

    fn pula_brancos(&mut self) {
        while let Some(ch) = self.ve(0) {
            if ch == ' ' || ch == '\t' || ch == '\r' {
                self.i += 1;
            } else if ch == '\\' && self.ve(1) == Some('\n') {
                self.i += 2;
            } else {
                break;
            }
        }
    }
}

/// Lê um script de bash.
fn analisa(c: &[char]) -> Script {
    let mut l = Leitor { c, i: 0, erro: false };
    let mut script = Script::default();
    let mut atual = Comando::default();
    let mut pendentes: Vec<(usize, usize, String, bool)> = vec![]; // (comando, redir, delimitador, tira tabs)
    let mut comandos: Vec<Comando> = vec![];
    let fecha = |atual: &mut Comando, comandos: &mut Vec<Comando>| {
        if !atual.palavras.is_empty() || !atual.redirs.is_empty() {
            comandos.push(std::mem::take(atual));
        }
    };
    loop {
        l.pula_brancos();
        let Some(ch) = l.ve(0) else { break };
        if ch == '#' && (l.i == 0 || l.c[l.i - 1].is_whitespace() || eh_operador(l.c[l.i - 1])) {
            while l.ve(0).is_some_and(|x| x != '\n') {
                l.i += 1;
            }
            continue;
        }
        if ch == '\n' {
            fecha(&mut atual, &mut comandos);
            l.i += 1;
            // Corpos dos heredocs pendentes, na ordem.
            for (ci, ri, delim, tabs) in std::mem::take(&mut pendentes) {
                let corpo_ini = l.i;
                let mut fim_corpo = c.len();
                let mut proximo = c.len();
                let mut j = l.i;
                while j <= c.len() {
                    let fim_linha = (j..c.len()).find(|&k| c[k] == '\n').unwrap_or(c.len());
                    let linha: String = texto(c, j, fim_linha);
                    let comparada = if tabs { linha.trim_start_matches('\t').to_string() } else { linha.clone() };
                    if comparada.trim_end_matches('\r') == delim {
                        fim_corpo = j;
                        proximo = (fim_linha + 1).min(c.len());
                        break;
                    }
                    if fim_linha >= c.len() {
                        break;
                    }
                    j = fim_linha + 1;
                }
                if let Some(Redir::HereDoc { corpo, .. }) = comandos.get_mut(ci).and_then(|cmd| cmd.redirs.get_mut(ri)) {
                    *corpo = (corpo_ini, fim_corpo);
                }
                l.i = proximo;
            }
            continue;
        }
        // Descritor antes de um redirecionamento: dígitos colados em `<` ou `>`.
        let mut k = 0;
        while l.ve(k).is_some_and(|x| x.is_ascii_digit()) {
            k += 1;
        }
        let redir_aqui = matches!(l.ve(k), Some('<') | Some('>')) || (k == 0 && l.ve(0) == Some('&') && l.ve(1) == Some('>'));
        if redir_aqui {
            let fd: Option<u32> = if k > 0 { texto(c, l.i, l.i + k).parse().ok() } else { None };
            l.i += k;
            let resto: String = texto(c, l.i, l.i + 3);
            let op = ["<<<", "<<-", "&>>", "<<", "<>", "<&", ">>", ">|", ">&", "&>", "<", ">"].into_iter().find(|o| resto.starts_with(o)).unwrap_or(">");
            l.i += op.chars().count();
            l.pula_brancos();
            let alvo = l.ve(0).filter(|x| !x.is_whitespace() && !eh_operador(*x)).map(|_| l.palavra());
            match op {
                "<<" | "<<-" => {
                    let delim = alvo.map(|p| p.value).unwrap_or_default();
                    pendentes.push((comandos.len(), atual.redirs.len(), delim.clone(), op == "<<-"));
                    atual.redirs.push(Redir::HereDoc { fd, delimitador: delim, corpo: (c.len(), c.len()) });
                }
                "<<<" => atual.redirs.push(Redir::HereString { fd, alvo }),
                _ => atual.redirs.push(Redir::Comum { operador: op.into(), fd, alvo }),
            }
            continue;
        }
        if eh_operador(ch) {
            fecha(&mut atual, &mut comandos);
            l.i += 1;
            while l.ve(0).is_some_and(|x| matches!(x, '&' | '|' | ';')) {
                l.i += 1;
            }
            continue;
        }
        let p = l.palavra();
        let posicao_de_comando = atual.palavras.is_empty();
        if posicao_de_comando && RESERVADAS.contains(&p.text.as_str()) {
            continue;
        }
        atual.palavras.push(p);
        if l.erro {
            break;
        }
    }
    fecha(&mut atual, &mut comandos);
    // Heredoc sem fim de linha: corpo vazio no fim.
    script.comandos = comandos;
    script.erro = l.erro;
    script
}

struct Interprete {
    language: &'static str,
    inline: fn(&str) -> bool,
    value_options: &'static [&'static str],
    script_file_options: &'static [&'static str],
    stdin: &'static str,
    positional_script: Option<usize>,
    repeatable: bool,
    subcommand: Option<&'static str>,
    ignore_case: bool,
}

const fn base(language: &'static str, inline: fn(&str) -> bool, stdin: &'static str) -> Interprete {
    Interprete { language, inline, value_options: &[], script_file_options: &[], stdin, positional_script: None, repeatable: false, subcommand: None, ignore_case: false }
}

fn shell_inline(f: &str) -> bool {
    f.strip_prefix('-').is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_lowercase()) && r.contains('c'))
}

const SQL_VALUE: &[&str] = &["-d", "-h", "-u", "-U", "--dbname", "--host", "--user", "--username", "-separator", "-nullvalue", "-init"];

fn interprete(nome: &str) -> Option<Interprete> {
    let python = {
        let n = nome.strip_prefix("python");
        let versao_ok = |v: &str| {
            let mut p = v.splitn(2, '.');
            let a = p.next().unwrap_or("");
            let b = p.next();
            !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.is_none_or(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()))
        };
        n.is_some_and(|v| v.is_empty() || versao_ok(v)) || nome == "pypy" || nome == "pypy3" || nome == "py"
    };
    if python {
        return Some(Interprete { value_options: &["-W", "-X"], script_file_options: &["-m"], ..base("python", |f| f == "-c", "without-script-file") });
    }
    let sql = |inline: fn(&str) -> bool| Interprete { value_options: SQL_VALUE, repeatable: true, ..base("sql", inline, "always") };
    Some(match nome {
        "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh" => Interprete { value_options: &["-o", "-O", "--rcfile", "--init-file"], ..base("shellscript", shell_inline, "without-script-file") },
        "fish" => base("fish", |f| f == "-c" || f == "--command", "without-script-file"),
        "node" => Interprete { value_options: &["-r", "--require", "--import", "--loader", "-C", "--conditions"], ..base("javascript", |f| matches!(f, "-e" | "--eval" | "-p" | "--print"), "without-script-file") },
        "bun" => base("typescript", |f| matches!(f, "-e" | "--eval" | "-p" | "--print"), "never"),
        "deno" => Interprete { value_options: &["-c", "--config", "--import-map", "--ext"], subcommand: Some("eval"), ..base("typescript", |_| false, "never") },
        "ruby" => Interprete { value_options: &["-r", "-I", "-C"], ..base("ruby", |f| f == "-e", "without-script-file") },
        "perl" => base("perl", |f| f == "-e" || f == "-E", "without-script-file"),
        "osascript" => Interprete { value_options: &["-l", "-s"], ..base("applescript", |f| f == "-e", "without-script-file") },
        "pwsh" | "powershell" => Interprete {
            value_options: &["-executionpolicy", "-workingdirectory", "-windowstyle"],
            script_file_options: &["-f", "-file", "-encodedcommand"],
            ignore_case: true,
            ..base("powershell", |f| f == "-c" || f == "-command", "never")
        },
        "psql" => Interprete { script_file_options: &["-f", "--file"], ..sql(|f| f == "-c" || f == "--command") },
        "mysql" | "mariadb" => sql(|f| f == "-e" || f == "--execute"),
        "sqlite3" => Interprete { positional_script: Some(1), ..sql(|f| f == "-cmd") },
        "duckdb" => Interprete { script_file_options: &["-f"], positional_script: Some(1), ..sql(|f| f == "-c" || f == "-cmd") },
        _ => return None,
    })
}

fn wrapper(nome: &str) -> Option<&'static [&'static str]> {
    Some(match nome {
        "env" => &["-u", "--unset", "-C", "--chdir"],
        "sudo" => &["-u", "--user", "-g", "--group", "-C", "-D", "--chdir"],
        "nice" => &["-n", "--adjustment"],
        "exec" => &["-a"],
        "nohup" | "command" | "builtin" => &[],
        _ => return None,
    })
}

fn linguagem_do_delimitador(d: &str) -> Option<&'static str> {
    Some(match d.to_lowercase().as_str() {
        "py" | "python" => "python",
        "js" | "javascript" => "javascript",
        "ts" | "typescript" => "typescript",
        "sql" => "sql",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "sh" | "bash" | "shell" => "shellscript",
        "rb" | "ruby" => "ruby",
        "html" => "html",
        "css" => "css",
        "md" | "markdown" => "markdown",
        "xml" => "xml",
        "diff" | "patch" => "diff",
        _ => return None,
    })
}

/// `getFiletypeFromFileName` (o essencial): a linguagem pela extensão, `text` quando não sabe.
pub fn linguagem_do_arquivo(nome: &str) -> &'static str {
    let ext = nome.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "jsx",
        "json" => "json",
        "py" => "python",
        "rb" => "ruby",
        "rs" => "rust",
        "go" => "go",
        "md" => "markdown",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "sh" | "bash" | "zsh" => "shellscript",
        "sql" => "sql",
        "html" | "htm" => "html",
        "css" => "css",
        "xml" => "xml",
        "ps1" => "powershell",
        _ => "text",
    }
}

fn nome_programa(p: &Palavra) -> String {
    let caminho = if p.text.contains('\\') { p.text.trim_start_matches(['"', '\'']).trim_end_matches(['"', '\'']).to_string() } else { p.value.clone() };
    let ultimo = caminho.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    ultimo.strip_suffix(".exe").map(str::to_string).unwrap_or(ultimo)
}

fn eh_atribuicao(v: &str) -> bool {
    let mut c = v.chars();
    c.next().is_some_and(|p| p.is_ascii_alphabetic() || p == '_') && v.split_once('=').is_some_and(|(n, _)| n.chars().all(|x| x.is_ascii_alphanumeric() || x == '_'))
}

fn indice_programa(palavras: &[&Palavra]) -> usize {
    let mut i = 0;
    while i < palavras.len() {
        let Some(opcoes) = wrapper(&nome_programa(palavras[i])) else { return i };
        i += 1;
        let mut fim_opcoes = false;
        while i < palavras.len() {
            let v = &palavras[i].value;
            let opcao = !fim_opcoes && v.starts_with('-');
            if opcao && v == "--" {
                fim_opcoes = true;
            }
            if opcao || eh_atribuicao(v) {
                i += if opcao && opcoes.contains(&v.as_str()) { 2 } else { 1 };
            } else {
                break;
            }
        }
    }
    i
}

/// (palavra do script, se o script está no valor depois de `=`)
fn argumentos_interprete<'p>(it: &Interprete, args: &[&'p Palavra]) -> (Vec<(&'p Palavra, bool)>, bool) {
    let mut posicionais: Vec<&Palavra> = vec![];
    let mut scripts: Vec<(&Palavra, bool)> = vec![];
    let mut fim_opcoes = false;
    let mut de_arquivo = false;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i];
        let flag = if it.ignore_case { arg.value.to_lowercase() } else { arg.value.clone() };
        if !fim_opcoes && flag == "--" {
            fim_opcoes = true;
            i += 1;
            continue;
        }
        if !fim_opcoes && flag.starts_with('-') && flag != "-" {
            let (nome, valor) = if flag.starts_with("--") {
                match flag.split_once('=') {
                    Some((n, v)) => (n.to_string(), Some(v.to_string())),
                    None => (flag.clone(), None),
                }
            } else {
                (flag.clone(), None)
            };
            if it.script_file_options.contains(&nome.as_str()) {
                if !it.repeatable {
                    return (scripts, true);
                }
                de_arquivo = true;
                i += if valor.is_none() { 2 } else { 1 };
                continue;
            }
            if (it.inline)(&nome) {
                if valor.is_some() {
                    scripts.push((arg, true));
                } else if let Some(prox) = args.get(i + 1) {
                    scripts.push((prox, false));
                }
                if !it.repeatable {
                    return (scripts, false);
                }
                i += if valor.is_none() { 2 } else { 1 };
                continue;
            }
            i += if valor.is_none() && it.value_options.contains(&flag.as_str()) { 2 } else { 1 };
            continue;
        }
        posicionais.push(arg);
        if it.stdin == "without-script-file" && it.subcommand.is_none() {
            break;
        }
        i += 1;
    }
    if let Some(sub) = it.subcommand {
        if posicionais.first().map(|p| p.value.as_str()) != Some(sub) {
            return (scripts, true);
        }
        return (posicionais.iter().skip(1).take(1).map(|p| (*p, false)).collect(), false);
    }
    if let Some(n) = it.positional_script {
        scripts.extend(posicionais.iter().skip(n).map(|p| (*p, false)));
    }
    if it.stdin == "always" {
        return (scripts, de_arquivo);
    }
    let primeiro = posicionais.first();
    (scripts, primeiro.is_some_and(|p| p.value != "-"))
}

#[derive(Default)]
struct Mapa {
    text: Vec<char>,
    starts: Vec<usize>,
    ends: Vec<usize>,
}

impl Mapa {
    fn push(&mut self, ch: char, start: usize, len: usize) {
        self.text.push(ch);
        self.starts.push(start);
        self.ends.push(start + len);
    }

    fn raw(&mut self, t: &str, pos: usize) {
        for (k, ch) in t.chars().enumerate() {
            self.push(ch, pos + k, 1);
        }
    }

    fn escapado(&mut self, text: &str, pos: usize, value: &str, dupla: bool) -> bool {
        let antes = self.text.len();
        let t: Vec<char> = text.chars().collect();
        let mut k = 0;
        while k < t.len() {
            let prox = t.get(k + 1).copied();
            if t[k] == '\\' && prox.is_some_and(|n| !dupla || "$`\"\\\n".contains(n)) {
                if prox != Some('\n') {
                    self.push(prox.unwrap(), pos + k, 2);
                }
                k += 2;
            } else {
                self.push(t[k], pos + k, 1);
                k += 1;
            }
        }
        self.text[antes..].iter().collect::<String>() == value
    }
}

fn texto_da_palavra(p: &Palavra, fonte: &[char]) -> Option<Mapa> {
    let mut m = Mapa::default();
    for parte in &p.partes {
        match parte {
            Parte::Literal { pos, text, value } => {
                if !m.escapado(text, *pos, value, false) {
                    return None;
                }
            }
            Parte::Simples { pos, value } => m.raw(value, pos + 1),
            Parte::Dupla { filhos } => {
                for f in filhos {
                    match f {
                        Filho::Literal { pos, text, value } => {
                            if !m.escapado(text, *pos, value, true) {
                                return None;
                            }
                        }
                        Filho::Outro { pos, text, .. } => m.raw(text, *pos),
                    }
                }
            }
            Parte::AnsiC { pos, text, value } => {
                let n = text.chars().count();
                let interno: String = text.chars().skip(2).take(n.saturating_sub(3)).collect();
                if *value != interno {
                    return None;
                }
                m.raw(value, pos + 2);
            }
            Parte::Expansao { pos, end, .. } | Parte::Outro { pos, end } => m.raw(&texto(fonte, *pos, *end), *pos),
        }
    }
    Some(m)
}

fn descritor_eh(fd: Option<u32>, n: u32) -> bool {
    fd.is_none_or(|f| f == n)
}

fn linguagem_escrita(nome: &str, cmd: &Comando, args: &[&Palavra]) -> Option<&'static str> {
    let caminho: Option<String> = match nome {
        "cat" => {
            let mut p = None;
            for r in &cmd.redirs {
                if let Redir::Comum { operador, fd, alvo } = r {
                    if [">", ">>", ">|", "&>", "&>>"].contains(&operador.as_str()) && descritor_eh(*fd, 1) {
                        p = alvo.as_ref().map(|a| a.value.clone());
                    }
                }
            }
            p
        }
        "tee" => args.iter().find(|a| !a.value.starts_with('-')).map(|a| a.value.clone()),
        _ => None,
    };
    let l = linguagem_do_arquivo(&caminho?);
    (l != "text").then_some(l)
}

fn scripts_do_comando(cmd: &Comando, fonte: &[char]) -> Vec<(&'static str, Mapa)> {
    let palavras: Vec<&Palavra> = {
        let mut v: Vec<&Palavra> = vec![];
        let mut atrib = true;
        for p in &cmd.palavras {
            if atrib && eh_atribuicao(&p.value) && !p.value.starts_with('=') {
                continue;
            }
            atrib = false;
            v.push(p);
        }
        v
    };
    if palavras.is_empty() {
        return vec![];
    }
    let idx = indice_programa(&palavras);
    let Some(programa) = palavras.get(idx) else { return vec![] };
    let nome = nome_programa(programa);
    let it = interprete(&nome);
    let args = &palavras[idx + 1..];
    let mut out: Vec<(&'static str, Mapa)> = vec![];
    let mut le_stdin = false;
    if let Some(it) = &it {
        let (scripts, de_arquivo) = argumentos_interprete(it, args);
        for (p, no_valor) in &scripts {
            let Some(m) = texto_da_palavra(p, fonte) else { continue };
            let ini = if *no_valor { m.text.iter().position(|c| *c == '=').map(|i| i + 1).unwrap_or(0) } else { 0 };
            out.push((it.language, Mapa { text: m.text[ini..].to_vec(), starts: m.starts[ini..].to_vec(), ends: m.ends[ini..].to_vec() }));
        }
        le_stdin = it.stdin != "never" && scripts.is_empty() && !de_arquivo;
    }
    let lingua_stdin = if le_stdin { it.as_ref().map(|i| i.language) } else { None };
    let escrita = linguagem_escrita(&nome, cmd, args);
    for r in &cmd.redirs {
        match r {
            Redir::HereString { fd, alvo: Some(alvo) } if descritor_eh(*fd, 0) => {
                if let (Some(l), Some(m)) = (lingua_stdin, texto_da_palavra(alvo, fonte)) {
                    out.push((l, m));
                }
            }
            Redir::HereDoc { fd, delimitador, corpo } => {
                let lingua = if descritor_eh(*fd, 0) { lingua_stdin.or(escrita) } else { None }.or_else(|| linguagem_do_delimitador(delimitador));
                if let Some(l) = lingua {
                    let mut m = Mapa::default();
                    m.raw(&texto(fonte, corpo.0, corpo.1), corpo.0);
                    out.push((l, m));
                }
            }
            _ => {}
        }
    }
    out
}

fn cada_comando<'s>(s: &'s Script, visita: &mut dyn FnMut(&'s Comando)) {
    for cmd in &s.comandos {
        visita(cmd);
        for p in &cmd.palavras {
            for parte in &p.partes {
                match parte {
                    Parte::Expansao { script: Some(sc), .. } if !sc.erro => cada_comando(sc, visita),
                    Parte::Dupla { filhos } => {
                        for f in filhos {
                            if let Filho::Outro { script: Some(sc), .. } = f {
                                if !sc.erro {
                                    cada_comando(sc, visita);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Os scripts embutidos no comando; nada quando o comando não se lê limpo.
pub fn embedded_scripts(command: &str) -> Vec<ScriptEmbutido> {
    let n = command.chars().count();
    let ident: Vec<usize> = (0..n).collect();
    scripts_em(&command.chars().collect::<Vec<_>>(), &ident, &ident.iter().map(|i| i + 1).collect::<Vec<_>>(), 0)
}

fn scripts_em(texto_fonte: &[char], starts: &[usize], ends: &[usize], prof: usize) -> Vec<ScriptEmbutido> {
    let script = analisa(texto_fonte);
    if script.erro {
        return vec![];
    }
    let mut achados: Vec<ScriptEmbutido> = vec![];
    let mut cmds: Vec<&Comando> = vec![];
    cada_comando(&script, &mut |c| cmds.push(c));
    for cmd in cmds {
        for (lingua, m) in scripts_do_comando(cmd, texto_fonte) {
            let t: String = m.text.iter().collect();
            if t.trim().is_empty() {
                continue;
            }
            let e = ScriptEmbutido {
                language: lingua.into(),
                text: t,
                starts: m.starts.iter().map(|s| starts[*s]).collect(),
                ends: m.ends.iter().map(|e| ends[e - 1]).collect(),
            };
            achados.push(e.clone());
            if lingua == "shellscript" && prof + 1 < MAX_DEPTH {
                achados.extend(scripts_em(&e.text.chars().collect::<Vec<_>>(), &e.starts, &e.ends, prof + 1));
            }
        }
    }
    achados
}

/// `SyntaxToken`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenSintaxe {
    pub content: String,
    pub offset: usize,
    pub color: Option<String>,
    pub font_style: Option<u32>,
}

/// `withEmbeddedScripts`: pinta cada script com a sua gramática sobre as cores do comando, sem
/// mexer no texto; gramática que falta deixa as cores de fora.
pub fn with_embedded_scripts(
    code: &str,
    linhas: &[Vec<TokenSintaxe>],
    embutidos: &[ScriptEmbutido],
    tokenize: &dyn Fn(&str, &str) -> Result<Vec<Vec<TokenSintaxe>>, String>,
) -> Vec<Vec<TokenSintaxe>> {
    if embutidos.is_empty() {
        return linhas.to_vec();
    }
    let chars: Vec<char> = code.chars().collect();
    let mut estilos: Vec<Option<(Option<String>, Option<u32>)>> = vec![None; chars.len()];
    let preenche = |estilos: &mut Vec<Option<(Option<String>, Option<u32>)>>, t: &TokenSintaxe, a: usize, b: usize| {
        for e in estilos.iter_mut().take(b.min(chars.len())).skip(a) {
            *e = Some((t.color.clone(), t.font_style));
        }
    };
    for t in linhas.iter().flatten() {
        let n = t.content.chars().count();
        preenche(&mut estilos, t, t.offset, t.offset + n);
    }
    for s in embutidos {
        let Ok(ls) = tokenize(&s.text, &s.language) else { continue };
        for t in ls.iter().flatten() {
            let n = t.content.chars().count();
            if n == 0 {
                continue;
            }
            let ultimo = t.offset + n - 1;
            if let (Some(a), Some(b)) = (s.starts.get(t.offset), s.ends.get(ultimo)) {
                preenche(&mut estilos, t, *a, *b);
            }
        }
    }
    let mut out: Vec<Vec<TokenSintaxe>> = vec![];
    let mut ini = 0;
    let mut i = 0;
    let mut quebras: Vec<(usize, usize)> = vec![];
    while i < chars.len() {
        if chars[i] == '\r' && chars.get(i + 1) == Some(&'\n') {
            quebras.push((i, 2));
            i += 2;
        } else if chars[i] == '\n' {
            quebras.push((i, 1));
            i += 1;
        } else {
            i += 1;
        }
    }
    let mut cortes: Vec<Option<(usize, usize)>> = quebras.into_iter().map(Some).collect();
    cortes.push(None);
    for q in cortes {
        let fim = q.map(|(p, _)| p).unwrap_or(chars.len());
        let mut tokens = vec![];
        let mut k = ini;
        while k < fim {
            let estilo = estilos[k].clone();
            let cor = estilo.as_ref().and_then(|e| e.0.clone());
            let fonte = estilo.as_ref().and_then(|e| e.1);
            let mut prox = k + 1;
            while prox < fim && estilos[prox].as_ref().and_then(|e| e.0.clone()) == cor && estilos[prox].as_ref().and_then(|e| e.1) == fonte {
                prox += 1;
            }
            tokens.push(TokenSintaxe { content: chars[k..prox].iter().collect(), offset: k, color: cor.filter(|c| !c.is_empty()), font_style: fonte.filter(|f| *f != 0) });
            k = prox;
        }
        out.push(tokens);
        if let Some((p, n)) = q {
            ini = p + n;
        }
    }
    out
}
