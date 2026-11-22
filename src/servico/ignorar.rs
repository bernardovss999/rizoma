//! Padrões no estilo gitignore para arquivos `.ignore`, que o git não avalia por nós.
//! Origem: `apps/server/src/workspace/IgnorePatterns.ts`. Cada padrão é um autômato sobre os bytes
//! do caminho, para `a*a*a*…b` não explodir em tempo exponencial.

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Char(u8),
    Um,
    Classe { negada: bool, faixas: Vec<u8> },
    Estrela,
    Qualquer,
    Pastas,
}

struct Padrao {
    tokens: Vec<Token>,
    negado: bool,
    so_pasta: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decisao {
    Ignorado,
    Incluido,
}

pub struct Arquivo {
    padroes: Vec<Padrao>,
}

impl Arquivo {
    pub fn decidir(&self, caminho: &str, pasta: bool) -> Option<Decisao> {
        let bytes = caminho.as_bytes();
        for padrao in self.padroes.iter().rev() {
            if padrao.so_pasta && !pasta {
                continue;
            }
            if casa(&padrao.tokens, bytes) {
                return Some(if padrao.negado { Decisao::Incluido } else { Decisao::Ignorado });
            }
        }
        None
    }
}

pub fn analisar(conteudo: &str) -> Arquivo {
    Arquivo { padroes: conteudo.split('\n').filter_map(analisar_linha).collect() }
}

fn analisar_linha(bruta: &str) -> Option<Padrao> {
    let mut linha = bruta.strip_suffix('\r').unwrap_or(bruta).to_owned();
    while linha.ends_with(' ') && !linha.ends_with("\\ ") {
        linha.pop();
    }
    if linha.is_empty() || linha.starts_with('#') {
        return None;
    }
    let negado = linha.starts_with('!');
    if negado {
        linha = linha[1..].to_owned();
    } else if linha.starts_with("\\!") || linha.starts_with("\\#") {
        linha = linha[1..].to_owned();
    }
    let so_pasta = linha.ends_with('/') && !linha.ends_with("\\/");
    if so_pasta {
        linha.pop();
    }
    if linha.is_empty() {
        return None;
    }
    let ancorado = linha[..linha.len().saturating_sub(1)].contains('/');
    if linha.starts_with('/') {
        linha = linha[1..].to_owned();
    }
    let chars = linha.as_bytes();
    let mut tokens = Vec::new();
    if !ancorado {
        tokens.push(Token::Pastas);
    }
    let mut classes_fecham = true;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == b'*' && chars.get(i + 1) == Some(&b'*') {
            let no_comeco = i == 0 || chars[i - 1] == b'/';
            let proximo = chars.get(i + 2).copied();
            if no_comeco && proximo == Some(b'/') {
                tokens.push(Token::Pastas);
                i += 3;
                continue;
            }
            if no_comeco && proximo.is_none() {
                tokens.push(Token::Qualquer);
                i += 2;
                continue;
            }
        }
        if c == b'*' {
            tokens.push(Token::Estrela);
        } else if c == b'?' {
            tokens.push(Token::Um);
        } else if c == b'[' {
            if classes_fecham {
                if let Some((token, fim)) = analisar_classe(chars, i) {
                    tokens.push(token);
                    i = fim + 1;
                    continue;
                }
                classes_fecham = false;
            }
            tokens.push(Token::Char(c));
        } else if c == b'\\' && i + 1 < chars.len() {
            i += 1;
            tokens.push(Token::Char(chars[i]));
        } else {
            tokens.push(Token::Char(c));
        }
        i += 1;
    }
    Some(Padrao { tokens, negado, so_pasta })
}

fn analisar_classe(chars: &[u8], inicio: usize) -> Option<(Token, usize)> {
    let mut i = inicio + 1;
    let negada = chars.get(i).is_some_and(|c| *c == b'!' || *c == b'^');
    if negada {
        i += 1;
    }
    let mut faixas = Vec::new();
    let mut primeiro = true;
    while i < chars.len() {
        let mut c = chars[i];
        if c == b']' && !primeiro {
            return Some((Token::Classe { negada, faixas }, i));
        }
        if c == b'\\' && i + 1 < chars.len() {
            i += 1;
            c = chars[i];
        }
        if chars.get(i + 1) == Some(&b'-') && i + 2 < chars.len() && chars[i + 2] != b']' {
            i += 2;
            let mut ultimo = chars[i];
            if ultimo == b'\\' && i + 1 < chars.len() {
                i += 1;
                ultimo = chars[i];
            }
            faixas.push(c);
            faixas.push(ultimo);
        } else {
            faixas.push(c);
            faixas.push(c);
        }
        i += 1;
        primeiro = false;
    }
    None
}

fn casa(tokens: &[Token], caminho: &[u8]) -> bool {
    let mut estados = Vec::new();
    acrescentar(&mut estados, 0, tokens);
    for &byte in caminho {
        let mut proximo = Vec::new();
        for estado in &estados {
            let pos = if *estado < 0 { !*estado as usize } else { *estado as usize };
            let Some(token) = tokens.get(pos) else { continue };
            match token {
                Token::Char(c) if *c == byte => acrescentar(&mut proximo, pos as i32 + 1, tokens),
                Token::Um if byte != b'/' => acrescentar(&mut proximo, pos as i32 + 1, tokens),
                Token::Classe { negada, faixas } => {
                    let mut dentro = false;
                    let mut k = 0;
                    while k + 1 < faixas.len() && !dentro {
                        dentro = faixas[k] <= byte && byte <= faixas[k + 1];
                        k += 2;
                    }
                    if byte != b'/' && dentro != *negada {
                        acrescentar(&mut proximo, pos as i32 + 1, tokens);
                    }
                }
                Token::Estrela if byte != b'/' => acrescentar(&mut proximo, pos as i32, tokens),
                Token::Qualquer => acrescentar(&mut proximo, pos as i32, tokens),
                Token::Pastas if byte == b'/' => acrescentar(&mut proximo, pos as i32, tokens),
                Token::Pastas => {
                    let marca = !(pos as i32);
                    if !proximo.contains(&marca) {
                        proximo.push(marca);
                    }
                }
                _ => {}
            }
        }
        if proximo.is_empty() {
            return false;
        }
        estados = proximo;
    }
    estados.contains(&(tokens.len() as i32))
}

use std::collections::HashMap;
use std::path::Path;

/// Tira da lista o que o `.ignore` mais próximo manda ignorar e devolve o que ele reabre
/// mesmo o git tendo ignorado. Origem: `WorkspaceSearchIndex` (`decideByIgnoreFiles`).
pub fn lista_visivel(raiz: &Path, lista: Vec<String>) -> Vec<String> {
    let mut cache = HashMap::new();
    let mut saida: Vec<String> = lista.into_iter().filter(|caminho| !excluido(&mut cache, raiz, caminho)).collect();
    if let Some(ignorados) = git_ignorados(raiz) {
        for caminho in ignorados {
            if !saida.iter().any(|item| item == &caminho) && incluido(&mut cache, raiz, &caminho) {
                saida.push(caminho);
            }
        }
    }
    saida
}

/// `true` quando algum prefixo do caminho é ignorado pelo `.ignore` mais próximo.
pub fn excluido(cache: &mut HashMap<String, Option<Arquivo>>, raiz: &Path, caminho: &str) -> bool {
    let segmentos: Vec<&str> = caminho.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    for depth in 1..=segmentos.len() {
        let candidato = segmentos[..depth].join("/");
        let pasta = depth < segmentos.len();
        if decide(cache, raiz, &candidato, pasta) == Some(Decisao::Ignorado) {
            return true;
        }
    }
    false
}

fn incluido(cache: &mut HashMap<String, Option<Arquivo>>, raiz: &Path, caminho: &str) -> bool {
    !excluido(cache, raiz, caminho) && decide(cache, raiz, caminho, false) == Some(Decisao::Incluido)
}

fn decide(cache: &mut HashMap<String, Option<Arquivo>>, raiz: &Path, relativo: &str, pasta: bool) -> Option<Decisao> {
    let segmentos: Vec<&str> = relativo.split('/').filter(|s| !s.is_empty()).collect();
    if segmentos.is_empty() {
        return None;
    }
    let mut ancestor = segmentos.len() - 1;
    loop {
        let diretorio = segmentos[..ancestor].join("/");
        let no_arquivo = if diretorio.is_empty() { relativo } else { &relativo[diretorio.len() + 1..] };
        garantir(cache, raiz, &diretorio);
        if let Some(arquivo) = cache.get(&diretorio).and_then(|item| item.as_ref())
            && let Some(decisao) = arquivo.decidir(no_arquivo, pasta)
        {
            return Some(decisao);
        }
        if ancestor == 0 {
            break;
        }
        ancestor -= 1;
    }
    None
}

fn garantir(cache: &mut HashMap<String, Option<Arquivo>>, raiz: &Path, diretorio: &str) {
    if cache.contains_key(diretorio) {
        return;
    }
    let caminho = if diretorio.is_empty() { raiz.join(".ignore") } else { raiz.join(diretorio).join(".ignore") };
    let arquivo = std::fs::read_to_string(caminho).ok().map(|texto| analisar(&texto));
    cache.insert(diretorio.to_owned(), arquivo);
}

fn git_ignorados(raiz: &Path) -> Option<Vec<String>> {
    let mut command = std::process::Command::new("git");
    command
        .args(["ls-files", "-o", "-i", "--exclude-standard", "-z"])
        .current_dir(raiz)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let out = crate::local::hidden(&mut command).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&out.stdout);
    Some(texto.split('\0').filter(|s| !s.is_empty()).map(|s| s.replace('\\', "/")).collect())
}

fn acrescentar(conjunto: &mut Vec<i32>, mut posicao: i32, tokens: &[Token]) {
    while posicao <= tokens.len() as i32 && !conjunto.contains(&posicao) {
        conjunto.push(posicao);
        let tipo = tokens.get(posicao as usize);
        let segue = matches!(tipo, Some(Token::Estrela | Token::Qualquer | Token::Pastas));
        if !segue {
            return;
        }
        posicao += 1;
    }
}
