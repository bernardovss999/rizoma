//! Lógica pura do painel de diff: classificação de arquivos (testes/mocks/gerados/docs),
//! ocultar testes, comentários de revisão e pareamento lado a lado.

#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum Tipo {
    Code,
    Tests,
    Mocks,
    Generated,
    Docs,
}

const GERADOS: &[&str] = &[
    "bun.lock", "bun.lockb", "cargo.lock", "composer.lock", "deno.lock", "flake.lock", "gemfile.lock", "go.sum",
    "gradle.lockfile", "mix.lock", "npm-shrinkwrap.json", "package-lock.json", "packages.lock.json", "pipfile.lock",
    "pnpm-lock.yaml", "podfile.lock", "poetry.lock", "pubspec.lock", "uv.lock", "yarn.lock",
];
const DIRS_GERADOS: &[&str] = &["__generated__", "_generated", "generated"];
const DIRS_MOCK: &[&str] =
    &["__fixtures__", "__mocks__", "__snapshots__", "fakes", "fixture", "fixtures", "mock", "mocks", "stubs", "testdata"];
const DIRS_TESTE: &[&str] = &["__tests__", "__test__", "cypress", "e2e", "evals", "spec", "specs", "test", "tests"];

fn extensao(nome: &str) -> Option<&str> {
    nome.rfind('.').filter(|i| *i + 1 < nome.len()).map(|i| &nome[i + 1..])
}

fn nome_gerado(n: &str) -> bool {
    n.contains(".generated.")
        || n.contains(".gen.")
        || n.ends_with(".g.dart")
        || n.ends_with(".pb.go")
        || n.ends_with("_pb2.py")
        || n.ends_with("_pb2_grpc.py")
        || n.ends_with(".pb.cc")
        || n.ends_with(".pb.h")
        || n.ends_with(".min.js")
        || n.ends_with(".min.css")
        || n.ends_with(".js.map")
        || n.ends_with(".css.map")
}

fn nome_mock(nome: &str) -> bool {
    if nome.ends_with(".snap") {
        return true;
    }
    let partes: Vec<&str> = nome.split('.').collect();
    if partes.len() >= 3 {
        let pen = partes[partes.len() - 2];
        if ["mock", "mocks", "fixture", "fixtures", "stub", "stubs", "fake", "fakes"].contains(&pen) {
            return true;
        }
    }
    for p in ["mocks", "mock", "fixtures", "fixture", "stubs", "stub", "fakes", "fake"] {
        if let Some(resto) = nome.strip_prefix(p) {
            match resto.chars().next() {
                None => return true,
                Some(c) if c == '-' || c == '_' || c == '.' || c.is_ascii_uppercase() => return true,
                _ => {}
            }
        }
    }
    false
}

fn nome_teste(nome: &str) -> bool {
    let baixo = nome.to_lowercase();
    let partes: Vec<&str> = baixo.split('.').collect();
    if partes.len() >= 3 {
        let pen = partes[partes.len() - 2];
        if ["test", "spec", "e2e", "eval", "stories"].contains(&pen) {
            return true;
        }
    }
    if let Some(i) = baixo.rfind('.') {
        let base = &baixo[..i];
        if base.ends_with("_test") || base.ends_with("_spec") {
            return true;
        }
    }
    if baixo.starts_with("test_") && baixo.len() > 8 && baixo.ends_with(".py") {
        return true;
    }
    if baixo == "conftest.py" {
        return true;
    }
    if partes.len() >= 3 && (partes[0] == "vitest" || partes[0] == "jest") && partes[1] == "setup" {
        return true;
    }
    if let Some(ext) = extensao(nome) {
        if ["java", "kt", "kts", "scala", "groovy", "cs", "php", "swift", "m"].contains(&ext) {
            let base = &nome[..nome.len() - ext.len() - 1];
            return base.ends_with("Test") || base.ends_with("Tests") || base.ends_with("Spec");
        }
    }
    false
}

fn nome_docs(nome: &str) -> bool {
    let baixo = nome.to_lowercase();
    let eh_doc = extensao(&baixo).map(|e| ["md", "mdx", "markdown", "rst", "adoc", "txt"].contains(&e)).unwrap_or(false);
    if !eh_doc {
        return false;
    }
    let nao_doc = baixo == "robots.txt"
        || baixo == "llms.txt"
        || baixo == "cmakelists.txt"
        || ((baixo.starts_with("requirements") || baixo.starts_with("constraints")) && baixo.ends_with(".txt"));
    !nao_doc
}

pub(in crate::desktop) fn classify_changed_file(path: &str) -> Tipo {
    let norm = path.replace('\\', "/");
    let mut segs: Vec<&str> = norm.split('/').collect();
    let nome = segs.pop().unwrap_or("");
    let dirs: Vec<String> = segs.iter().map(|s| s.to_lowercase()).collect();
    let em = |set: &[&str]| dirs.iter().any(|d| set.contains(&d.as_str()));
    if GERADOS.contains(&nome.to_lowercase().as_str()) || nome_gerado(nome) || em(DIRS_GERADOS) {
        return Tipo::Generated;
    }
    if nome_mock(nome) || em(DIRS_MOCK) {
        return Tipo::Mocks;
    }
    if nome_teste(nome) || em(DIRS_TESTE) {
        return Tipo::Tests;
    }
    if nome_docs(nome) {
        return Tipo::Docs;
    }
    Tipo::Code
}

pub(in crate::desktop) fn is_test_changed_file(path: &str) -> bool {
    matches!(classify_changed_file(path), Tipo::Tests | Tipo::Mocks)
}

/// Mostra o arquivo? Com "ocultar testes" ligado, só o arquivo selecionado de teste escapa.
pub(in crate::desktop) fn visible_with_hide_tests(hide: bool, path: &str, selected: Option<&str>) -> bool {
    !hide || selected == Some(path) || !is_test_changed_file(path)
}

// ---------- comentários de revisão ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::desktop) struct ReviewComment {
    pub id: String,
    pub section_id: String,
    pub section_title: String,
    pub file_path: String,
    pub start_index: usize,
    pub end_index: usize,
    pub range_label: String,
    pub text: String,
    pub diff: String,
    pub fence_language: String,
}

pub(in crate::desktop) fn format_review_comment_fence(language: &str, contents: &str) -> String {
    let mut maior = 0usize;
    let mut atual = 0usize;
    for c in contents.chars() {
        if c == '`' {
            atual += 1;
            maior = maior.max(atual);
        } else {
            atual = 0;
        }
    }
    let cerca = "`".repeat(3.max(maior + 1));
    format!("{cerca}{language}\n{}\n{cerca}", contents.trim_end())
}

pub(in crate::desktop) fn infer_fence_language(path: &str) -> String {
    let norm = path.replace('\\', "/");
    let nome = norm.rsplit('/').next().unwrap_or("").to_lowercase();
    if let Some(i) = nome.rfind('.') {
        if i > 0 && i + 1 < nome.len() {
            return nome[i + 1..].to_string();
        }
    }
    if nome.starts_with('.') && nome.len() > 1 {
        return nome[1..].to_string();
    }
    "text".into()
}

pub(in crate::desktop) fn build_file_review_comment(
    id: &str,
    file_path: &str,
    start_line: usize,
    end_line: usize,
    text: &str,
    contents: &str,
) -> ReviewComment {
    let start = start_line.min(end_line).max(1);
    let end = start.max(start_line.max(end_line));
    let selecionadas: Vec<&str> = contents.split('\n').skip(start - 1).take(end - start + 1).collect();
    ReviewComment {
        id: id.into(),
        section_id: format!("file:{file_path}"),
        section_title: "Comentário no arquivo".into(),
        file_path: file_path.into(),
        start_index: start - 1,
        end_index: end - 1,
        range_label: if start == end { format!("L{start}") } else { format!("L{start} a L{end}") },
        text: text.trim().into(),
        diff: selecionadas.join("\n"),
        fence_language: infer_fence_language(file_path),
    }
}

/// Texto que vai ao agente: cabeçalho, trecho em cerca de crases e o comentário.
pub(in crate::desktop) fn review_comment_prompt(c: &ReviewComment) -> String {
    format!(
        "{} ({})\n{}\n\n{}",
        c.file_path,
        c.range_label,
        format_review_comment_fence(&c.fence_language, &c.diff),
        c.text
    )
}

// ---------- caminho do diff no workspace ----------

/// Caminho relativo do diff -> absoluto dentro da raiz (aceita `a/` e `b/` do git).
pub(in crate::desktop) fn resolve_diff_path_for_workspace(cwd: &str, path: &str) -> String {
    let p = path.replace('\\', "/");
    let p = p.strip_prefix("a/").or_else(|| p.strip_prefix("b/")).unwrap_or(&p).to_string();
    let cwd = cwd.trim_end_matches(['/', '\\']);
    let eh_abs = p.starts_with('/') || p.chars().nth(1) == Some(':');
    if eh_abs {
        p
    } else {
        format!("{cwd}/{p}")
    }
}

// ---------- lado a lado ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::desktop) enum Lado {
    Ctx,
    Add,
    Del,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::desktop) struct Celula {
    pub no: Option<u32>,
    pub texto: String,
    pub tipo: Lado,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::desktop) struct LinhaLado {
    pub esq: Option<Celula>,
    pub dir: Option<Celula>,
}

fn descarrega(dels: &mut Vec<Celula>, adds: &mut Vec<Celula>, saida: &mut Vec<LinhaLado>) {
    let n = dels.len().max(adds.len());
    let mut d = std::mem::take(dels).into_iter();
    let mut a = std::mem::take(adds).into_iter();
    for _ in 0..n {
        saida.push(LinhaLado { esq: d.next(), dir: a.next() });
    }
}

/// Entrada: (tipo, nº antigo, nº novo, texto). Blocos de remoções e adições viram pares.
pub(in crate::desktop) fn pair_split(linhas: &[(Lado, Option<u32>, Option<u32>, String)]) -> Vec<LinhaLado> {
    let mut saida = Vec::new();
    let mut dels: Vec<Celula> = Vec::new();
    let mut adds: Vec<Celula> = Vec::new();
    for (tipo, antigo, novo, texto) in linhas {
        match tipo {
            Lado::Del => dels.push(Celula { no: *antigo, texto: texto.clone(), tipo: Lado::Del }),
            Lado::Add => adds.push(Celula { no: *novo, texto: texto.clone(), tipo: Lado::Add }),
            Lado::Ctx => {
                descarrega(&mut dels, &mut adds, &mut saida);
                saida.push(LinhaLado {
                    esq: Some(Celula { no: *antigo, texto: texto.clone(), tipo: Lado::Ctx }),
                    dir: Some(Celula { no: *novo, texto: texto.clone(), tipo: Lado::Ctx }),
                });
            }
        }
    }
    descarrega(&mut dels, &mut adds, &mut saida);
    saida
}

#[cfg(test)]
#[path = "../../../tests/regression/diff-extra-comentarios-testes-lado.rs"]
mod diff_extra_testes;
