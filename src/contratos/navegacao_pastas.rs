//! Navegação de pastas do seletor de projeto (T3 `packages/client-runtime/src/state/filesystem.ts` e os
//! ajudantes de caminho de `state/projects.ts`).
//!
//! Digitar `~/`, `./`, `/` ou `C:\` vira navegação: a pasta mostrada, o filtro pela última parte, a
//! pasta-mãe e o Tab como no shell (uma entrada entra nela; várias completam o prefixo comum). O
//! filtro ordena por igual > começo > fronteira > contém > subsequência e só mostra pastas com ponto
//! quando a busca começa com ponto. Nomes decompostos (NFD, como o Finder grava) casam a busca composta.

use crate::contratos::caminhos::{is_explicit_relative_path, is_unc_path, is_windows_absolute_path, is_windows_drive_path, normalize_project_path_for_comparison, normalize_project_path_for_dispatch};
use crate::contratos::ranking_busca::{score_query_match, EntradaPontuacao};

/// `isWindowsPlatform`.
pub fn is_windows_platform(platform: &str) -> bool {
    let p = platform.to_ascii_lowercase();
    p.starts_with("win")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tipo {
    Unix,
    Windows,
}

fn tipo_absoluto(v: &str) -> Option<Tipo> {
    if is_windows_drive_path(v) || is_unc_path(v) {
        Some(Tipo::Windows)
    } else if v.starts_with('/') {
        Some(Tipo::Unix)
    } else {
        None
    }
}

fn separador_preferido(v: &str) -> char {
    match tipo_absoluto(v) {
        Some(Tipo::Windows) => '\\',
        Some(Tipo::Unix) => '/',
        None if v.contains('\\') => '\\',
        None => '/',
    }
}

/// `hasTrailingPathSeparator`.
pub fn has_trailing_path_separator(v: &str) -> bool {
    if tipo_absoluto(v) == Some(Tipo::Unix) {
        v.ends_with('/')
    } else {
        v.ends_with('/') || v.ends_with('\\')
    }
}

fn ultimo_separador(v: &str) -> Option<usize> {
    if tipo_absoluto(v) == Some(Tipo::Unix) {
        v.rfind('/')
    } else {
        v.rfind(['/', '\\'])
    }
}

fn partes(v: &str, sep: char) -> Vec<String> {
    let corta: Vec<&str> = if sep == '/' { v.split('/').collect() } else { v.split(['/', '\\']).collect() };
    corta.into_iter().filter(|s| !s.is_empty()).map(str::to_string).collect()
}

struct Absoluto {
    raiz: String,
    sep: char,
    partes: Vec<String>,
}

fn dividir_absoluto(v: &str) -> Option<Absoluto> {
    if is_windows_drive_path(v) {
        let raiz = format!("{}\\", &v[..2]);
        let resto = v.get(raiz.len()..).unwrap_or("");
        return Some(Absoluto { raiz, sep: '\\', partes: partes(resto, '\\') });
    }
    if is_unc_path(v) {
        let p = partes(v, '\\');
        if p.len() < 2 {
            return None;
        }
        return Some(Absoluto { raiz: format!("\\\\{}\\{}\\", p[0], p[1]), sep: '\\', partes: p[2..].to_vec() });
    }
    if let Some(resto) = v.strip_prefix('/') {
        return Some(Absoluto { raiz: "/".into(), sep: '/', partes: partes(resto, '/') });
    }
    None
}

/// `isFilesystemBrowseQuery`: o texto do seletor é um caminho a navegar.
pub fn is_filesystem_browse_query(v: &str, platform: &str) -> bool {
    v.starts_with("./") || v.starts_with("../") || v.starts_with(".\\") || v.starts_with("..\\") || v.starts_with('/') || v.starts_with("~/") || (is_windows_platform(platform) && is_windows_absolute_path(v))
}

/// `isUnsupportedWindowsProjectPath`.
pub fn is_unsupported_windows_project_path(v: &str, platform: &str) -> bool {
    is_windows_absolute_path(v) && !is_windows_platform(platform)
}

/// `getBrowseLeafPathSegment`.
pub fn get_browse_leaf_path_segment(v: &str) -> String {
    match ultimo_separador(v) {
        Some(i) => v[i + 1..].to_string(),
        None => v.to_string(),
    }
}

/// `getBrowseDirectoryPath`.
pub fn get_browse_directory_path(v: &str) -> String {
    if has_trailing_path_separator(v) {
        return v.to_string();
    }
    match ultimo_separador(v) {
        Some(i) => v[..=i].to_string(),
        None => v.to_string(),
    }
}

/// `ensureBrowseDirectoryPath`.
pub fn ensure_browse_directory_path(v: &str) -> String {
    let t = v.trim();
    if t.is_empty() || has_trailing_path_separator(t) {
        return t.to_string();
    }
    format!("{t}{}", separador_preferido(t))
}

/// `getBrowseParentPath`.
pub fn get_browse_parent_path(v: &str) -> Option<String> {
    let t = normalize_project_path_for_dispatch(v);
    if let Some(a) = dividir_absoluto(&t) {
        return match a.partes.len() {
            0 => None,
            1 => Some(a.raiz),
            n => Some(format!("{}{}{}", a.raiz, a.partes[..n - 1].join(&a.sep.to_string()), a.sep)),
        };
    }
    let sep = separador_preferido(v);
    let i = ultimo_separador(&t)?;
    let b = t.as_bytes();
    if i == 2 && b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Some(format!("{}{sep}", &t[..2]));
    }
    Some(t[..=i].to_string())
}

/// `canNavigateUp`.
pub fn can_navigate_up(v: &str) -> bool {
    has_trailing_path_separator(v) && get_browse_parent_path(v).is_some()
}

/// `appendBrowsePathSegment`.
pub fn append_browse_path_segment(v: &str, segmento: &str) -> String {
    format!("{}{segmento}{}", get_browse_directory_path(v), separador_preferido(v))
}

/// `resolveProjectPathForDispatch`: um caminho relativo explícito se resolve contra a pasta atual.
pub fn resolve_project_path_for_dispatch(v: &str, cwd: Option<&str>) -> String {
    let t = v.trim();
    let Some(cwd) = cwd.filter(|c| !c.is_empty() && is_explicit_relative_path(t)) else {
        return normalize_project_path_for_dispatch(t);
    };
    let Some(base) = dividir_absoluto(&normalize_project_path_for_dispatch(cwd)) else {
        return normalize_project_path_for_dispatch(t);
    };
    let mut seg = base.partes.clone();
    for s in t.split(['/', '\\']) {
        match s {
            "" | "." => {}
            ".." => {
                seg.pop();
            }
            _ => seg.push(s.to_string()),
        }
    }
    let junto = seg.join(&base.sep.to_string());
    normalize_project_path_for_dispatch(&if junto.is_empty() { base.raiz } else { format!("{}{junto}", base.raiz) })
}

/// `findProjectByPath`: o projeto cuja pasta é o caminho (Windows sem caixa nem barra).
pub fn find_project_by_path<'a, T>(projetos: &'a [T], caminho: &str, pasta: impl Fn(&T) -> Option<&str>) -> Option<&'a T> {
    let alvo = normalize_project_path_for_comparison(caminho);
    if alvo.is_empty() {
        return None;
    }
    projetos.iter().find(|p| pasta(p).is_some_and(|c| normalize_project_path_for_comparison(c) == alvo))
}

/// `inferProjectTitleFromPath`: a última parte do caminho.
pub fn infer_project_title_from_path(v: &str) -> String {
    let n = normalize_project_path_for_dispatch(v);
    if let Some(a) = dividir_absoluto(&n) {
        return a.partes.last().cloned().unwrap_or(n);
    }
    n.split(['/', '\\']).rfind(|s| !s.is_empty()).map(str::to_string).unwrap_or(n)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowsePath {
    pub is_browsing: bool,
    pub directory_path: String,
    pub filter_query: String,
    pub parent_path: Option<String>,
    pub can_browse_up: bool,
}

/// `getFilesystemBrowsePath`.
pub fn get_filesystem_browse_path(query: &str, platform: &str, enabled: bool) -> BrowsePath {
    let navegando = enabled && is_filesystem_browse_query(query, platform);
    let pasta = if navegando { get_browse_directory_path(query) } else { String::new() };
    let filtro = if navegando && !has_trailing_path_separator(query) { get_browse_leaf_path_segment(query) } else { String::new() };
    let mae = if navegando { get_browse_parent_path(&pasta) } else { None };
    BrowsePath { is_browsing: navegando, can_browse_up: navegando && can_navigate_up(&pasta), directory_path: pasta, filter_query: filtro, parent_path: mae }
}

/// `FilesystemBrowseEntry`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowseEntry {
    pub name: String,
    pub full_path: String,
}

const COMPOSICAO: &[(char, char, char)] = &[
    // (base, marca, composto) — os acentos latinos mais comuns.
    ('a', '\u{300}', 'à'), ('a', '\u{301}', 'á'), ('a', '\u{302}', 'â'), ('a', '\u{303}', 'ã'), ('a', '\u{308}', 'ä'), ('a', '\u{30A}', 'å'),
    ('A', '\u{300}', 'À'), ('A', '\u{301}', 'Á'), ('A', '\u{302}', 'Â'), ('A', '\u{303}', 'Ã'), ('A', '\u{308}', 'Ä'), ('A', '\u{30A}', 'Å'),
    ('e', '\u{300}', 'è'), ('e', '\u{301}', 'é'), ('e', '\u{302}', 'ê'), ('e', '\u{308}', 'ë'),
    ('E', '\u{300}', 'È'), ('E', '\u{301}', 'É'), ('E', '\u{302}', 'Ê'), ('E', '\u{308}', 'Ë'),
    ('i', '\u{300}', 'ì'), ('i', '\u{301}', 'í'), ('i', '\u{302}', 'î'), ('i', '\u{308}', 'ï'),
    ('I', '\u{300}', 'Ì'), ('I', '\u{301}', 'Í'), ('I', '\u{302}', 'Î'), ('I', '\u{308}', 'Ï'), ('I', '\u{307}', 'İ'),
    ('o', '\u{300}', 'ò'), ('o', '\u{301}', 'ó'), ('o', '\u{302}', 'ô'), ('o', '\u{303}', 'õ'), ('o', '\u{308}', 'ö'),
    ('O', '\u{300}', 'Ò'), ('O', '\u{301}', 'Ó'), ('O', '\u{302}', 'Ô'), ('O', '\u{303}', 'Õ'), ('O', '\u{308}', 'Ö'),
    ('u', '\u{300}', 'ù'), ('u', '\u{301}', 'ú'), ('u', '\u{302}', 'û'), ('u', '\u{308}', 'ü'),
    ('U', '\u{300}', 'Ù'), ('U', '\u{301}', 'Ú'), ('U', '\u{302}', 'Û'), ('U', '\u{308}', 'Ü'),
    ('c', '\u{327}', 'ç'), ('C', '\u{327}', 'Ç'), ('n', '\u{303}', 'ñ'), ('N', '\u{303}', 'Ñ'), ('y', '\u{301}', 'ý'), ('y', '\u{308}', 'ÿ'), ('Y', '\u{301}', 'Ý'),
];

/// NFC dos acentos latinos comuns (letra + marca → letra acentuada) e do sinal de angstrom.
pub fn nfc(s: &str) -> String {
    let mut out: Vec<char> = Vec::with_capacity(s.len());
    for c in s.chars() {
        let c = if c == '\u{212B}' { 'Å' } else { c };
        if let Some(&base) = out.last() {
            // Hangul decomposto (como o macOS grava nomes coreanos): inicial + vogal (+ final) → sílaba (T3 #39610).
            let (b, m) = (base as u32, c as u32);
            if (0x1100..=0x1112).contains(&b) && (0x1161..=0x1175).contains(&m) {
                *out.last_mut().unwrap() = char::from_u32(0xAC00 + ((b - 0x1100) * 21 + (m - 0x1161)) * 28).unwrap_or(c);
                continue;
            }
            if (0xAC00..=0xD7A3).contains(&b) && (b - 0xAC00) % 28 == 0 && (0x11A8..=0x11C2).contains(&m) {
                *out.last_mut().unwrap() = char::from_u32(b + (m - 0x11A7)).unwrap_or(c);
                continue;
            }
            if let Some(&(_, _, composto)) = COMPOSICAO.iter().find(|(b, m, _)| *b == base && *m == c) {
                *out.last_mut().unwrap() = composto;
                continue;
            }
        }
        out.push(c);
    }
    out.into_iter().collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowseFilter {
    pub visible_entries: Vec<BrowseEntry>,
    pub exact_entry: Option<BrowseEntry>,
}

const MARCADORES: [&str; 4] = [" ", "-", "_", "."];

/// `filterFilesystemBrowseEntries`.
pub fn filter_filesystem_browse_entries(entries: &[BrowseEntry], query: &str) -> BrowseFilter {
    let normalizada = nfc(query);
    let baixa = query.to_lowercase();
    let baixa_norm = normalizada.to_lowercase();
    let ocultas = query.starts_with('.');
    let candidatas: Vec<&BrowseEntry> = entries.iter().filter(|e| ocultas || !e.name.starts_with('.')).collect();
    let visiveis: Vec<BrowseEntry> = if baixa.is_empty() {
        candidatas.into_iter().cloned().collect()
    } else {
        let pontua = |valor: &str, q: &str| {
            score_query_match(&EntradaPontuacao {
                value: valor,
                query: q,
                exact_base: 0,
                prefix_base: Some(1000),
                boundary_base: Some(2000),
                includes_base: Some(3000),
                fuzzy_base: Some(4000),
                boundary_markers: Some(&MARCADORES),
                ignore_position: false,
            })
        };
        let mut com_nota: Vec<(&BrowseEntry, i64)> = candidatas
            .into_iter()
            .filter_map(|e| {
                let cru = pontua(&e.name.to_lowercase(), &baixa);
                let norm = pontua(&nfc(&e.name).to_lowercase(), &baixa_norm);
                let nota = match (cru, norm) {
                    (None, n) => n,
                    (c, None) => c,
                    (Some(a), Some(b)) => Some(a.min(b)),
                };
                nota.map(|n| (e, n))
            })
            .collect();
        com_nota.sort_by_key(|(_, n)| *n);
        com_nota.into_iter().map(|(e, _)| e.clone()).collect()
    };
    let iguais_norm: Vec<&BrowseEntry> = visiveis.iter().filter(|e| nfc(&e.name) == normalizada).collect();
    let exata = if query.is_empty() {
        None
    } else {
        visiveis.iter().find(|e| e.name == query).cloned().or_else(|| if iguais_norm.len() == 1 { Some(iguais_norm[0].clone()) } else { None })
    };
    BrowseFilter { visible_entries: visiveis, exact_entry: exata }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabCompletion {
    pub name: String,
    pub is_complete: bool,
}

fn minusculo(c: char) -> String {
    c.to_lowercase().collect()
}

/// `getFilesystemBrowseTabCompletion`: uma entrada entra nela; várias completam o prefixo comum.
pub fn get_filesystem_browse_tab_completion(visiveis: &[BrowseEntry], filtro: &str) -> Option<TabCompletion> {
    let baixa = filtro.to_lowercase();
    let baixa_norm = nfc(filtro).to_lowercase();
    let com_prefixo: Vec<&BrowseEntry> = visiveis.iter().filter(|e| e.name.to_lowercase().starts_with(&baixa) || nfc(&e.name).to_lowercase().starts_with(&baixa_norm)).collect();
    let (primeira, resto) = com_prefixo.split_first()?;
    if resto.is_empty() {
        return Some(TabCompletion { name: primeira.name.clone(), is_complete: true });
    }
    let mut prefixo: Vec<char> = primeira.name.chars().collect();
    for e in resto {
        let cs: Vec<char> = e.name.chars().collect();
        let mut n = 0;
        while n < prefixo.len() && cs.get(n).is_some_and(|c| minusculo(*c) == minusculo(prefixo[n])) {
            n += 1;
        }
        prefixo.truncate(n);
    }
    let nome: String = prefixo.into_iter().collect();
    let nome_baixo = nome.to_lowercase();
    (nome_baixo.encode_utf16().count() > baixa.encode_utf16().count() && com_prefixo.iter().all(|e| e.name.to_lowercase().starts_with(&nome_baixo))).then_some(TabCompletion { name: nome, is_complete: false })
}

/// `createBrowseNavigationCoordinator`: só a navegação mais recente se confirma.
#[derive(Debug, Default)]
pub struct CoordenadorNavegacao {
    geracao: u64,
}

impl CoordenadorNavegacao {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn invalidate(&mut self) {
        self.geracao += 1;
    }
    /// Começa uma navegação; guarde o bilhete e chame `confirmar` quando a leitura terminar.
    pub fn comecar(&mut self) -> u64 {
        self.geracao += 1;
        self.geracao
    }
    /// `true` (e roda `commit`) só se nenhuma navegação nova nem invalidação veio depois.
    pub fn confirmar(&self, bilhete: u64, commit: impl FnOnce()) -> bool {
        if bilhete != self.geracao {
            return false;
        }
        commit();
        true
    }
}

/// `canPreloadBrowsePath`: só pré-carrega com o ambiente conectado (o local sempre está).
pub fn can_preload_browse_path(fase: Option<&str>) -> bool {
    fase == Some("connected")
}
