//! Tipo de arquivo mudado num diff, só pelo caminho.
//! Espelha `packages/shared/src/changedFileKind.ts`.
//! Gerado vem antes de mock, mock antes de teste, teste antes de prosa.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangedFileKind {
    Code,
    Tests,
    Mocks,
    Generated,
    Docs,
}

const GENERATED_FILES: &[&str] = &[
    "bun.lock", "bun.lockb", "cargo.lock", "composer.lock", "deno.lock", "flake.lock", "gemfile.lock", "go.sum",
    "gradle.lockfile", "mix.lock", "npm-shrinkwrap.json", "package-lock.json", "packages.lock.json", "pipfile.lock",
    "pnpm-lock.yaml", "podfile.lock", "poetry.lock", "pubspec.lock", "uv.lock", "yarn.lock",
];

const GENERATED_DIRS: &[&str] = &["__generated__", "_generated", "generated"];
const MOCK_DIRS: &[&str] = &[
    "__fixtures__", "__mocks__", "__snapshots__", "fakes", "fixture", "fixtures", "mock", "mocks", "stubs", "testdata",
];
const TEST_DIRS: &[&str] = &["__tests__", "__test__", "cypress", "e2e", "evals", "spec", "specs", "test", "tests"];

pub fn summarize_changed_files(files: &[(&str, i64, i64)]) -> [(i64, i64); 5] {
    let mut totals = [(0, 0); 5];
    for (path, additions, deletions) in files {
        let slot = match classify_changed_file(path) {
            ChangedFileKind::Code => 0,
            ChangedFileKind::Tests => 1,
            ChangedFileKind::Mocks => 2,
            ChangedFileKind::Generated => 3,
            ChangedFileKind::Docs => 4,
        };
        totals[slot].0 += additions;
        totals[slot].1 += deletions;
    }
    totals
}

pub fn is_test_changed_file(path: &str) -> bool {
    matches!(classify_changed_file(path), ChangedFileKind::Tests | ChangedFileKind::Mocks)
}

pub fn classify_changed_file(path: &str) -> ChangedFileKind {
    let normalized = path.replace('\\', "/");
    let mut segments: Vec<&str> = normalized.split('/').collect();
    let name = segments.pop().unwrap_or("");
    let dirs: Vec<String> = segments.iter().map(|segment| segment.to_lowercase()).collect();
    let in_dir = |set: &[&str]| dirs.iter().any(|dir| set.contains(&dir.as_str()));
    if GENERATED_FILES.contains(&name.to_lowercase().as_str()) || generated_name(name) || in_dir(GENERATED_DIRS) {
        return ChangedFileKind::Generated;
    }
    if mock_name(name) || in_dir(MOCK_DIRS) {
        return ChangedFileKind::Mocks;
    }
    if test_name(name) || class_test_name(name) || in_dir(TEST_DIRS) {
        return ChangedFileKind::Tests;
    }
    if docs_name(name) && !not_docs_name(name) {
        return ChangedFileKind::Docs;
    }
    ChangedFileKind::Code
}

fn generated_name(name: &str) -> bool {
    name.contains(".generated.")
        || name.contains(".gen.")
        || name.ends_with(".g.dart")
        || name.ends_with(".pb.go")
        || name.ends_with("_pb2.py")
        || name.ends_with("_pb2_grpc.py")
        || name.ends_with(".pb.cc")
        || name.ends_with(".pb.h")
        || name.ends_with(".min.js")
        || name.ends_with(".min.css")
        || name.ends_with(".js.map")
        || name.ends_with(".css.map")
}

fn mock_name(name: &str) -> bool {
    if name.ends_with(".snap") {
        return true;
    }
    for stem in ["mock", "mocks", "fixture", "fixtures", "stub", "stubs", "fake", "fakes"] {
        let dotted = format!(".{stem}.");
        if let Some((_, tail)) = name.rsplit_once(dotted.as_str()) {
            if !tail.is_empty() && !tail.contains('.') {
                return true;
            }
        }
        if let Some(rest) = name.strip_prefix(stem) {
            if rest.is_empty() || rest.starts_with(['-', '_', '.']) || rest.chars().next().is_some_and(|ch| ch.is_ascii_uppercase()) {
                return true;
            }
        }
    }
    false
}

fn test_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    for stem in ["test", "spec", "e2e", "eval", "stories"] {
        if ext_before_final(&lower, &format!(".{stem}.")) {
            return true;
        }
    }
    for stem in ["test", "spec"] {
        if ext_before_final(&lower, &format!("_{stem}.")) {
            return true;
        }
    }
    lower.starts_with("test_") && lower.ends_with(".py")
        || lower == "conftest.py"
        || setup_file(&lower)
}

fn ext_before_final(lower: &str, marker: &str) -> bool {
    let Some((head, tail)) = lower.rsplit_once(marker) else { return false };
    !head.is_empty() && !tail.is_empty() && !tail.contains('.')
}

fn setup_file(lower: &str) -> bool {
    for stem in ["vitest.setup.", "jest.setup."] {
        if let Some(rest) = lower.strip_prefix(stem) {
            return !rest.is_empty() && !rest.contains('.');
        }
    }
    false
}

fn class_test_name(name: &str) -> bool {
    let Some((base, ext)) = name.rsplit_once('.') else { return false };
    if !matches!(ext, "java" | "kt" | "kts" | "scala" | "groovy" | "cs" | "php" | "swift" | "m") {
        return false;
    }
    base.ends_with("Test") || base.ends_with("Tests") || base.ends_with("Spec")
}

fn docs_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".md", ".mdx", ".markdown", ".rst", ".adoc", ".txt"].iter().any(|ext| lower.ends_with(ext))
}

fn not_docs_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with("requirements") && lower.ends_with(".txt")
        || lower.starts_with("constraints") && lower.ends_with(".txt")
        || lower == "cmakelists.txt"
        || lower == "robots.txt"
        || lower == "llms.txt"
}
