//! Ordem de revisão do diff. Espelha `diffFileOrder.ts`.
//!
//! Dependência antes de quem importa, teste depois da fonte que cobre,
//! gerado por último, e cada pasta fica junta como na árvore.

use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffFile {
    pub path: String,
    pub addition_lines: Vec<String>,
    pub deletion_lines: Vec<String>,
}

const GENERATED_NAMES: &[&str] = &[
    "pnpm-lock.yaml",
    "yarn.lock",
    "package-lock.json",
    "bun.lockb",
    "Cargo.lock",
    "go.sum",
    "composer.lock",
    "Gemfile.lock",
];
const GENERATED_DIRS: &[&str] = &["__snapshots__", "__generated__", "dist", "build", "vendor"];
const TEST_DIRS: &[&str] = &["__tests__", "tests", "test"];
const MODULE_EXTENSIONS: &[&str] = &[".mts", ".cts", ".mjs", ".cjs", ".tsx", ".jsx", ".ts", ".js"];

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn diff_tier(path: &str) -> &'static str {
    let name = file_name(path);
    let dirs = path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    let generated = GENERATED_NAMES.contains(&name)
        || name.ends_with(".snap")
        || name.ends_with(".min.js")
        || name.ends_with(".min.css")
        || name.contains(".generated.")
        || dirs.split('/').any(|segment| GENERATED_DIRS.contains(&segment));
    if generated {
        return "generated";
    }
    let test = name.contains(".test.")
        || name.contains(".spec.")
        || dirs.split('/').any(|segment| TEST_DIRS.contains(&segment));
    if test { "test" } else { "source" }
}

fn strip_module_extension(path: &str) -> &str {
    MODULE_EXTENSIONS
        .iter()
        .find(|extension| path.ends_with(*extension))
        .map(|extension| &path[..path.len() - extension.len()])
        .unwrap_or(path)
}

fn module_name(path: &str) -> &str {
    file_name(strip_module_extension(path))
}

fn base_name(path: &str) -> &str {
    let name = file_name(path);
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

fn resolve_relative(from_path: &str, specifier: &str) -> String {
    let mut segments: Vec<&str> = from_path.split('/').collect();
    segments.pop();
    for part in specifier.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            segments.pop();
        } else {
            segments.push(part);
        }
    }
    segments.join("/")
}

fn word_boundary(text: &str, index: usize) -> bool {
    let prev = text.get(..index).and_then(|head| head.chars().next_back());
    !prev.is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn specifier_after(line: &str, keyword_end: usize) -> Option<String> {
    let rest = line.get(keyword_end..)?;
    let mut chars = rest.chars();
    let mut offset = 0;
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() {
            offset += ch.len_utf8();
            continue;
        }
        if ch == '(' {
            offset += ch.len_utf8();
            for ch in chars.by_ref() {
                if ch.is_whitespace() {
                    offset += ch.len_utf8();
                    continue;
                }
                break;
            }
        }
        break;
    }
    let rest = rest.get(offset..)?;
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = rest.get(quote.len_utf8()..)?;
    let end = body.find(quote)?;
    Some(body[..end].to_owned())
}

fn imported_specifiers(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < line.len() {
        let rest = &line[index..];
        let matched = if word_boundary(line, index) && rest.starts_with("from") {
            specifier_after(line, index + 4)
        } else if word_boundary(line, index) && rest.starts_with("import") {
            specifier_after(line, index + 6)
        } else if word_boundary(line, index) && rest.starts_with("require") {
            let after = index + 7;
            let tail = line.get(after..).unwrap_or("");
            let spaces = tail.chars().take_while(|ch| ch.is_whitespace()).map(char::len_utf8).sum::<usize>();
            if tail[spaces..].starts_with('(') {
                specifier_after(line, after + spaces + 1)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(specifier) = matched {
            found.push(specifier);
            index += 1;
        } else {
            index += line[index..].chars().next().map(char::len_utf8).unwrap_or(1);
        }
    }
    found
}

fn imported_paths(
    path: &str,
    lines: &[String],
    by_module_path: &HashMap<String, String>,
    by_module_name: &HashMap<String, String>,
) -> HashSet<String> {
    let mut imported = HashSet::new();
    for line in lines {
        for raw in imported_specifiers(line) {
            let specifier = raw.split('?').next().unwrap_or("");
            let resolved = if specifier.starts_with('.') {
                resolve_relative(path, specifier)
            } else {
                specifier.to_owned()
            };
            let resolved = strip_module_extension(&resolved).to_owned();
            let target = by_module_path
                .get(&resolved)
                .cloned()
                .or_else(|| by_module_path.get(&format!("{resolved}/index")).cloned())
                .or_else(|| by_module_name.get(module_name(&resolved)).cloned());
            if let Some(target) = target {
                if target != path {
                    imported.insert(target);
                }
            }
        }
    }
    imported
}

fn order_by_imports(paths: &[String], imports: &HashMap<String, HashSet<String>>) -> Vec<String> {
    let mut remaining: HashSet<String> = paths.iter().cloned().collect();
    let mut sorted = paths.to_vec();
    sorted.sort();
    let mut ordered = Vec::new();
    while !remaining.is_empty() {
        let candidates: Vec<&String> = sorted.iter().filter(|path| remaining.contains(*path)).collect();
        let next = candidates
            .iter()
            .find(|path| {
                imports
                    .get(path.as_str())
                    .is_none_or(|deps| deps.iter().all(|dependency| !remaining.contains(dependency)))
            })
            .or_else(|| candidates.first())
            .map(|path| (*path).clone())
            .unwrap_or_else(|| remaining.iter().next().unwrap().clone());
        remaining.remove(&next);
        ordered.push(next);
    }
    ordered
}

fn tested_source_position(path: &str, source_positions: &HashMap<String, usize>) -> usize {
    let name = file_name(path);
    let mut name = name
        .split_once(".test.")
        .or_else(|| name.split_once(".spec."))
        .map(|(head, _)| head)
        .unwrap_or(name);
    loop {
        if let Some(position) = source_positions.get(name) {
            return *position;
        }
        let Some(dot) = name.rfind('.') else {
            return usize::MAX;
        };
        if dot == 0 {
            return usize::MAX;
        }
        name = &name[..dot];
    }
}

fn diff_tree_positions(paths: &[String]) -> HashMap<String, usize> {
    let mut positions = HashMap::new();
    for (index, path) in paths.iter().enumerate() {
        positions.insert(path.clone(), index);
        let mut directory = String::new();
        let segments: Vec<&str> = path.split('/').collect();
        for segment in segments.iter().take(segments.len().saturating_sub(1)) {
            directory.push_str(segment);
            directory.push('/');
            positions.entry(directory.clone()).or_insert(index);
        }
    }
    positions
}

fn order_like_tree(files: Vec<DiffFile>) -> Vec<DiffFile> {
    let paths: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
    let positions = diff_tree_positions(&paths);
    let keys: Vec<Vec<usize>> = paths
        .iter()
        .map(|path| {
            let mut key = Vec::new();
            let mut directory = String::new();
            let segments: Vec<&str> = path.split('/').collect();
            for segment in segments.iter().take(segments.len().saturating_sub(1)) {
                directory.push_str(segment);
                directory.push('/');
                key.push(*positions.get(&directory).unwrap_or(&0));
            }
            key.push(*positions.get(path).unwrap_or(&0));
            key
        })
        .collect();
    let mut indexed: Vec<(usize, Vec<usize>)> = keys.into_iter().enumerate().collect();
    indexed.sort_by(|left, right| {
        let length = left.1.len().min(right.1.len());
        for index in 0..length {
            let difference = left.1[index].cmp(&right.1[index]);
            if difference != std::cmp::Ordering::Equal {
                return difference;
            }
        }
        left.1.len().cmp(&right.1.len())
    });
    indexed.into_iter().map(|(index, _)| files[index].clone()).collect()
}

pub fn order_diff_files_for_review(files: &[DiffFile]) -> Vec<DiffFile> {
    let mut order = Vec::new();
    let mut by_path: HashMap<String, Vec<DiffFile>> = HashMap::new();
    for file in files {
        if !by_path.contains_key(&file.path) {
            order.push(file.path.clone());
        }
        by_path.entry(file.path.clone()).or_default().push(file.clone());
    }
    let source_paths: Vec<String> = order.iter().filter(|path| diff_tier(path) == "source").cloned().collect();
    let mut by_module_path = HashMap::new();
    let mut by_module_name: HashMap<String, String> = HashMap::new();
    let mut ambiguous = HashSet::new();
    for path in &source_paths {
        by_module_path.insert(strip_module_extension(path).to_owned(), path.clone());
        let name = module_name(path).to_owned();
        if by_module_name.contains_key(&name) {
            ambiguous.insert(name.clone());
        }
        by_module_name.insert(name, path.clone());
    }
    for name in ambiguous {
        by_module_name.remove(&name);
    }
    let mut imports = HashMap::new();
    for path in &source_paths {
        let lines: Vec<String> = by_path
            .get(path)
            .into_iter()
            .flatten()
            .flat_map(|file| file.addition_lines.iter().chain(file.deletion_lines.iter()).cloned())
            .collect();
        imports.insert(path.clone(), imported_paths(path, &lines, &by_module_path, &by_module_name));
    }
    let ordered_source = order_by_imports(&source_paths, &imports);
    let mut source_positions = HashMap::new();
    for (index, path) in ordered_source.iter().enumerate() {
        source_positions.entry(base_name(path).to_owned()).or_insert(index);
    }
    let mut ordered_tests: Vec<String> = order.iter().filter(|path| diff_tier(path) == "test").cloned().collect();
    ordered_tests.sort_by(|left, right| {
        tested_source_position(left, &source_positions)
            .cmp(&tested_source_position(right, &source_positions))
            .then_with(|| left.cmp(right))
    });
    let mut ordered_generated: Vec<String> = order.into_iter().filter(|path| diff_tier(&path) == "generated").collect();
    ordered_generated.sort();
    let ordered = ordered_source
        .into_iter()
        .chain(ordered_tests)
        .chain(ordered_generated)
        .flat_map(|path| by_path.remove(&path).unwrap_or_default())
        .collect();
    order_like_tree(ordered)
}
