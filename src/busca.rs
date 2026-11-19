//! Busca por relevância no segundo cérebro: um índice BM25 local das notas do Obsidian e das páginas do AI Memory.
//!
//! Este computador não tem modelo de embeddings local (sem Ollama; o AI Memory está com `embedding_provider = "none"`),
//! então não é busca por significado: é ranqueamento por relevância das palavras (BM25, como os motores de busca), com
//! acentos ignorados, palavras comuns descartadas e um radical simples do português ("integrações" acha "integração").
//! Ao contrário da busca antiga do AI Memory, não exige que todas as palavras apareçam: a nota que tem mais termos raros
//! da pergunta sobe. A mesma conta sugere "notas relacionadas" ao que está sendo escrito no compositor.
//!
//! O índice fica em cache (`busca-indice.json`) e só relê as notas que mudaram (caminho, tamanho e data).

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

const K1: f64 = 1.2;
const B: f64 = 0.75;
/// Uma nota enorme não domina o índice: só os primeiros 200 KB contam.
const MAX_BYTES: usize = 200_000;
/// Quanto do começo de cada nota vai para o Ollama.
const HEAD_CHARS: usize = 700;

const STOP: &[&str] = &[
    "que", "com", "para", "por", "uma", "uns", "umas", "dos", "das", "nos", "nas", "não", "nao", "sim", "mais", "mas", "como", "isso", "isto",
    "esse", "essa", "este", "esta", "aqui", "ali", "ele", "ela", "eles", "elas", "seu", "sua", "seus", "suas", "meu", "minha", "nosso", "nossa",
    "ser", "ter", "tem", "foi", "era", "são", "sao", "está", "esta", "estão", "estao", "vai", "vou", "faz", "fazer", "pelo", "pela", "pelos",
    "pelas", "entre", "sobre", "sem", "sob", "até", "ate", "após", "apos", "quando", "onde", "qual", "quais", "quem", "porque", "pois", "também",
    "tambem", "muito", "muita", "pouco", "cada", "todo", "toda", "todos", "todas", "outro", "outra", "mesmo", "mesma", "já", "ainda", "depois",
    "antes", "agora", "então", "entao", "the", "and", "for", "with", "this", "that", "from", "are", "was", "were", "you", "your", "not", "but",
    "have", "has", "will", "can", "all", "any", "into", "its", "our", "out", "use", "using", "http", "https", "www", "com", "md",
];

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Radical simples: plurais e as terminações mais comuns do português.
fn stem(word: &str) -> String {
    let w = word;
    for (suffix, keep) in [("coes", "cao"), ("soes", "sao"), ("oes", "ao"), ("aes", "ao"), ("ais", "al"), ("eis", "el"), ("mente", ""), ("ns", "m")] {
        if w.len() > suffix.len() + 3 && w.ends_with(suffix) {
            return format!("{}{keep}", &w[..w.len() - suffix.len()]);
        }
    }
    if w.len() > 4 && w.ends_with('s') && !w.ends_with("ss") {
        return w[..w.len() - 1].to_owned();
    }
    w.to_owned()
}

/// Os termos de um texto, na ordem.
pub fn terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut Vec<String>| {
        if word.chars().count() >= 3 && !STOP.contains(&word.as_str()) && !word.chars().all(|c| c.is_ascii_digit()) {
            out.push(stem(word));
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() {
            for l in c.to_lowercase() {
                word.push(fold(l));
            }
        } else {
            flush(&mut word, &mut out);
        }
    }
    flush(&mut word, &mut out);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Origin {
    Obsidian,
    Memory,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Doc {
    /// Caminho relativo à raiz da origem, com `/`.
    p: String,
    t: String,
    o: Origin,
    m: u64,
    z: u64,
    n: u32,
    k: Vec<(u32, u16)>,
    /// O começo do corpo, para embutir a nota no Ollama (notas de caches antigos ficam sem, e usam o título).
    #[serde(default)]
    s: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Index {
    vocab: Vec<String>,
    docs: Vec<Doc>,
    #[serde(skip)]
    ids: HashMap<String, u32>,
    #[serde(skip)]
    postings: Vec<Vec<(u32, u16)>>,
    #[serde(skip)]
    avgdl: f64,
    #[serde(skip)]
    roots: Vec<(Origin, PathBuf)>,
    /// Pasta do projeto no wiki do AI Memory (`workspace/projeto`) -> identificador do projeto (do `_meta.md`).
    #[serde(skip)]
    mem_projects: HashMap<String, String>,
}

/// Uma nota a indexar. Sem `text`, o texto vem de `file` (só lido quando a nota mudou).
pub struct Entry {
    pub origin: Origin,
    pub rel: String,
    pub mtime: u64,
    pub size: u64,
    pub title: Option<String>,
    pub text: Option<String>,
    pub file: Option<PathBuf>,
}

/// Um achado com a fonte detalhada: o projeto do AI Memory e o caminho da nota dentro da fonte.
#[derive(Clone, Debug, PartialEq)]
pub struct Located {
    pub found: Found,
    /// No AI Memory, o identificador do projeto; `None` no Obsidian ou se a pasta não diz.
    pub project: Option<String>,
    /// No vault, o caminho da nota; no AI Memory, o caminho dentro do projeto (`notes/x.md`).
    pub note_path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub origin: Origin,
    /// Caminho relativo (no Obsidian, o caminho da nota no vault).
    pub rel: String,
    pub path: PathBuf,
    pub title: String,
    pub score: f64,
    /// Quantos termos diferentes da pergunta a nota tem.
    pub matched: usize,
}

fn title_of(text: &str, rel: &str) -> String {
    let mut lines = text.lines();
    if text.starts_with("---") {
        lines.next();
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
            if let Some(t) = line.strip_prefix("title:") {
                let t = t.trim().trim_matches(['"', '\'']);
                if !t.is_empty() {
                    return t.to_owned();
                }
            }
        }
    }
    for line in lines {
        if let Some(h) = line.strip_prefix("# ") {
            return h.trim().to_owned();
        }
    }
    Path::new(rel).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| rel.to_owned())
}

/// As pastas do wiki do AI Memory são identificadores opacos (`workspace/projeto`); o `_meta.md` de cada projeto diz o
/// nome (`project: rizoma`). Lê só esses arquivos pequenos, no disco local.
fn memory_projects(roots: &[(Origin, PathBuf)]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (_, root) in roots.iter().filter(|(o, _)| *o == Origin::Memory) {
        let Ok(workspaces) = fs::read_dir(root) else { continue };
        for workspace in workspaces.flatten() {
            let Ok(projects) = fs::read_dir(workspace.path()) else { continue };
            for project in projects.flatten() {
                let Ok(meta) = fs::read_to_string(project.path().join("_meta.md")) else { continue };
                let name = meta.lines().find_map(|l| l.trim().strip_prefix("project:")).map(|n| n.trim().trim_matches(['"', '\'']).to_owned());
                if let Some(name) = name.filter(|n| !n.is_empty()) {
                    out.insert(format!("{}/{}", workspace.file_name().to_string_lossy(), project.file_name().to_string_lossy()), name);
                }
            }
        }
    }
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "node_modules" || name == "_meta.md" {
            continue;
        }
        match entry.file_type() {
            Ok(t) if t.is_dir() => walk(root, &path, out),
            Ok(t) if t.is_file() && name.to_lowercase().ends_with(".md") => {
                let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                out.push((rel, path));
            }
            _ => {}
        }
    }
}

impl Index {
    fn term_id(&mut self, term: &str) -> u32 {
        if let Some(id) = self.ids.get(term) {
            return *id;
        }
        let id = self.vocab.len() as u32;
        self.vocab.push(term.to_owned());
        self.ids.insert(term.to_owned(), id);
        id
    }

    fn finish(&mut self) {
        self.ids = self.vocab.iter().enumerate().map(|(i, t)| (t.clone(), i as u32)).collect();
        self.postings = vec![Vec::new(); self.vocab.len()];
        let mut total = 0u64;
        for (d, doc) in self.docs.iter().enumerate() {
            total += doc.n as u64;
            for &(t, tf) in &doc.k {
                if let Some(list) = self.postings.get_mut(t as usize) {
                    list.push((d as u32, tf));
                }
            }
        }
        self.avgdl = if self.docs.is_empty() { 1.0 } else { total as f64 / self.docs.len() as f64 };
    }

    pub fn len(&self) -> usize {
        self.docs.len()
    }

    fn add(&mut self, origin: Origin, rel: String, text: &str, title: Option<String>, mtime: u64, size: u64) {
        let mut cut = text.len().min(MAX_BYTES);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let body = &text[..cut];
        let title = title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| title_of(body, &rel));
        // O título e o caminho pesam como o texto, uma vez cada.
        let mut counts: HashMap<u32, u16> = HashMap::new();
        let mut n = 0u32;
        for term in terms(&title).into_iter().chain(terms(&rel.replace(['/', '-', '_'], " "))).chain(terms(body)) {
            let id = self.term_id(&term);
            let c = counts.entry(id).or_insert(0);
            *c = c.saturating_add(1);
            n += 1;
        }
        let mut k: Vec<(u32, u16)> = counts.into_iter().collect();
        k.sort_unstable();
        let head: String = body.chars().take(HEAD_CHARS).collect();
        self.docs.push(Doc { p: rel, t: title, o: origin, m: mtime, z: size, n, k, s: head });
    }

    /// Monta ou atualiza o índice lendo os arquivos das pastas: relê só o que mudou desde o cache.
    pub fn build(cache: Option<Index>, roots: &[(Origin, PathBuf)], progress: &mut dyn FnMut(usize, usize)) -> Index {
        let mut entries = Vec::new();
        for (origin, root) in roots {
            let mut list = Vec::new();
            walk(root, root, &mut list);
            for (rel, path) in list {
                let Ok(meta) = fs::metadata(&path) else { continue };
                let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                entries.push(Entry { origin: *origin, rel, mtime, size: meta.len(), title: None, text: None, file: Some(path) });
            }
        }
        Self::build_entries(cache, roots, entries, progress)
    }

    /// Monta a partir de uma lista pronta (o índice local do vault manda o texto só das notas que mudaram).
    pub fn build_entries(cache: Option<Index>, roots: &[(Origin, PathBuf)], entries: Vec<Entry>, progress: &mut dyn FnMut(usize, usize)) -> Index {
        let (old_vocab, old_docs) = cache.map(|c| (c.vocab, c.docs)).unwrap_or_default();
        let old: HashMap<(Origin, String), Doc> = old_docs.into_iter().map(|d| ((d.o, d.p.clone()), d)).collect();
        let mut index = Index { roots: roots.to_vec(), mem_projects: memory_projects(roots), ..Default::default() };
        let total = entries.len();
        for (i, entry) in entries.into_iter().enumerate() {
            if i % 200 == 0 {
                progress(i, total);
            }
            if let Some(doc) = old.get(&(entry.origin, entry.rel.clone()))
                && doc.m == entry.mtime
                && doc.z == entry.size
                && (!doc.s.is_empty() || entry.text.is_none() && entry.file.is_none() || doc.n == 0)
            {
                // Reaproveita: os ids antigos viram texto pelo vocabulário do cache e ganham ids novos.
                index.reuse(doc, &old_vocab);
                continue;
            }
            let text = match (entry.text, &entry.file) {
                (Some(text), _) => text,
                (None, Some(file)) => match fs::read(file) {
                    Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                    Err(_) => continue,
                },
                (None, None) => continue,
            };
            index.add(entry.origin, entry.rel, &text, entry.title, entry.mtime, entry.size);
        }
        progress(total, total);
        index.finish();
        index
    }

    fn reuse(&mut self, doc: &Doc, old_vocab: &[String]) {
        let mut k: Vec<(u32, u16)> = doc.k.iter().filter_map(|(t, tf)| old_vocab.get(*t as usize).map(|s| (self.term_id(s), *tf))).collect();
        k.sort_unstable();
        self.docs.push(Doc { k, ..doc.clone() });
    }

    pub fn load(path: &Path) -> Option<Index> {
        let raw = fs::read(path).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let staging = path.with_extension("tmp");
        fs::write(&staging, serde_json::to_vec(self).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::rename(&staging, path).map_err(|e| e.to_string())
    }

    /// O projeto do AI Memory e o caminho dentro dele; no Obsidian, sem projeto e o caminho do vault.
    fn project_of(&self, doc: &Doc) -> (Option<String>, String) {
        if doc.o != Origin::Memory {
            return (None, doc.p.clone());
        }
        let mut parts = doc.p.splitn(3, '/');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(workspace), Some(project), Some(rest)) => match self.mem_projects.get(&format!("{workspace}/{project}")) {
                Some(name) => (Some(name.clone()), rest.to_owned()),
                None => (None, doc.p.clone()),
            },
            _ => (None, doc.p.clone()),
        }
    }

    /// A chave, a data, o tamanho e o texto de cada nota, para a busca por significado embuti-las.
    pub fn embed_inputs(&self) -> Vec<crate::semantica::Input> {
        self.docs
            .iter()
            .map(|d| {
                let body = if d.s.is_empty() { d.p.replace(['/', '-', '_'], " ") } else { d.s.clone() };
                crate::semantica::Input { key: Self::vector_key(d), mtime: d.m, size: d.z, text: format!("{}\n{body}", d.t) }
            })
            .collect()
    }

    fn vector_key(doc: &Doc) -> String {
        crate::semantica::Vectors::key(if doc.o == Origin::Obsidian { 0 } else { 1 }, &doc.p)
    }

    /// Como `search`, dizendo de qual projeto e caminho cada nota é (para abri-la), e somando o ranking por
    /// significado quando há o vetor da consulta e os das notas.
    pub fn search_located(&self, query: &str, limit: usize, sem: Option<(&[f32], &crate::semantica::Vectors)>) -> Vec<Located> {
        self.ranking(query, sem)
            .into_iter()
            .take(limit)
            .map(|(d, score, matched)| {
                let doc = &self.docs[d as usize];
                let (project, note_path) = self.project_of(doc);
                Located { found: self.found(doc, score, matched), project, note_path }
            })
            .collect()
    }

    fn found(&self, doc: &Doc, score: f64, matched: usize) -> Found {
        let root = self.roots.iter().find(|(o, _)| *o == doc.o).map(|(_, r)| r.clone()).unwrap_or_default();
        Found { origin: doc.o, rel: doc.p.clone(), path: root.join(&doc.p), title: doc.t.clone(), score, matched }
    }

    /// As notas mais relevantes para o texto (BM25).
    pub fn search(&self, query: &str, limit: usize) -> Vec<Found> {
        self.search_with(query, limit, None)
    }

    /// BM25 e, havendo vetores, a fusão por RRF com o ranking por significado (o BM25 puro quando `sem` é `None`).
    pub fn search_with(&self, query: &str, limit: usize, sem: Option<(&[f32], &crate::semantica::Vectors)>) -> Vec<Found> {
        self.ranking(query, sem).into_iter().take(limit).map(|(d, score, matched)| self.found(&self.docs[d as usize], score, matched)).collect()
    }

    /// O ranking completo: (documento, pontuação, termos casados), melhor primeiro.
    fn ranking(&self, query: &str, sem: Option<(&[f32], &crate::semantica::Vectors)>) -> Vec<(u32, f64, usize)> {
        let mut wanted: Vec<u32> = terms(query).iter().filter_map(|t| self.ids.get(t).copied()).collect();
        wanted.sort_unstable();
        wanted.dedup();
        let n = self.docs.len() as f64;
        let mut scores: HashMap<u32, (f64, usize)> = HashMap::new();
        for t in wanted {
            let list = &self.postings[t as usize];
            let df = list.len() as f64;
            let idf = ((n - df + 0.5) / (df + 0.5) + 1.0).ln();
            for &(d, tf) in list {
                let dl = self.docs[d as usize].n as f64;
                let tf = tf as f64;
                let s = idf * tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * dl / self.avgdl.max(1.0)));
                let e = scores.entry(d).or_insert((0.0, 0));
                e.0 += s;
                e.1 += 1;
            }
        }
        let mut list: Vec<(u32, f64, usize)> = scores.into_iter().map(|(d, (s, m))| (d, s, m)).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let Some((qvec, vectors)) = sem else { return list };
        let keys: Vec<String> = self.docs.iter().map(Self::vector_key).collect();
        let semantic = vectors.rank(qvec, &keys, 100);
        if semantic.is_empty() {
            return list;
        }
        let bm25: Vec<usize> = list.iter().map(|(d, _, _)| *d as usize).collect();
        let by_doc: HashMap<u32, (f64, usize)> = list.iter().map(|(d, s, m)| (*d, (*s, *m))).collect();
        crate::semantica::fuse(&bm25, &semantic)
            .into_iter()
            .map(|d| {
                let (score, matched) = by_doc.get(&(d as u32)).copied().unwrap_or((0.0, 0));
                (d as u32, score, matched)
            })
            .collect()
    }

    /// Notas relacionadas ao que está sendo escrito: só as que casam vários termos da pergunta (2, ou 3 com 6 termos ou
    /// mais), para não sugerir ruído; entre elas, a ordem é a do BM25.
    pub fn related(&self, text: &str, limit: usize) -> Vec<Found> {
        let distinct = {
            let mut t = terms(text);
            t.sort();
            t.dedup();
            t.len()
        };
        if distinct < 3 {
            return Vec::new();
        }
        let need = if distinct >= 6 { 3 } else { 2 };
        self.search(text, limit * 4)
            .into_iter()
            .filter(|f| f.matched >= need)
            .take(limit)
            .collect()
    }
}

/// Exporta o índice local do vault (`knowledge/index.sqlite`, mantido pelo plugin do Rizoma no Obsidian) como uma
/// linha JSON por nota. Notas que constam do arquivo `conhecidas` com a mesma data e tamanho saem sem o texto: o
/// índice reaproveita os termos do cache. Assim o Rizoma não precisa abrir as 8 mil notas no Google Drive.
const EXPORT_VAULT: &str = r#"
import json, sqlite3, sys
db, known_path = sys.argv[1], sys.argv[2]
known = {}
with open(known_path, encoding="utf-8") as f:
    for line in f:
        p, m, z = line.rstrip("\n").split("\t")
        known[p] = (int(m), int(z))
c = sqlite3.connect("file:" + db + "?mode=ro", uri=True)
docs = [(p, int(m or 0), int(z or 0), t or "") for p, m, z, t in c.execute("select path, mtime, size, title from docs")]
changed = {p for p, m, z, _ in docs if known.get(p) != (m, z)}
bodies = {}
if changed:
    # Uma leitura só da tabela de trechos (a coluna path não é indexada no FTS).
    for path, start, body in c.execute("select path, start, body from chunks"):
        if path in changed:
            bodies.setdefault(path, []).append((int(start or 0), body or ""))
out = sys.stdout.buffer
for p, m, z, t in docs:
    row = {"p": p, "m": m, "z": z, "t": t}
    if p in changed:
        row["b"] = "\n".join(b for _, b in sorted(bodies.get(p, [])))
    out.write(json.dumps(row, ensure_ascii=False).encode("utf-8") + b"\n")
"#;

#[derive(Deserialize)]
struct Exported {
    p: String,
    m: u64,
    z: u64,
    #[serde(default)]
    t: String,
    #[serde(default)]
    b: Option<String>,
}

fn vault_entries(python: &Path, db: &Path, cache: Option<&Index>, work: &Path) -> Result<Vec<Entry>, String> {
    let known: String = cache
        .map(|c| c.docs.iter().filter(|d| d.o == Origin::Obsidian && !d.s.is_empty()).map(|d| format!("{}\t{}\t{}\n", d.p, d.m, d.z)).collect())
        .unwrap_or_default();
    let known_path = work.join("busca-conhecidas.tsv");
    let script = work.join("busca-exportar.py");
    fs::write(&known_path, known).map_err(|e| e.to_string())?;
    fs::write(&script, EXPORT_VAULT).map_err(|e| e.to_string())?;
    let mut command = std::process::Command::new(python);
    command.args(["-B", "-X", "utf8"]).arg(&script).arg(db).arg(&known_path);
    let output = crate::local::hidden(&mut command).output().map_err(|e| e.to_string());
    let _ = fs::remove_file(&known_path);
    let _ = fs::remove_file(&script);
    let output = output?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).chars().take(400).collect());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Exported>(l).ok())
        .map(|e| Entry { origin: Origin::Obsidian, rel: e.p, mtime: e.m, size: e.z, title: Some(e.t), text: e.b, file: None })
        .collect())
}

/// Monta o índice do Rizoma: carrega o cache, relê só o que mudou e grava o cache de novo. Roda em segundo plano.
/// O vault vem do índice local do Obsidian; sem ele (ou sem Python), as notas são lidas das pastas.
pub fn refresh(data_dir: &Path, python: &Path, vault: &Path, memory_wiki: &Path) -> Index {
    let cache_path = data_dir.join("busca-indice.json");
    let cache = Index::load(&cache_path);
    let roots = vec![(Origin::Obsidian, vault.to_path_buf()), (Origin::Memory, memory_wiki.to_path_buf())];
    let db = data_dir.parent().map(|p| p.join("knowledge").join("index.sqlite")).filter(|p| p.is_file()).or_else(|| {
        std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Rizoma").join("knowledge").join("index.sqlite")).filter(|p| p.is_file())
    });
    let vault_list = db.and_then(|db| vault_entries(python, &db, cache.as_ref(), data_dir).ok());
    let index = match vault_list {
        Some(mut entries) => {
            let mut memory = Vec::new();
            walk(memory_wiki, memory_wiki, &mut memory);
            for (rel, path) in memory {
                let Ok(meta) = fs::metadata(&path) else { continue };
                let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                entries.push(Entry { origin: Origin::Memory, rel, mtime, size: meta.len(), title: None, text: None, file: Some(path) });
            }
            Index::build_entries(cache, &roots, entries, &mut |_, _| {})
        }
        None => Index::build(cache, &roots, &mut |_, _| {}),
    };
    let _ = index.save(&cache_path);
    index
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn termos_sem_acento_sem_palavras_comuns_e_com_radical() {
        assert_eq!(terms("As integrações com o WhatsApp não funcionam"), vec!["integracao", "whatsapp", "funcionam"]);
        assert_eq!(terms("Padarias, cafés e PÃES"), vec!["padaria", "cafe", "paes"]);
        assert_eq!(stem("lojas"), "loja");
        assert_eq!(stem("visualmente"), "visual");
        assert!(terms("de o a 2026 e").is_empty());
    }

    fn sample() -> (PathBuf, Index) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("rizoma-busca-{}-{}-{n}", std::process::id(), crate::threads::now_ms()));
        let vault = root.join("vault");
        let mem = root.join("mem");
        fs::create_dir_all(vault.join("clientes")).unwrap();
        fs::create_dir_all(mem.join("p").join("notes")).unwrap();
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("clientes/padaria.md"), "---\ntitle: Padaria Sabor\n---\nSite da padaria com cardápio e pedidos pelo WhatsApp. Integração com WhatsApp Business.").unwrap();
        fs::write(vault.join("clientes/oficina.md"), "# Oficina do Zé\nAgendamento de revisões e orçamento de peças.").unwrap();
        fs::write(vault.join("receitas.md"), "Pão de fermentação natural, farinha e água. Padaria caseira.").unwrap();
        fs::write(vault.join(".obsidian/ignorar.md"), "WhatsApp WhatsApp WhatsApp").unwrap();
        fs::write(mem.join("p").join("_meta.md"), "WhatsApp").unwrap();
        fs::write(mem.join("p/notes/decisao.md"), "# Decisão: atendimento\nAtendimento pelo WhatsApp com IA para padarias e lojas locais.").unwrap();
        let roots = vec![(Origin::Obsidian, vault), (Origin::Memory, mem)];
        let index = Index::build(None, &roots, &mut |_, _| {});
        (root, index)
    }

    #[test]
    fn bm25_ranqueia_sem_exigir_todas_as_palavras() {
        let (root, index) = sample();
        assert_eq!(index.len(), 4, "ignora .obsidian e _meta.md");
        let found = index.search("integrações whatsapp da padaria", 5);
        assert_eq!(found[0].title, "Padaria Sabor");
        assert_eq!(found[0].rel, "clientes/padaria.md");
        assert!(found.iter().any(|f| f.origin == Origin::Memory && f.title == "Decisão: atendimento"), "AI Memory entra junto");
        assert!(found.iter().all(|f| f.title != "Oficina do Zé"), "nota sem nenhum termo não aparece");
        assert!(index.search("palavrasquenaoexistem", 5).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn notas_relacionadas_so_com_relevancia_suficiente() {
        let (root, index) = sample();
        assert!(index.related("oi tudo bem", 3).is_empty(), "texto curto não sugere");
        let r = index.related("Vamos melhorar a integração do WhatsApp no site da padaria", 3);
        assert_eq!(r.first().map(|f| f.title.as_str()), Some("Padaria Sabor"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cache_reaproveita_notas_iguais_e_rele_as_que_mudaram() {
        let (root, index) = sample();
        let cache = root.join("indice.json");
        index.save(&cache).unwrap();
        let note = root.join("vault/clientes/oficina.md");
        fs::write(&note, "# Oficina do Zé\nAgora também faz pintura automotiva e funilaria.").unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        fs::File::options().write(true).open(&note).unwrap().set_modified(later).unwrap();
        let roots = vec![(Origin::Obsidian, root.join("vault")), (Origin::Memory, root.join("mem"))];
        let again = Index::build(Index::load(&cache), &roots, &mut |_, _| {});
        again.save(&cache).unwrap();
        assert_eq!(again.len(), 4);
        assert_eq!(again.search("funilaria pintura", 3)[0].title, "Oficina do Zé", "a nota mudada foi relida");
        assert_eq!(again.search("integração whatsapp padaria", 3)[0].title, "Padaria Sabor", "as iguais vieram do cache com os termos certos");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn nota_do_ai_memory_diz_o_projeto_e_o_caminho_dentro_dele() {
        let root = std::env::temp_dir().join(format!("rizoma-busca-proj-{}-{}", std::process::id(), crate::threads::now_ms()));
        let project = root.join("mem/ws-1/proj-9");
        fs::create_dir_all(project.join("notes")).unwrap();
        fs::write(project.join("_meta.md"), "---
project: sabor-na-brasa
type: Scope Manifest
---
").unwrap();
        fs::write(project.join("notes/decisao.md"), "# Decisão do cardápio
Usar brasa de carvão.").unwrap();
        let roots = vec![(Origin::Memory, root.join("mem"))];
        let index = Index::build(None, &roots, &mut |_, _| {});
        let found = index.search_located("cardápio carvão", 3, None);
        assert_eq!(found[0].project.as_deref(), Some("sabor-na-brasa"));
        assert_eq!(found[0].note_path, "notes/decisao.md");
        let _ = fs::remove_dir_all(&root);
    }
}
