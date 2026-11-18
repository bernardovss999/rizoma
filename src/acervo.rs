//! O Acervo organizado: todas as notas do vault por pasta, tipo, tag e data.
//!
//! A fonte é o índice local que o plugin do Obsidian mantém em `%LOCALAPPDATA%\Rizoma\knowledge\index.sqlite`
//! (caminho, título, tipo, data e tamanho de cada nota), aberto em modo somente leitura. O tipo, as tags e o
//! status vêm do cabeçalho YAML de cada nota, que o índice guarda no primeiro trecho. Nada no vault é movido,
//! renomeado ou apagado: a organização é só da visualização.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Doc {
    pub path: String,
    #[serde(default)]
    pub title: String,
    /// Classe do índice: `nota`, `indice`, `registro` ou `fonte-importada`.
    #[serde(default)]
    pub kind: String,
    /// Segundos desde 1970 (modificação do arquivo).
    #[serde(default)]
    pub mtime: i64,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub tags: Vec<String>,
    /// `type:` do cabeçalho da nota.
    #[serde(default, rename = "type")]
    pub note_type: String,
    #[serde(default)]
    pub status: String,
}

impl Doc {
    pub fn folder(&self) -> &str {
        self.path.rsplit_once('/').map(|(folder, _)| folder).unwrap_or("")
    }

    pub fn top(&self) -> &str {
        self.path.split_once('/').map(|(top, _)| top).unwrap_or("")
    }

    pub fn name(&self) -> &str {
        let file = self.path.rsplit('/').next().unwrap_or(&self.path);
        file.strip_suffix(".md").unwrap_or(file)
    }

    /// `aaaa-mm` da data de modificação.
    pub fn month(&self) -> String {
        let (y, m, _) = civil(self.mtime.div_euclid(86_400));
        format!("{y:04}-{m:02}")
    }

    pub fn date(&self) -> String {
        let (y, m, d) = civil(self.mtime.div_euclid(86_400));
        format!("{d:02}/{m:02}/{y}")
    }
}

fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Nome das pastas de primeiro nível do vault Rizoma.
pub fn area_name(top: &str) -> &str {
    match top {
        "00-inbox" => "Entrada",
        "01-dashboard" => "Painéis e índices",
        "02-identidade" => "Identidade",
        "03-projetos" => "Projetos",
        "04-areas" => "Áreas",
        "05-conhecimento" => "Conhecimento",
        "06-registros" => "Registros",
        "07-modelos" => "Modelos",
        "08-rotinas" => "Rotinas",
        "99-arquivo" => "Arquivo",
        "" => "Raiz do vault",
        other => other,
    }
}

pub fn kind_name(kind: &str) -> &str {
    match kind {
        "nota" => "Notas",
        "indice" => "Índices",
        "registro" => "Registros de sessão",
        "fonte-importada" => "Fontes importadas",
        "" => "Sem classe",
        other => other,
    }
}

/// Como agrupar a lista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Folder,
    Kind,
    Type,
    Tag,
    Month,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub text: String,
    pub top: Option<String>,
    pub kind: Option<String>,
    pub tag: Option<String>,
    /// Esconde registros de sessão e fontes importadas, que são a maior parte do vault.
    pub only_notes: bool,
}

impl Filter {
    pub fn accepts(&self, doc: &Doc) -> bool {
        if self.only_notes && matches!(doc.kind.as_str(), "registro" | "fonte-importada") {
            return false;
        }
        if self.top.as_deref().is_some_and(|top| doc.top() != top) {
            return false;
        }
        if self.kind.as_deref().is_some_and(|kind| doc.kind != kind) {
            return false;
        }
        if self.tag.as_deref().is_some_and(|tag| !doc.tags.iter().any(|t| t == tag)) {
            return false;
        }
        let text = self.text.trim().to_lowercase();
        text.is_empty() || doc.title.to_lowercase().contains(&text) || doc.path.to_lowercase().contains(&text)
    }
}

/// Contagem por chave, da maior para a menor (empate em ordem alfabética).
pub fn counts<'a>(docs: impl IntoIterator<Item = &'a Doc>, key: impl Fn(&'a Doc) -> Vec<String>) -> Vec<(String, usize)> {
    let mut map = BTreeMap::<String, usize>::new();
    for doc in docs {
        for value in key(doc) {
            *map.entry(value).or_default() += 1;
        }
    }
    let mut list: Vec<_> = map.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list
}

pub fn group_key(doc: &Doc, group: Group) -> Vec<String> {
    match group {
        Group::Folder => vec![doc.folder().to_owned()],
        Group::Kind => vec![doc.kind.clone()],
        Group::Type => vec![if doc.note_type.is_empty() { "sem tipo".into() } else { doc.note_type.clone() }],
        Group::Tag if doc.tags.is_empty() => vec!["sem tag".into()],
        Group::Tag => doc.tags.clone(),
        Group::Month => vec![doc.month()],
    }
}

/// Grupos com as notas de cada um. Por mês, o mais recente primeiro; nos outros, o maior primeiro.
/// Dentro do grupo, a nota modificada por último vem primeiro.
pub fn grouped<'a>(docs: &'a [Doc], filter: &Filter, group: Group) -> Vec<(String, Vec<&'a Doc>)> {
    let mut map = BTreeMap::<String, Vec<&Doc>>::new();
    for doc in docs.iter().filter(|doc| filter.accepts(doc)) {
        for key in group_key(doc, group) {
            map.entry(key).or_default().push(doc);
        }
    }
    let mut list: Vec<_> = map.into_iter().collect();
    for (_, items) in &mut list {
        items.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.path.cmp(&b.path)));
    }
    if group == Group::Month {
        list.reverse();
    } else {
        list.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    }
    list
}

/// Tamanho legível: `830 B`, `12 KB`, `1,4 MB`.
pub fn human_size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{} KB", bytes / 1024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0).replace('.', ","),
    }
}

/// O script que lê o índice local. Só abre o banco em modo somente leitura.
pub const ACERVO_PY: &str = r##"
import json, os, sqlite3, re
from pathlib import Path
index = Path(os.environ.get("RIZOMA_KNOWLEDGE") or (Path(os.environ["LOCALAPPDATA"]) / "Rizoma" / "knowledge" / "index.sqlite"))
db = sqlite3.connect(index.as_uri() + "?mode=ro", uri=True, timeout=10)
heads = {}
for path, body in db.execute("SELECT path, body FROM chunks WHERE start = 1"):
    heads.setdefault(path, body or "")
def clean(value):
    return value.strip().strip('"').strip("'").strip()
def front(text):
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---": return {}
    meta, key = {}, None
    for line in lines[1:80]:
        if line.strip() == "---": break
        if re.match(r"^[A-Za-z_][\w-]*:", line):
            key, _, value = line.partition(":")
            key = key.strip(); value = value.strip()
            if value.startswith("["):
                meta[key] = [clean(v) for v in value.strip("[]").split(",") if clean(v)]
            elif value:
                meta[key] = clean(value)
            else:
                meta[key] = []
        elif key and line.strip().startswith("- ") and isinstance(meta.get(key), list):
            item = clean(line.strip()[2:])
            if item and ":" not in item: meta[key].append(item)
    return meta
out = []
for path, mtime, size, title, kind in db.execute("SELECT path, mtime, size, title, kind FROM docs"):
    meta = front(heads.get(path, ""))
    tags = meta.get("tags") or []
    if isinstance(tags, str): tags = [t.strip() for t in tags.split(",") if t.strip()]
    out.append({"path": path, "title": title or "", "kind": kind or "", "mtime": int((mtime or 0) // 1_000_000_000),
        "size": size or 0, "tags": [t.lstrip("#") for t in tags][:12],
        "type": meta.get("type") if isinstance(meta.get("type"), str) else "",
        "status": meta.get("status") if isinstance(meta.get("status"), str) else ""})
db.close()
print(json.dumps(out, ensure_ascii=False))
"##;

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(path: &str, kind: &str, tags: &[&str], mtime: i64) -> Doc {
        Doc {
            path: path.into(),
            title: path.rsplit('/').next().unwrap().trim_end_matches(".md").into(),
            kind: kind.into(),
            mtime,
            tags: tags.iter().map(|t| t.to_string()).collect(),
            ..Default::default()
        }
    }

    fn sample() -> Vec<Doc> {
        vec![
            doc("03-projetos/ativos/rizoma.md", "nota", &["projeto", "rizoma"], 1_794_900_000),
            doc("05-conhecimento/conceitos/zettel.md", "nota", &["metodologia"], 1_786_531_067),
            doc("06-registros/hermes/turno-1.md", "registro", &["hermes", "registro"], 1_794_970_728),
            doc("05-conhecimento/integracoes/drive-1.md", "fonte-importada", &[], 1_790_000_000),
        ]
    }

    #[test]
    fn pasta_area_nome_e_data_da_nota() {
        let d = &sample()[0];
        assert_eq!((d.top(), d.folder(), d.name()), ("03-projetos", "03-projetos/ativos", "rizoma"));
        assert_eq!(area_name(d.top()), "Projetos");
        assert_eq!(doc("solta.md", "nota", &[], 0).folder(), "");
        assert_eq!(doc("x.md", "nota", &[], 1_794_970_728).date(), "18/11/2026");
        assert_eq!(doc("x.md", "nota", &[], 1_794_970_728).month(), "2026-11");
    }

    #[test]
    fn filtros_combinam_texto_area_classe_e_tag() {
        let docs = sample();
        let all = Filter::default();
        assert_eq!(docs.iter().filter(|d| all.accepts(d)).count(), 4);
        let notes = Filter { only_notes: true, ..Default::default() };
        assert_eq!(docs.iter().filter(|d| notes.accepts(d)).count(), 2, "esconde registros e fontes importadas");
        let tag = Filter { tag: Some("metodologia".into()), ..Default::default() };
        assert_eq!(docs.iter().filter(|d| tag.accepts(d)).count(), 1);
        let text = Filter { text: "RIZOMA".into(), top: Some("03-projetos".into()), ..Default::default() };
        assert_eq!(docs.iter().filter(|d| text.accepts(d)).count(), 1);
        let none = Filter { text: "rizoma".into(), top: Some("06-registros".into()), ..Default::default() };
        assert_eq!(docs.iter().filter(|d| none.accepts(d)).count(), 0);
    }

    #[test]
    fn agrupa_por_pasta_tag_e_mes() {
        let docs = sample();
        let by_folder = grouped(&docs, &Filter::default(), Group::Folder);
        assert_eq!(by_folder.len(), 4);
        let by_tag = grouped(&docs, &Filter::default(), Group::Tag);
        let names: Vec<_> = by_tag.iter().map(|(k, v)| (k.as_str(), v.len())).collect();
        assert!(names.contains(&("sem tag", 1)));
        assert!(names.contains(&("hermes", 1)), "uma nota com duas tags entra nos dois grupos");
        let by_month = grouped(&docs, &Filter::default(), Group::Month);
        assert_eq!(by_month[0].0, "2026-11", "mês mais recente primeiro");
        assert_eq!(by_month[0].1[0].path, "06-registros/hermes/turno-1.md", "nota mais recente primeiro");
        let kinds = counts(&docs, |d| vec![d.kind.clone()]);
        assert_eq!(kinds[0], ("nota".into(), 2));
    }

    #[test]
    fn tamanho_legivel() {
        assert_eq!(human_size(830), "830 B");
        assert_eq!(human_size(12_400), "12 KB");
        assert_eq!(human_size(1_468_006), "1,4 MB");
    }

    /// Roda o script num índice falso, com cabeçalhos YAML nos dois formatos de lista.
    #[test]
    fn script_le_indice_falso_e_cabecalhos() {
        let Some(python) = crate::local::Local::load().ok().map(|l| l.python().to_path_buf()) else {
            eprintln!("Rizoma sem configuração local: teste do script pulado.");
            return;
        };
        let root = std::env::temp_dir().join(format!("rizoma-acervo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let index = root.join("index.sqlite");
        let setup = r##"
import sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.execute("CREATE TABLE docs(path TEXT PRIMARY KEY,mtime INTEGER,size INTEGER,hash TEXT,title TEXT,kind TEXT)")
db.execute("CREATE TABLE chunks(path, start, end, title, body)")
db.execute("INSERT INTO docs VALUES('05-conhecimento/meta.md', 1794970728413000000, 900, 'h', 'Meta', 'nota')")
db.execute("INSERT INTO docs VALUES('00-inbox/solta.md', 1786531067937000000, 10, 'h', 'Solta', 'nota')")
db.execute("INSERT INTO chunks VALUES('05-conhecimento/meta.md', 1, 20, 't', ?)", ('---\nid: \"m\"\ntype: \"colecao\"\ntags: [\"metodologia\", \"#pkm\"]\nstatus: \"ativo\"\nlinks:\n  - target: \"para\"\n---\n# Meta',))
db.execute("INSERT INTO chunks VALUES('00-inbox/solta.md', 1, 3, 't', ?)", ('---\ntags:\n  - inbox\n  - ideia\n---\ntexto',))
db.commit()
"##;
        assert!(std::process::Command::new(&python)
            .args(["-I", "-X", "utf8", "-c", setup])
            .arg(&index)
            .status()
            .unwrap()
            .success());
        let output = std::process::Command::new(&python)
            .args(["-I", "-X", "utf8", "-c", ACERVO_PY])
            .env("RIZOMA_KNOWLEDGE", &index)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let mut docs: Vec<Doc> = serde_json::from_slice(&output.stdout).unwrap();
        docs.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(docs[1].tags, ["metodologia", "pkm"]);
        assert_eq!((docs[1].note_type.as_str(), docs[1].status.as_str()), ("colecao", "ativo"));
        assert_eq!(docs[1].mtime, 1_794_970_728);
        assert_eq!(docs[0].tags, ["inbox", "ideia"], "lista em bloco");
    }
}
