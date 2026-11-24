//! Achar o arquivo que um link do chat cita (`packages/client-runtime/src/workspaceBasenameLookup.ts`):
//! nome solto, caminho com prefixo repetido do workspace, sufixo; entre raízes de projetos; e as pastas em que o
//! agente entrou (`cd` dos comandos acima da resposta, inclusive dentro de `sh -c "..."`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::caminhos::{is_absolute_path, is_windows_absolute_path, resolve_workspace_file_path};
use std::collections::BTreeSet;

pub const WORKSPACE_BASENAME_LOOKUP_LIMIT: usize = 25;
/// `FILESYSTEM_METADATA_BATCH_LIMIT` do contrato.
pub const FILESYSTEM_METADATA_BATCH_LIMIT: usize = 64;
const AGENT_DIRECTORY_SEARCH_LIMIT: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntradaWorkspace {
    pub path: String,
    pub arquivo: bool,
}

fn basename(p: &str) -> &str {
    match p.rfind(['/', '\\']) {
        Some(i) => &p[i + 1..],
        None => p,
    }
}

pub fn needs_workspace_basename_lookup(rel: &str) -> bool {
    let t = rel.trim();
    t != "." && t != ".." && !t.is_empty() && !t.contains(['/', '\\'])
}

/// `pickWorkspaceBasenameMatch`: nome exato; senão, ignorando a caixa, só se for um único.
pub fn pick_workspace_basename_match(nome: &str, es: &[EntradaWorkspace]) -> Option<String> {
    let alvo = nome.trim();
    if alvo.is_empty() {
        return None;
    }
    let arquivos: Vec<&EntradaWorkspace> = es.iter().filter(|e| e.arquivo).collect();
    if let Some(e) = arquivos.iter().find(|e| basename(&e.path) == alvo) {
        return Some(e.path.clone());
    }
    let dobrado = alvo.to_lowercase();
    let m: Vec<&&EntradaWorkspace> = arquivos.iter().filter(|e| basename(&e.path).to_lowercase() == dobrado).collect();
    (m.len() == 1).then(|| m[0].path.clone())
}

fn strip_repeated_workspace_prefix(rel: &str, cwd: &str) -> Option<String> {
    if is_absolute_path(rel) {
        return None;
    }
    let ps: Vec<&str> = rel.split(['/', '\\']).filter(|_| true).collect::<Vec<_>>();
    // `split(/[\\/]+/)`: separadores repetidos contam como um.
    let ps: Vec<&str> = juntar_vazios(ps);
    let cs: Vec<&str> = cwd.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    let win = is_windows_absolute_path(cwd);
    let fold = |s: &str| if win { s.to_lowercase() } else { s.to_owned() };
    let max = cs.len().min(ps.len().saturating_sub(1));
    for n in (1..=max).rev() {
        let prefixo = &cs[cs.len() - n..];
        if prefixo.iter().enumerate().all(|(i, s)| fold(s) == fold(ps[i])) {
            let resto = ps[n..].join("/");
            return (!resto.is_empty()).then_some(resto);
        }
    }
    None
}

/// Une vazios internos gerados por separadores seguidos, como o `+` do regex (o primeiro vazio fica).
fn juntar_vazios(ps: Vec<&str>) -> Vec<&str> {
    let mut o: Vec<&str> = Vec::new();
    for (i, p) in ps.iter().enumerate() {
        if p.is_empty() && i > 0 && i + 1 < ps.len() {
            continue;
        }
        o.push(p);
    }
    o
}

/// `workspaceLinkLookupQuery`: a busca que pode achar o arquivo de um link, ou `None` se o link já é exato.
pub fn workspace_link_lookup_query(rel: &str, cwd: &str) -> Option<String> {
    let t = rel.trim();
    let relativo_explicito = ["./", ".\\", "../", "..\\", "~/", "~\\"].iter().any(|p| t.starts_with(p));
    if is_absolute_path(t) || relativo_explicito || t.ends_with(['/', '\\']) {
        return None;
    }
    if needs_workspace_basename_lookup(t) {
        return Some(t.to_owned());
    }
    Some(strip_repeated_workspace_prefix(t, cwd).unwrap_or_else(|| t.to_owned()))
}

fn pick_stripped(stripped: &str, cwd: &str, es: &[EntradaWorkspace]) -> Option<String> {
    let ci = is_windows_absolute_path(cwd);
    let chave = |p: &str| {
        let n = p.replace('\\', "/");
        if ci { n.to_lowercase() } else { n }
    };
    es.iter().filter(|e| e.arquivo).find(|e| chave(&e.path) == chave(stripped)).map(|e| e.path.clone())
}

fn qualified_matches(rel: &str, cwd: &str, es: &[EntradaWorkspace]) -> Vec<String> {
    if let Some(m) = strip_repeated_workspace_prefix(rel, cwd).and_then(|s| pick_stripped(&s, cwd, es)) {
        return vec![m];
    }
    let suf = rel.replace('\\', "/");
    es.iter()
        .filter(|e| e.arquivo)
        .filter(|e| {
            let p = e.path.replace('\\', "/");
            p == suf || p.ends_with(&format!("/{suf}"))
        })
        .map(|e| e.path.clone())
        .collect()
}

/// `pickWorkspaceLinkMatch`: o único arquivo que o link cita.
pub fn pick_workspace_link_match(rel: &str, cwd: &str, es: &[EntradaWorkspace]) -> Option<String> {
    let t = rel.trim();
    if needs_workspace_basename_lookup(t) {
        return pick_workspace_basename_match(t, es);
    }
    let m = qualified_matches(t, cwd, es);
    (m.len() == 1).then(|| m[0].clone())
}

/// `pickProjectLinkMatch`: o caminho absoluto do único arquivo citado entre várias raízes (raízes aninhadas que
/// listam o mesmo arquivo ainda contam como um).
pub fn pick_project_link_match(rel: &str, buscas: &[(String, Vec<EntradaWorkspace>)]) -> Option<String> {
    let alvo = rel.trim();
    let nome = needs_workspace_basename_lookup(alvo);
    let mut achados: Vec<(String, String)> = Vec::new();
    let mut add = |p: String| {
        let k = if is_windows_absolute_path(&p) { p.replace('/', "\\") } else { p.clone() };
        if !achados.iter().any(|(c, _)| *c == k) {
            achados.push((k, p));
        }
    };
    let mut raizes = 0;
    let dobrado_alvo = alvo.to_lowercase();
    let casa = |e: &EntradaWorkspace| e.arquivo && basename(&e.path).to_lowercase() == dobrado_alvo;
    for (raiz, es) in buscas {
        if nome {
            // T3 #40986: a raiz que tem o nome conta, mesmo quando dentro dela ele é ambíguo (só muda a caixa).
            if !es.iter().any(casa) {
                continue;
            }
            raizes += 1;
            if let Some(m) = pick_workspace_basename_match(alvo, es) {
                add(resolve_workspace_file_path(&m, raiz));
            }
        } else {
            for m in qualified_matches(alvo, raiz, es) {
                add(resolve_workspace_file_path(&m, raiz));
            }
        }
    }
    if nome && raizes > 1 {
        for (raiz, es) in buscas {
            for e in es.iter().filter(|e| casa(e)) {
                add(resolve_workspace_file_path(&e.path, raiz));
            }
        }
    }
    (achados.len() == 1).then(|| achados[0].1.clone())
}

/// `findAgentDirectoryMatch`: procura nas últimas pastas do agente, uma de cada vez (até 4).
pub fn find_agent_directory_match(rel: &str, pastas: &[String], mut busca: impl FnMut(&str) -> (String, Vec<EntradaWorkspace>)) -> Option<String> {
    for d in pastas.iter().take(AGENT_DIRECTORY_SEARCH_LIMIT) {
        let (raiz, es) = busca(d);
        if let Some(m) = pick_workspace_link_match(rel, &raiz, &es) {
            return Some(resolve_workspace_file_path(&m, &raiz));
        }
    }
    None
}

fn op(c: char) -> bool {
    matches!(c, ';' | '&' | '|' | '(' | ')' | '\n')
}

/// Tokens do `SHELL_TOKEN` do T3: comentário, aspas duplas, aspas simples, operador, espaço, palavra.
fn shell_tokens(s: &str) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let antes_ok = i == 0 || cs[i - 1].is_whitespace() || matches!(cs[i - 1], ';' | '&' | '|' | '(' | ')');
        let fim = if c == '#' && antes_ok {
            Some(cs[i..].iter().position(|&x| x == '\n').map_or(cs.len(), |p| i + p))
        } else if c == '"' || c == '\'' {
            cs[i + 1..].iter().position(|&x| x == c).map(|p| i + p + 2)
        } else if op(c) {
            Some(i + 1)
        } else if c == ' ' || c == '\t' {
            Some(i + cs[i..].iter().take_while(|&&x| x == ' ' || x == '\t').count())
        } else if !c.is_whitespace() {
            Some(i + cs[i..].iter().take_while(|&&x| !x.is_whitespace() && !op(x) && x != '"' && x != '\'').count())
        } else {
            None
        };
        match fim {
            Some(f) if f > i => {
                out.push(cs[i..f].iter().collect());
                i = f;
            }
            _ => i += 1,
        }
    }
    out
}

fn shell_name(n: &str) -> bool {
    let b = n.rsplit('/').next().unwrap_or(n);
    matches!(b, "sh" | "bash" | "zsh" | "dash")
}

fn cd_option(w: &str) -> bool {
    w == "--" || (w.starts_with('-') && w[1..].chars().all(|c| matches!(c, 'L' | 'P' | 'e' | '@')))
}

/// Operandos dos `cd` do script, em ordem, inclusive dentro de `sh -c "<script>"`.
fn cd_operands(script: &str) -> Vec<String> {
    let mut ops = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut aberta = false;
    let mut encerra = |words: &mut Vec<String>, ops: &mut Vec<String>| {
        if let Some((nome, resto)) = words.split_first() {
            if nome == "cd" {
                if let Some(o) = resto.iter().find(|w| !cd_option(w)) {
                    ops.push(o.clone());
                }
            } else if shell_name(nome) {
                let pos = resto.iter().position(|w| w.starts_with('-') && w.ends_with('c') && w[1..w.len() - 1].chars().all(|c| c.is_ascii_lowercase()));
                let interno = match pos {
                    Some(p) => resto.get(p + 1),
                    None => resto.first(),
                };
                if let Some(i) = interno {
                    let q = i.chars().next();
                    if i.len() >= 2 && matches!(q, Some('"' | '\'')) && i.ends_with(q.unwrap()) {
                        ops.extend(cd_operands(&i[1..i.len() - 1]));
                    }
                }
            }
        }
        words.clear();
    };
    for t in shell_tokens(script) {
        let primeiro = t.chars().next().unwrap_or(' ');
        if !matches!(primeiro, '"' | '\'' | '#') && t.contains("<<") {
            break;
        }
        if op(primeiro) {
            encerra(&mut words, &mut ops);
            aberta = false;
        } else if primeiro == ' ' || primeiro == '\t' || (!aberta && primeiro == '#') {
            aberta = false;
        } else if aberta {
            if let Some(u) = words.last_mut() {
                u.push_str(&t);
            }
        } else {
            words.push(t);
            aberta = true;
        }
    }
    encerra(&mut words, &mut ops);
    ops
}

fn literal_directory(op: &str) -> Option<String> {
    let p = if op.starts_with(['"', '\'']) && op.len() >= 2 { &op[1..op.len() - 1] } else { op };
    if !is_absolute_path(p) || p.contains(['$', '`', '*', '?', '[', ']', '{', '}', '"', '\'']) {
        return None;
    }
    (!(p.contains('\\') && !is_windows_absolute_path(p))).then(|| p.to_owned())
}

/// Linha da linha do tempo: conversa e item de origem, tipo e entrada (o comando, para `command_execution`).
#[derive(Clone, Debug)]
pub struct LinhaComando {
    pub conversa: String,
    pub item: String,
    pub tipo: String,
    pub entrada: Option<String>,
}

/// `agentWorkingDirectories`: as pastas em que os comandos acima da resposta entraram, a mais recente primeiro.
pub fn agent_working_directories(linhas: &[LinhaComando], conversa: &str, item: &str) -> Vec<String> {
    let mut vistas = BTreeSet::new();
    let mut ordem = Vec::new();
    let Some(idx) = linhas.iter().position(|l| l.conversa == conversa && l.item == item) else { return ordem };
    for l in linhas[..idx].iter().rev() {
        let (true, Some(entrada)) = (l.tipo == "command_execution", l.entrada.as_ref()) else { continue };
        for o in cd_operands(entrada).into_iter().rev() {
            if let Some(d) = literal_directory(&o) {
                if vistas.insert(d.clone()) {
                    ordem.push(d);
                }
            }
            if ordem.len() == FILESYSTEM_METADATA_BATCH_LIMIT {
                return ordem;
            }
        }
    }
    ordem
}
