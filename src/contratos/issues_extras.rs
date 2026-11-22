//! O que o serviço de issues do T3 tem além de título, corpo e estado: etiquetas, responsáveis, os candidatos de
//! cada um (`candidates`) e os modelos de issue do repositório (`templates`, de `.github/ISSUE_TEMPLATE`). Ficam ao
//! lado da lista, em `issues-extras.json`, por chave de issue; no GitHub a escrita passa antes pela `gh`.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/server/src/issue/IssueService.ts`
//! (`templates`, `candidates`, `update` com etiquetas e responsáveis) e o leitor de modelos do
//! `packages/source-control-github` (`issueTemplates`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "issues-extras.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extras {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assignees: Vec<String>,
}

pub type Mapa = BTreeMap<String, Extras>;

pub fn load(path: &Path) -> Mapa {
    std::fs::read_to_string(path).ok().and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()).unwrap_or_default()
}

pub fn save(path: &Path, mapa: &Mapa) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(mapa).unwrap_or_else(|_| "{}".into()))?;
    std::fs::rename(&tmp, path)
}

/// Põe `valor` (aparado) em `lista` se ainda não estiver, sem diferenciar maiúsculas. Devolve se mudou.
fn por(lista: &mut Vec<String>, valor: &str) -> bool {
    let v = valor.trim().trim_start_matches('@');
    if v.is_empty() || v.chars().count() > 100 || lista.iter().any(|x| x.eq_ignore_ascii_case(v)) {
        return false;
    }
    lista.push(v.to_owned());
    true
}

fn tirar(lista: &mut Vec<String>, valor: &str) -> bool {
    let v = valor.trim().trim_start_matches('@');
    let antes = lista.len();
    lista.retain(|x| !x.eq_ignore_ascii_case(v));
    lista.len() != antes
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Campo {
    Etiqueta,
    Responsavel,
}

/// Acrescenta ou tira uma etiqueta/responsável da issue `key`. Devolve se algo mudou.
pub fn alterar(mapa: &mut Mapa, key: &str, campo: Campo, valor: &str, acrescentar: bool) -> bool {
    let extras = mapa.entry(key.to_owned()).or_default();
    let lista = match campo {
        Campo::Etiqueta => &mut extras.labels,
        Campo::Responsavel => &mut extras.assignees,
    };
    let mudou = if acrescentar { por(lista, valor) } else { tirar(lista, valor) };
    if extras.labels.is_empty() && extras.assignees.is_empty() {
        mapa.remove(key);
    }
    mudou
}

/// `candidates`: o que o repositório oferece (lido da `gh`) mais o que já está em uso, sem repetir, em ordem.
pub fn candidatos(mapa: &Mapa, campo: Campo, do_rastreador: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in do_rastreador.iter().cloned().chain(mapa.values().flat_map(|e| match campo {
        Campo::Etiqueta => e.labels.clone(),
        Campo::Responsavel => e.assignees.clone(),
    })) {
        por(&mut out, &v);
    }
    out.sort_by_key(|v| v.to_lowercase());
    out
}

/// Os argumentos da `gh` para etiqueta/responsável numa issue `dono/repo#n`.
pub fn gh_args(key: &str, campo: Campo, valor: &str, acrescentar: bool) -> Option<Vec<String>> {
    let (repo, numero) = key.rsplit_once('#')?;
    let numero: u64 = numero.parse().ok().filter(|n| *n > 0)?;
    let (dono, nome) = repo.split_once('/')?;
    let valor = valor.trim().trim_start_matches('@');
    if dono.is_empty() || nome.is_empty() || nome.contains('/') || valor.is_empty() {
        return None;
    }
    let bandeira = match (campo, acrescentar) {
        (Campo::Etiqueta, true) => "--add-label",
        (Campo::Etiqueta, false) => "--remove-label",
        (Campo::Responsavel, true) => "--add-assignee",
        (Campo::Responsavel, false) => "--remove-assignee",
    };
    Some(["issue", "edit", &numero.to_string(), "--repo", repo, bandeira, valor].map(str::to_owned).to_vec())
}

/// `gh label list --json name` → nomes.
pub fn ler_etiquetas_gh(saida: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct L {
        name: String,
    }
    serde_json::from_str::<Vec<L>>(saida.trim()).map(|v| v.into_iter().map(|l| l.name).collect()).unwrap_or_default()
}

/// `gh api repos/R/assignees` → logins.
pub fn ler_responsaveis_gh(saida: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct A {
        login: String,
    }
    serde_json::from_str::<Vec<A>>(saida.trim()).map(|v| v.into_iter().map(|a| a.login).collect()).unwrap_or_default()
}

/// Um modelo de issue do repositório.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Modelo {
    pub arquivo: String,
    pub nome: String,
    pub sobre: String,
    pub titulo: String,
    pub corpo: String,
    pub etiquetas: Vec<String>,
    pub responsaveis: Vec<String>,
}

fn sem_aspas(v: &str) -> String {
    let v = v.trim();
    let v = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\''))).unwrap_or(v);
    v.trim().to_owned()
}

/// `bug, ui` ou `["bug", "ui"]` ou `[bug]`.
fn lista(v: &str) -> Vec<String> {
    let v = v.trim().trim_start_matches('[').trim_end_matches(']');
    v.split(',').map(sem_aspas).filter(|s| !s.is_empty()).collect()
}

/// Modelo em Markdown com cabeçalho `---` (name, about, title, labels, assignees).
pub fn ler_modelo_md(arquivo: &str, texto: &str) -> Option<Modelo> {
    let texto = texto.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let resto = texto.strip_prefix("---\n")?;
    let (cabeca, corpo) = resto.split_once("\n---").map(|(c, b)| (c, b.strip_prefix('\n').unwrap_or(b)))?;
    let mut m = Modelo { arquivo: arquivo.to_owned(), corpo: corpo.trim().to_owned(), ..Default::default() };
    for linha in cabeca.lines() {
        let Some((k, v)) = linha.split_once(':') else { continue };
        match k.trim() {
            "name" => m.nome = sem_aspas(v),
            "about" => m.sobre = sem_aspas(v),
            "title" => m.titulo = sem_aspas(v),
            "labels" => m.etiquetas = lista(v),
            "assignees" => m.responsaveis = lista(v),
            _ => {}
        }
    }
    (!m.nome.is_empty()).then_some(m)
}

/// Formulário de issue em YAML (`name`, `description`, `title`, `labels` e os `label:` dos campos viram seções).
pub fn ler_modelo_yml(arquivo: &str, texto: &str) -> Option<Modelo> {
    let mut m = Modelo { arquivo: arquivo.to_owned(), ..Default::default() };
    let mut secoes = Vec::new();
    for linha in texto.lines() {
        let topo = !linha.starts_with([' ', '\t', '-']);
        let Some((k, v)) = linha.trim().trim_start_matches("- ").split_once(':') else { continue };
        match (topo, k.trim()) {
            (true, "name") => m.nome = sem_aspas(v),
            (true, "description") => m.sobre = sem_aspas(v),
            (true, "title") => m.titulo = sem_aspas(v),
            (true, "labels") => m.etiquetas = lista(v),
            (true, "assignees") => m.responsaveis = lista(v),
            (false, "label") if !sem_aspas(v).is_empty() => secoes.push(format!("### {}\n\n", sem_aspas(v))),
            _ => {}
        }
    }
    m.corpo = secoes.concat().trim_end().to_owned();
    (!m.nome.is_empty()).then_some(m)
}

/// `templates`: os modelos de `.github/ISSUE_TEMPLATE` na pasta, por nome de arquivo (o `config.yml` não é modelo).
pub fn modelos(pasta: &Path) -> Vec<Modelo> {
    let dir = pasta.join(".github").join("ISSUE_TEMPLATE");
    let Ok(entradas) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut arquivos: Vec<_> = entradas.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
    arquivos.sort();
    arquivos
        .iter()
        .filter_map(|p| {
            let nome = p.file_name()?.to_string_lossy().into_owned();
            let ext = p.extension()?.to_string_lossy().to_lowercase();
            if nome.eq_ignore_ascii_case("config.yml") || nome.eq_ignore_ascii_case("config.yaml") {
                return None;
            }
            let texto = std::fs::read_to_string(p).ok()?;
            match ext.as_str() {
                "md" => ler_modelo_md(&nome, &texto),
                "yml" | "yaml" => ler_modelo_yml(&nome, &texto),
                _ => None,
            }
        })
        .collect()
}
