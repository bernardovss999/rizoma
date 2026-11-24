//! Fatia da conversa que o T3 desenha em cima do Markdown: chip de arquivo, link com host, thread, pontuação
//! colada no chip, `<br>` e `<kbd>`, ids e tamanhos dos títulos, título da cerca, rótulo compacto do diff,
//! diagrama mermaid simples, quadro de uma página HTML, vídeo e copiar a seleção como Markdown.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem: `packages/shared/src/markdownLinks.ts`, `fileLinks.ts`, `threadLinks.ts`,
//! `apps/web/src/components/chat/MarkdownCodeBlock.logic.ts`, `markdownChipPunctuation.ts`,
//! `markdownFragments.ts`, `DiffStatLabel.tsx`, `externalLinkContextMenu.ts`, `markdown-clipboard.ts`.

use super::markdown::{Block, Inline};

const PONTUACAO: &str = ".,:;!?)\\]}\"'’”";

/// Tamanho distinto para h1–h6 (o T3 não junta h4–h6 no mesmo corpo).
pub fn tamanho_titulo(nivel: u8) -> f32 {
    match nivel {
        1 => 22.0,
        2 => 19.0,
        3 => 16.5,
        4 => 15.0,
        5 => 13.5,
        _ => 12.0,
    }
}

/// Id no estilo do GitHub, com o prefixo `user-content-` do T3. O segundo título igual ganha `-1`, `-2`, …
pub fn id_de_titulo(texto: &str, usados: &mut std::collections::HashSet<String>) -> String {
    let mut slug = String::new();
    let mut espaco = false;
    for ch in texto.trim().chars() {
        let ch = ch.to_lowercase().next().unwrap_or(ch);
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            if espaco && !slug.is_empty() {
                slug.push('-');
            }
            espaco = false;
            slug.push(ch);
        } else if ch.is_whitespace() {
            espaco = true;
        }
    }
    if slug.is_empty() {
        slug.push_str("secao");
    }
    let mut id = format!("user-content-{slug}");
    let mut n = 0u32;
    while !usados.insert(id.clone()) {
        n += 1;
        id = format!("user-content-{slug}-{n}");
    }
    id
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cerca {
    pub linguagem: String,
    /// `title=`, `file=` ou um nome de arquivo solto na info da cerca.
    pub titulo: Option<String>,
    /// Duas letras para o selo da linguagem (TS, RS, MD).
    pub selo: String,
}

/// ` ```ts title=notas.ts ` → linguagem `ts`, título `notas.ts`.
pub fn cerca(info: &str) -> Cerca {
    let info = info.trim();
    let titulo = titulo_da_cerca(info);
    let linguagem = info
        .split_whitespace()
        .find(|token| !token.contains('='))
        .unwrap_or("")
        .to_string();
    let letras: String = linguagem.chars().filter(|c| c.is_ascii_alphanumeric()).take(2).collect();
    let selo = if letras.is_empty() { "··".into() } else { letras.to_uppercase() };
    Cerca { linguagem, titulo, selo }
}

fn titulo_da_cerca(info: &str) -> Option<String> {
    let bytes = info.as_bytes();
    let lower = info.to_ascii_lowercase();
    for chave in ["title=", "filename=", "file="] {
        if let Some(at) = lower.find(chave) {
            let resto = &info[at + chave.len()..];
            let valor = if let Some(resto) = resto.strip_prefix('"') {
                resto.split('"').next().unwrap_or("").to_string()
            } else if let Some(resto) = resto.strip_prefix('\'') {
                resto.split('\'').next().unwrap_or("").to_string()
            } else {
                resto.split_whitespace().next().unwrap_or("").to_string()
            };
            if !valor.is_empty() {
                return Some(valor);
            }
        }
        let _ = bytes;
    }
    info.split_whitespace().skip(1).find(|token| parece_nome_de_arquivo(token)).map(|s| s.to_string())
}

fn parece_nome_de_arquivo(token: &str) -> bool {
    let mut chars = token.chars();
    let Some(primeiro) = chars.next() else { return false };
    if !(primeiro.is_ascii_alphanumeric() || primeiro == '_' || primeiro == '@') {
        return false;
    }
    token.contains('.') && token.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '@' | '.' | '/' | '-'))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fatia {
    Texto(String),
    Quebra,
    Tecla(String),
}

/// Parte um texto com `<br>` e `<kbd>…</kbd>` crus. Sem essas marcas, devolve o texto inteiro.
pub fn fatias_html(texto: &str) -> Vec<Fatia> {
    if !texto.to_ascii_lowercase().contains("<br") && !texto.to_ascii_lowercase().contains("<kbd") {
        return vec![Fatia::Texto(texto.to_string())];
    }
    let lower = texto.to_ascii_lowercase();
    let chars: Vec<(usize, char)> = texto.char_indices().collect();
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        let (byte, _) = chars[i];
        let resto = &lower[byte..];
        if resto.starts_with("<br>") || resto.starts_with("<br/>") || resto.starts_with("<br />") {
            if !buf.is_empty() {
                out.push(Fatia::Texto(std::mem::take(&mut buf)));
            }
            out.push(Fatia::Quebra);
            let marca = if resto.starts_with("<br />") { "<br />" } else if resto.starts_with("<br/>") { "<br/>" } else { "<br>" };
            i += marca.chars().count();
            continue;
        }
        if resto.starts_with("<kbd>") {
            if let Some(fim) = lower[byte + 5..].find("</kbd>") {
                if !buf.is_empty() {
                    out.push(Fatia::Texto(std::mem::take(&mut buf)));
                }
                let tecla = texto[byte + 5..byte + 5 + fim].trim().to_string();
                if !tecla.is_empty() {
                    out.push(Fatia::Tecla(tecla));
                }
                i += "<kbd>".chars().count() + texto[byte + 5..byte + 5 + fim].chars().count() + "</kbd>".chars().count();
                continue;
            }
        }
        buf.push(chars[i].1);
        i += 1;
    }
    if !buf.is_empty() {
        out.push(Fatia::Texto(buf));
    }
    out
}

/// Pontuação colada depois de um chip (`.`, `,`, `:`…) fica fora dele, no mesmo grupo sem quebra.
pub fn pontuacao_inicial(texto: &str) -> Option<(&str, &str)> {
    let n = texto.chars().take_while(|c| PONTUACAO.contains(*c)).count();
    if n == 0 {
        return None;
    }
    let byte = texto.chars().take(n).map(|c| c.len_utf8()).sum();
    Some((&texto[..byte], &texto[byte..]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChipArquivo {
    pub nome_curto: String,
    pub href: String,
    pub caminho: String,
    pub linha: Option<u32>,
    pub coluna: Option<u32>,
    /// Pontuação que estava dentro das crases e sai do chip (`src/a.rs`.).
    pub pontuacao: String,
}

/// Destino de um link Markdown (`[nome](destino)`), como o `parseMarkdownFileLink` do T3: corta `?` e `#`,
/// decodifica `%XX` (T3 #41270: `C%23/Program.cs` abre `C#/Program.cs`) e lê `#L12`/`#L12C3` como posição.
pub fn chip_de_link(url: &str) -> Option<ChipArquivo> {
    let url = url.trim();
    if url.is_empty() || url.starts_with('#') || url.starts_with("//") {
        return None;
    }
    let corte = url.find(['?', '#']).unwrap_or(url.len());
    let (cru, resto) = url.split_at(corte);
    let hash = resto.find('#').map(|i| &resto[i + 1..]).unwrap_or("");
    let caminho = crate::contratos::tokens_compositor::decodificar_percentual(cru).unwrap_or_else(|| cru.to_string());
    if caminho.trim().is_empty() {
        return None;
    }
    let completo = format!("{caminho}{}", posicao_do_hash(hash));
    // O destino de um link é explícito: espaço no nome (`Bob's notes.md`) não o desqualifica como no código inline.
    let sonda: String = completo.chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
    chip_de_codigo(&sonda)?;
    let (caminho, linha, coluna, sufixo) = partir_posicao(&completo);
    let base = caminho.rsplit(['/', '\\']).next().unwrap_or(caminho.as_str()).to_string();
    Some(ChipArquivo { nome_curto: format!("{base}{sufixo}"), href: completo, caminho, linha, coluna, pontuacao: String::new() })
}

/// `L12` → `:12`; `L12C3` → `:12:3`; outro hash não vira posição.
fn posicao_do_hash(hash: &str) -> String {
    let Some(resto) = hash.strip_prefix('L') else { return String::new() };
    let (linha, coluna) = match resto.split_once('C') {
        Some((l, c)) => (l, Some(c)),
        None => (resto, None),
    };
    let numero = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    match coluna {
        Some(c) if numero(linha) && numero(c) => format!(":{linha}:{c}"),
        None if numero(linha) => format!(":{linha}"),
        _ => String::new(),
    }
}

/// Código inline que é caminho vira chip. `None` para comando, hostname, versão e caminho elidido.
pub fn chip_de_codigo(code: &str) -> Option<ChipArquivo> {
    let (miolo, pontuacao) = separar_pontuacao_final(code.trim());
    let candidato = candidato_de_caminho(miolo)?;
    let (caminho, linha, coluna, sufixo) = partir_posicao(&candidato);
    let base = caminho.rsplit(['/', '\\']).next().unwrap_or(caminho.as_str());
    if base.is_empty() {
        return None;
    }
    Some(ChipArquivo {
        // Caminhos do macOS podem vir em NFD; o chip mostra o nome composto (T3 #39610).
        nome_curto: crate::contratos::navegacao_pastas::nfc(&format!("{base}{sufixo}")),
        href: candidato,
        caminho,
        linha,
        coluna,
        pontuacao: pontuacao.to_string(),
    })
}

fn separar_pontuacao_final(texto: &str) -> (&str, &str) {
    let mut fim = texto.len();
    while let Some(ch) = texto[..fim].chars().next_back() {
        if PONTUACAO.contains(ch) {
            fim -= ch.len_utf8();
        } else {
            break;
        }
    }
    (&texto[..fim], &texto[fim..])
}

fn candidato_de_caminho(cru: &str) -> Option<String> {
    let trimmed = cru.trim();
    if trimmed.is_empty() || trimmed.contains('`') || trimmed.contains("://") {
        return None;
    }
    if trimmed.split_whitespace().count() > 1 {
        return is_caminho_absoluto_com_espaco(trimmed).then(|| trimmed.to_string());
    }
    let windows = caminho_windows(trimmed);
    let candidato = if windows { trimmed.to_string() } else { trimmed.replace('\\', "/") };
    if elidido(candidato.trim_end_matches(|c: char| c.is_ascii_digit() || c == ':' || c == '-')) {
        return None;
    }
    let tem_posicao = sufixo_de_posicao(&candidato).is_some();
    if !tem_posicao && !candidato.contains('/') && !candidato.contains('\\') {
        return None;
    }
    let sem_posicao = sem_sufixo_de_posicao(&candidato);
    if elidido(&sem_posicao) {
        return None;
    }
    let explicito = sem_posicao.starts_with("./")
        || sem_posicao.starts_with("../")
        || sem_posicao.starts_with("~/")
        || sem_posicao.starts_with('/')
        || caminho_windows(&sem_posicao);
    if !explicito {
        if sem_posicao.ends_with('/') {
            return None;
        }
        let primeiro = sem_posicao.split('/').next().unwrap_or(sem_posicao.as_str());
        if parece_hostname(primeiro, tem_posicao) {
            return None;
        }
        let base = sem_posicao.rsplit('/').next().unwrap_or("");
        if parece_versao(base) {
            return None;
        }
        if !tem_extensao_ascii(base) {
            if !tem_posicao {
                return nome_sem_extensao(base).then_some(candidato);
            }
            if sem_posicao.contains('/') && !tem_extensao_qualquer(base) && !nome_sem_extensao(base) {
                return None;
            }
        }
    }
    Some(candidato)
}

fn is_caminho_absoluto_com_espaco(texto: &str) -> bool {
    let raiz = if texto.starts_with("~/") {
        2
    } else if texto.starts_with('/') {
        1
    } else if caminho_windows(texto) {
        3
    } else {
        return false;
    };
    let corpo = sem_sufixo_de_posicao(&texto[raiz..]);
    if corpo.is_empty() {
        return false;
    }
    let mut viu_bin = false;
    for segmento in corpo.split(['/', '\\']) {
        if segmento.is_empty() {
            continue;
        }
        if segmento == "bin" || segmento == "sbin" {
            viu_bin = true;
        }
        for palavra in segmento.split(' ') {
            if palavra.is_empty() || palavra.starts_with('-') {
                return false;
            }
        }
    }
    if viu_bin {
        return false;
    }
    let espaco = corpo.find(' ');
    let so_no_fim = espaco.is_some_and(|i| !corpo[i..].contains('/') && !corpo[i..].contains('\\'));
    if so_no_fim && texto.starts_with('/') && !(corpo.starts_with("Users/") || corpo.starts_with("home/")) {
        return false;
    }
    let base = corpo.rsplit(['/', '\\']).next().unwrap_or("");
    tem_extensao_ascii(base) || nome_sem_extensao(base)
}

fn caminho_windows(texto: &str) -> bool {
    let b = texto.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

fn elidido(caminho: &str) -> bool {
    caminho.split(['/', '\\']).any(|p| p == "…" || p.chars().all(|c| c == '.') && p.len() >= 3)
}

fn parece_hostname(segmento: &str, tem_posicao: bool) -> bool {
    if segmento.starts_with('.') || segmento.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if segmento.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) && segmento.contains('.') {
        return true;
    }
    let mut labels = segmento.split('.');
    let primeiro = labels.next().unwrap_or("");
    let ultimo = segmento.rsplit('.').next().unwrap_or("");
    if primeiro.is_empty() || ultimo == segmento {
        return false;
    }
    const GENERICOS: &[&str] = &[
        "com", "net", "org", "io", "dev", "app", "ai", "co", "edu", "gov", "mil", "info", "biz", "xyz", "me", "tv", "gg", "chat", "cloud", "site", "online", "tech", "store", "link",
    ];
    if GENERICOS.iter().any(|t| ultimo.eq_ignore_ascii_case(t)) {
        return true;
    }
    const PAISES: &[&str] = &[
        "uk", "de", "fr", "nl", "se", "no", "fi", "dk", "pl", "ch", "at", "be", "es", "it", "pt", "eu", "us", "ca", "au", "nz", "jp", "kr", "cn", "br", "ru", "mx", "ie", "cz", "tr", "sg", "hk", "cc",
    ];
    !tem_posicao && PAISES.iter().any(|t| ultimo.eq_ignore_ascii_case(t))
}

fn parece_versao(base: &str) -> bool {
    let b = base.as_bytes();
    let mut i = 0;
    while i + 2 < b.len() {
        if b[i].is_ascii_digit() && b[i + 1] == b'.' && b[i + 2].is_ascii_digit() && b[i + 3..].iter().all(|c| *c != b'.') {
            return true;
        }
        i += 1;
    }
    false
}

fn tem_extensao_ascii(base: &str) -> bool {
    base.rsplit_once('.').is_some_and(|(_, ext)| !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
}

fn tem_extensao_qualquer(base: &str) -> bool {
    base.rsplit_once('.').is_some_and(|(_, ext)| !ext.is_empty() && !ext.contains('/') && !ext.contains('\\'))
}

fn nome_sem_extensao(base: &str) -> bool {
    matches!(
        base,
        "Makefile" | "makefile" | "GNUmakefile" | "Dockerfile" | "Containerfile" | "Justfile" | "justfile" | "Rakefile" | "Gemfile" | "Procfile" | "Brewfile" | "Caddyfile" | "Vagrantfile"
            | "Jenkinsfile" | "Podfile" | "Fastfile" | "BUILD" | "WORKSPACE" | "LICENSE" | "LICENCE" | "COPYING" | "NOTICE" | "AUTHORS" | "CONTRIBUTORS" | "CHANGELOG" | "README" | "CODEOWNERS"
    )
}

fn numero_final(s: &str) -> Option<(&str, &str, char)> {
    let b = s.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i == b.len() || i == 0 {
        return None;
    }
    let sep = b[i - 1] as char;
    if sep != ':' && sep != '-' {
        return None;
    }
    Some((&s[..i - 1], &s[i..], sep))
}

/// `:linha`, `:linha:coluna` ou `:linha-fim` no final do caminho. `C:/repo` não perde o drive.
fn sufixo_de_posicao(caminho: &str) -> Option<(u32, Option<u32>, Option<u32>, String)> {
    let (sem_ultimo, ultimo, sep) = numero_final(caminho)?;
    if sep == '-' {
        let (_, linha, sep2) = numero_final(sem_ultimo)?;
        if sep2 != ':' {
            return None;
        }
        let linha: u32 = linha.parse().ok()?;
        let fim: u32 = ultimo.parse().ok()?;
        if linha == 0 || fim <= linha {
            return None;
        }
        return Some((linha, None, Some(fim), format!(":{linha}-{fim}")));
    }
    if let Some((_, linha, ':')) = numero_final(sem_ultimo) {
        let linha: u32 = linha.parse().ok()?;
        let coluna: u32 = ultimo.parse().ok()?;
        if linha > 0 && coluna > 0 {
            return Some((linha, Some(coluna), None, format!(":{linha}:{coluna}")));
        }
    }
    let linha: u32 = ultimo.parse().ok()?;
    (linha > 0).then_some((linha, None, None, format!(":{linha}")))
}

fn sem_sufixo_de_posicao(caminho: &str) -> String {
    match sufixo_de_posicao(caminho) {
        Some((_, _, _, sufixo)) => caminho[..caminho.len() - sufixo.len()].to_string(),
        None => caminho.to_string(),
    }
}

fn partir_posicao(caminho: &str) -> (String, Option<u32>, Option<u32>, String) {
    match sufixo_de_posicao(caminho) {
        Some((linha, coluna, _, sufixo)) => (caminho[..caminho.len() - sufixo.len()].to_string(), Some(linha), coluna, sufixo),
        None => (caminho.to_string(), None, None, String::new()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkThread {
    pub ambiente: Option<String>,
    pub thread: String,
}

/// `t3-thread://v1/{id}` e `t3-thread://v2/{ambiente}/{id}`.
pub fn link_de_thread(href: &str) -> Option<LinkThread> {
    let href = href.trim();
    let resto = href.strip_prefix("t3-thread://v2/").map(|r| (r, true)).or_else(|| href.strip_prefix("t3-thread://v1/").map(|r| (r, false)))?;
    if resto.0.is_empty() || resto.0.chars().any(|c| c.is_whitespace() || c == '?') {
        return None;
    }
    if resto.1 {
        let (ambiente, thread) = resto.0.split_once('/')?;
        if ambiente.is_empty() || thread.is_empty() || thread.contains('/') {
            return None;
        }
        Some(LinkThread { ambiente: Some(ambiente.to_string()), thread: thread.to_string() })
    } else if resto.0.contains('/') {
        None
    } else {
        Some(LinkThread { ambiente: None, thread: resto.0.to_string() })
    }
}

/// Host de um link http(s), para o favicon e o rótulo curto. Sem rede: o favicon é a inicial do host.
pub fn host_https(href: &str) -> Option<String> {
    let href = href.trim();
    let resto = if let Some(resto) = href.strip_prefix("https://") {
        resto
    } else if let Some(resto) = href.strip_prefix("http://") {
        resto
    } else if let Some(resto) = href.strip_prefix("//") {
        if resto.starts_with('/') { return None; }
        resto
    } else {
        return None;
    };
    let host = resto.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.split('@').next_back().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    if host.is_empty() || host.contains(' ') {
        return None;
    }
    Some(host.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkNaConversa {
    Web { host: String, rotulo: String, href: String },
    Thread { rotulo: String, id: String },
    Arquivo { chip: ChipArquivo, prefixo: Option<String> },
    Ancora(String),
    Comum,
}

pub fn classificar_link(texto: &str, url: &str) -> LinkNaConversa {
    if let Some(ancora) = url.strip_prefix('#') {
        if !ancora.is_empty() && !ancora.contains(' ') {
            return LinkNaConversa::Ancora(if ancora.starts_with("user-content-") { ancora.to_string() } else { format!("user-content-{ancora}") });
        }
    }
    if let Some(thread) = link_de_thread(url) {
        let rotulo = if texto.trim().is_empty() || link_de_thread(texto).is_some() {
            "Conversa".to_string()
        } else {
            texto.to_string()
        };
        return LinkNaConversa::Thread { rotulo, id: thread.thread };
    }
    if let Some(host) = host_https(url) {
        let texto_e_url = texto.trim().trim_end_matches('/') == url.trim().trim_end_matches('/') || texto.starts_with("http://") || texto.starts_with("https://") || texto.starts_with("www.");
        let rotulo = if texto_e_url { host.clone() } else { texto.to_string() };
        return LinkNaConversa::Web { host, rotulo, href: url.to_string() };
    }
    if let Some(chip) = chip_de_link(url).or_else(|| chip_de_codigo(texto)) {
        let prefixo = if texto.trim().is_empty() || texto == url || texto == chip.nome_curto || texto.ends_with(&chip.nome_curto) {
            None
        } else {
            Some(texto.to_string())
        };
        return LinkNaConversa::Arquivo { chip, prefixo };
    }
    LinkNaConversa::Comum
}

/// `+1.2k` / `−3`, o `formatCompactDiffCount` do T3 (o cartão da conversa usa isto no cabeçalho).
pub fn rotulo_diff(adicoes: u64, remocoes: u64) -> (String, String) {
    (format!("+{}", super::diff::compact_count(adicoes)), format!("−{}", super::diff::compact_count(remocoes)))
}

pub fn eh_video(url: &str) -> bool {
    let caminho = url.split(['?', '#']).next().unwrap_or(url);
    let ext = caminho.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "mp4" | "webm" | "mov" | "mkv" | "ogv" | "m4v")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuadroHtml {
    pub titulo: String,
    pub texto: String,
}

/// Texto visível de uma página HTML, para o quadro dentro do app (sem executar o HTML).
pub fn quadro_html(codigo: &str) -> QuadroHtml {
    let lower = codigo.to_ascii_lowercase();
    let titulo = entre(&lower, codigo, "<title>", "</title>").unwrap_or("Página").trim().to_string();
    let mut texto = codigo.to_string();
    for (abre, fecha) in [("<script", "</script>"), ("<style", "</style>")] {
        let lower_now = texto.to_ascii_lowercase();
        if let (Some(a), Some(b)) = (lower_now.find(abre), lower_now.find(fecha)) {
            if a < b {
                texto.replace_range(a..b + fecha.len(), " ");
            }
        }
    }
    let mut limpo = String::new();
    let mut dentro = false;
    for ch in texto.chars() {
        match ch {
            '<' => dentro = true,
            '>' => {
                dentro = false;
                limpo.push(' ');
            }
            _ if !dentro => limpo.push(ch),
            _ => {}
        }
    }
    let texto = limpo.split_whitespace().collect::<Vec<_>>().join(" ");
    QuadroHtml { titulo: if titulo.is_empty() { "Página".into() } else { titulo }, texto }
}

fn entre<'a>(lower: &str, original: &'a str, abre: &str, fecha: &str) -> Option<&'a str> {
    let a = lower.find(abre)? + abre.len();
    let b = lower[a..].find(fecha)? + a;
    Some(&original[a..b])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagrama {
    pub horizontal: bool,
    pub nos: Vec<String>,
    pub arestas: Vec<(usize, usize)>,
}

/// Lê um `graph`/`flowchart` pequeno (`A[Um] --> B[Dois]`). Sem arestas, não há diagrama.
pub fn diagrama_mermaid(codigo: &str) -> Option<Diagrama> {
    let mut horizontal = false;
    let mut rotulos: Vec<String> = Vec::new();
    let mut indice = std::collections::HashMap::<String, usize>::new();
    let mut arestas = Vec::new();
    let mut viu = false;
    for linha in codigo.lines() {
        let linha = linha.trim();
        if linha.is_empty() || linha.starts_with("%%") {
            continue;
        }
        let baixa = linha.to_ascii_lowercase();
        if baixa.starts_with("graph ") || baixa.starts_with("flowchart ") {
            viu = true;
            horizontal = baixa.contains(" lr") || baixa.contains(" rl");
            continue;
        }
        if let Some((de, para)) = partir_aresta(linha) {
            viu = true;
            let a = no(&mut rotulos, &mut indice, de);
            let b = no(&mut rotulos, &mut indice, para);
            arestas.push((a, b));
        }
    }
    (viu && !arestas.is_empty()).then_some(Diagrama { horizontal, nos: rotulos, arestas })
}

fn no(rotulos: &mut Vec<String>, indice: &mut std::collections::HashMap<String, usize>, cru: &str) -> usize {
    let cru = cru.trim().trim_end_matches(';');
    let id = cru.split(['[', '(', '{', ' ']).next().unwrap_or(cru).trim();
    let rotulo = if let Some(abre) = cru.find(['[', '(', '{']) {
        let fecha = cru.rfind([']', ')', '}']).unwrap_or(cru.len());
        let nome = cru[abre + 1..fecha].trim();
        if nome.is_empty() { id } else { nome }
    } else {
        id
    };
    if let Some(i) = indice.get(id) {
        return *i;
    }
    let i = rotulos.len();
    indice.insert(id.to_string(), i);
    rotulos.push(rotulo.to_string());
    i
}

fn partir_aresta(linha: &str) -> Option<(&str, &str)> {
    for seta in ["-->", "-.->", "==>", "---"] {
        if let Some((de, para)) = linha.split_once(seta) {
            let de = de.trim().trim_end_matches(|c: char| c == '-' || c == '.');
            let para = para.trim().trim_start_matches(|c: char| c == '-' || c == '.' || c == '|');
            let para = para.split('|').next_back().unwrap_or(para).trim();
            if !de.is_empty() && !para.is_empty() && !de.contains(' ') && partir_aresta(para).is_none() {
                return Some((de, para.split_whitespace().next().unwrap_or(para)));
            }
        }
    }
    None
}

pub fn zoom_depois(atual: f32, rolagem_y: f32) -> f32 {
    let proximo = atual * (1.0 + rolagem_y * 0.0015);
    proximo.clamp(1.0, 8.0)
}

pub fn indice_vizinho(total: usize, atual: usize, delta: i32) -> usize {
    if total == 0 {
        return 0;
    }
    (atual as i32 + delta).rem_euclid(total as i32) as usize
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Peca {
    plano: String,
    md: String,
}

/// A seleção copiada da conversa volta como Markdown (crases, negrito, cerca), não só o texto pelado.
pub fn selecao_como_markdown(origem: &str, selecionado: &str) -> Option<String> {
    let selecionado = selecionado.trim();
    if selecionado.is_empty() {
        return None;
    }
    let pecas = pecas_de(&super::markdown::parse(origem));
    let mut plano = String::new();
    for peca in &pecas {
        plano.push_str(&peca.plano);
    }
    let inicio = plano.find(selecionado)?;
    let fim = inicio + selecionado.len();
    let mut out = String::new();
    let mut cursor = 0usize;
    for peca in &pecas {
        let proximo = cursor + peca.plano.len();
        let a = inicio.max(cursor);
        let b = fim.min(proximo);
        if a < b {
            if a == cursor && b == proximo {
                out.push_str(&peca.md);
            } else {
                let da = plano_para_byte(&peca.plano, a - cursor);
                let db = plano_para_byte(&peca.plano, b - cursor);
                let miolo = &peca.plano[da..db];
                if peca.md.starts_with("```") {
                    let linguagem = peca.md.trim_start_matches('`').lines().next().unwrap_or("").trim();
                    out.push_str(&format!("```{linguagem}\n{miolo}\n```"));
                } else if peca.md.starts_with("**") && peca.md.ends_with("**") {
                    out.push_str(&format!("**{miolo}**"));
                } else if peca.md.starts_with('`') && peca.md.ends_with('`') && peca.md.len() >= 2 {
                    out.push_str(&format!("`{miolo}`"));
                } else {
                    out.push_str(miolo);
                }
            }
        }
        cursor = proximo;
    }
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

fn plano_para_byte(plano: &str, chars_ou_bytes: usize) -> usize {
    // `find` devolve byte; os recortes usam o mesmo índice de byte da concatenação.
    chars_ou_bytes.min(plano.len())
}

fn pecas_de(blocks: &[Block]) -> Vec<Peca> {
    let mut out = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            out.push(Peca { plano: "\n\n".into(), md: "\n\n".into() });
        }
        peca_bloco(block, &mut out);
    }
    out
}

fn emitir_inlines(inlines: &[Inline], out: &mut Vec<Peca>) {
    for inline in inlines {
        match inline {
            Inline::Text(t) => out.push(Peca { plano: t.clone(), md: t.clone() }),
            Inline::Bold(c) => out.push(Peca { plano: super::markdown::to_plain(c), md: format!("**{}**", inline_md(c)) }),
            Inline::Italic(c) => out.push(Peca { plano: super::markdown::to_plain(c), md: format!("*{}*", inline_md(c)) }),
            Inline::Strike(c) => out.push(Peca { plano: super::markdown::to_plain(c), md: format!("~~{}~~", inline_md(c)) }),
            Inline::Code(c) => out.push(Peca { plano: c.clone(), md: format!("`{c}`") }),
            Inline::Link { text, url } => out.push(Peca { plano: text.clone(), md: format!("[{text}]({url})") }),
            Inline::LineBreak => out.push(Peca { plano: "\n".into(), md: "  \n".into() }),
            Inline::Math { tex, .. } => out.push(Peca { plano: super::formulas::to_unicode(tex), md: format!("${tex}$") }),
        }
    }
}

fn peca_bloco(block: &Block, out: &mut Vec<Peca>) {
    match block {
        Block::Heading { level, text } => {
            let plano = super::markdown::to_plain(text);
            let mut md = "#".repeat((*level).clamp(1, 6) as usize);
            md.push(' ');
            md.push_str(&inline_md(text));
            out.push(Peca { plano, md });
        }
        Block::Paragraph(text) => emitir_inlines(text, out),
        Block::CodeBlock { lang, code, .. } => {
            let linguagem = cerca(lang).linguagem;
            out.push(Peca { plano: code.clone(), md: format!("```{linguagem}\n{code}\n```") });
        }
        Block::Image { alt, url } => {
            out.push(Peca { plano: if alt.is_empty() { url.clone() } else { alt.clone() }, md: format!("![{alt}]({url})") });
        }
        Block::Details { summary, body, .. } => {
            out.push(Peca { plano: summary.clone(), md: format!("<details><summary>{summary}</summary>") });
            for bloco in body {
                out.push(Peca { plano: "\n".into(), md: "\n".into() });
                peca_bloco(bloco, out);
            }
            out.push(Peca { plano: String::new(), md: "\n</details>".into() });
        }
        Block::Quote(inner) => {
            for bloco in inner {
                peca_bloco(bloco, out);
            }
        }
        Block::List { items, .. } => {
            for item in items {
                for bloco in &item.blocks {
                    peca_bloco(bloco, out);
                    out.push(Peca { plano: "\n".into(), md: "\n".into() });
                }
            }
        }
        _ => {}
    }
}

fn inline_md(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(t) => out.push_str(t),
            Inline::Bold(c) => out.push_str(&format!("**{}**", inline_md(c))),
            Inline::Italic(c) => out.push_str(&format!("*{}*", inline_md(c))),
            Inline::Strike(c) => out.push_str(&format!("~~{}~~", inline_md(c))),
            Inline::Code(c) => out.push_str(&format!("`{c}`")),
            Inline::Math { tex, display } => {
                if *display { out.push_str(&format!("$${tex}$$")); } else { out.push_str(&format!("${tex}$")); }
            }
            Inline::Link { text, url } => out.push_str(&format!("[{text}]({url})")),
            Inline::LineBreak => out.push_str("  \n"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caminho_inline_vira_chip_com_linha_e_coluna() {
        let chip = chip_de_codigo("src/main.rs:10:2").unwrap();
        assert_eq!(chip.nome_curto, "main.rs:10:2");
        assert_eq!(chip.linha, Some(10));
        assert_eq!(chip.coluna, Some(2));
        assert_eq!(chip_de_codigo("src\\main.ts").unwrap().href, "src/main.ts");
        assert_eq!(chip_de_codigo("allocator.cc:217").unwrap().nome_curto, "allocator.cc:217");
        assert_eq!(chip_de_codigo("src/http.ts:42-64").unwrap().nome_curto, "http.ts:42-64");
        assert!(chip_de_codigo("origin/main").is_none());
        assert!(chip_de_codigo("z-ai/glm-5.3").is_none());
        assert!(chip_de_codigo("src/.../main.ts").is_none());
        assert!(chip_de_codigo("I/W217:220").is_none());
        assert_eq!(chip_de_codigo("docs/README:12").unwrap().nome_curto, "README:12");
        assert!(chip_de_codigo("/usr/bin/python3 -m venv .venv").is_none());
        assert!(chip_de_codigo("/Users/me/Path Test/notes with spaces.md").is_some());
        let colado = chip_de_codigo("src/a.rs.").unwrap();
        assert_eq!(colado.nome_curto, "a.rs");
        assert_eq!(colado.pontuacao, ".");
    }

    #[test]
    fn links_de_host_thread_e_ancora() {
        assert_eq!(host_https("https://exemplo.com/docs"), Some("exemplo.com".into()));
        assert!(host_https("mailto:a@b.co").is_none());
        let thread = link_de_thread("t3-thread://v2/env-1/thr-9").unwrap();
        assert_eq!(thread.ambiente.as_deref(), Some("env-1"));
        assert_eq!(thread.thread, "thr-9");
        assert!(link_de_thread("https://exemplo.com").is_none());
        assert!(matches!(classificar_link("veja", "https://exemplo.com/a"), LinkNaConversa::Web { host, .. } if host == "exemplo.com"));
        assert!(matches!(classificar_link("outra", "t3-thread://v1/abc"), LinkNaConversa::Thread { id, .. } if id == "abc"));
        assert_eq!(pontuacao_inicial(". e"), Some((".", " e")));
    }

    #[test]
    fn html_cru_titulos_e_cerca() {
        assert_eq!(fatias_html("a<br>b <kbd>Esc</kbd>"), vec![Fatia::Texto("a".into()), Fatia::Quebra, Fatia::Texto("b ".into()), Fatia::Tecla("Esc".into())]);
        let mut usados = std::collections::HashSet::new();
        assert_eq!(id_de_titulo("Olá Mundo!", &mut usados), "user-content-olá-mundo");
        assert_eq!(id_de_titulo("Olá Mundo!", &mut usados), "user-content-olá-mundo-1");
        assert!(tamanho_titulo(4) > tamanho_titulo(5) && tamanho_titulo(5) > tamanho_titulo(6));
        assert_ne!(tamanho_titulo(3), tamanho_titulo(4));
        let cerca = cerca("ts title=\"notas da cerca.ts\"");
        assert_eq!(cerca.linguagem, "ts");
        assert_eq!(cerca.titulo.as_deref(), Some("notas da cerca.ts"));
        assert_eq!(cerca.selo, "TS");
    }

    #[test]
    fn diff_mermaid_html_video_zoom_e_copia() {
        assert_eq!(rotulo_diff(1200, 3), ("+1.2k".into(), "−3".into()));
        assert_eq!(rotulo_diff(999, 0), ("+999".into(), "−0".into()));
        let d = diagrama_mermaid("flowchart TD\n  A[Um] --> B[Dois]\n").unwrap();
        assert_eq!(d.nos, vec!["Um".to_string(), "Dois".to_string()]);
        assert_eq!(d.arestas, vec![(0, 1)]);
        assert!(diagrama_mermaid("so texto").is_none());
        let q = quadro_html("<html><head><title>Gráfico</title></head><body><p>Olá</p><script>alert(1)</script></body></html>");
        assert_eq!(q.titulo, "Gráfico");
        assert!(q.texto.contains("Olá"));
        assert!(!q.texto.contains("alert"));
        assert!(eh_video("clip.MP4?x=1"));
        assert!(!eh_video("foto.png"));
        assert_eq!(zoom_depois(2.0, 100.0) > 2.0, true);
        assert_eq!(indice_vizinho(3, 0, -1), 2);
        let copiado = selecao_como_markdown("veja **oi** agora\n\n```rust\nfn a() {}\n```", "oi").unwrap();
        assert_eq!(copiado, "**oi**");
        let bloco = selecao_como_markdown("```rust\nfn a() {}\n```", "fn a() {}").unwrap();
        assert!(bloco.starts_with("```rust"));
        assert!(bloco.contains("fn a() {}"));
    }
}
