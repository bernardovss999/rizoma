// A revisão lista a fonte antes do teste que a cobre e deixa o gerado por último.
use crate::contratos::ordem_diff::{order_diff_files_for_review, DiffFile};

fn file(path: &str, addition_lines: &[&str]) -> DiffFile {
    DiffFile {
        path: path.to_owned(),
        addition_lines: addition_lines.iter().map(|line| (*line).to_owned()).collect(),
        deletion_lines: Vec::new(),
    }
}

fn names(files: &[DiffFile]) -> Vec<String> {
    order_diff_files_for_review(files).into_iter().map(|file| file.path).collect()
}

#[test]
fn fonte_vem_antes_de_teste_e_gerado() {
    let source = ["src/app.ts", "src/dist.ts", "src/testing.ts"];
    let tests = [
        "src/__tests__/app.ts",
        "src/app.spec.tsx",
        "src/app.test.ts",
        "test/app.ts",
        "tests/helpers/app.ts",
    ];
    let generated = [
        "apps/web/package-lock.json",
        "dist/app.js",
        "packages/core/vendor/lib.js",
        "pnpm-lock.yaml",
        "public/app.min.js",
        "src/__snapshots__/app.ts",
        "src/api.generated.ts",
        "src/app.test.ts.snap",
    ];
    let mut paths = generated.to_vec();
    paths.extend(tests);
    paths.extend(source);
    paths.reverse();
    let files: Vec<DiffFile> = paths.iter().map(|path| file(path, &[])).collect();
    let expected = [
        "src/app.ts",
        "src/dist.ts",
        "src/testing.ts",
        "src/__tests__/app.ts",
        "src/app.spec.tsx",
        "src/app.test.ts",
        "src/__snapshots__/app.ts",
        "src/api.generated.ts",
        "src/app.test.ts.snap",
        "test/app.ts",
        "tests/helpers/app.ts",
        "apps/web/package-lock.json",
        "dist/app.js",
        "packages/core/vendor/lib.js",
        "pnpm-lock.yaml",
        "public/app.min.js",
    ];
    assert_eq!(names(&files), expected);
}

#[test]
fn troca_de_tipo_no_mesmo_caminho_mantem_as_duas_entradas() {
    let mut deleted = file("AGENTS.md", &[]);
    deleted.deletion_lines = vec!["# Agents".into()];
    let added = file("AGENTS.md", &["CLAUDE.md"]);
    let ordered = order_diff_files_for_review(&[file("CLAUDE.md", &[]), deleted.clone(), added.clone()]);
    assert_eq!(ordered, vec![deleted, added, file("CLAUDE.md", &[])]);
}

#[test]
fn teste_entra_na_pasta_da_fonte_sem_perder_a_ordem() {
    assert_eq!(
        names(&[
            file("server/device/Host.ts", &[]),
            file("web/settings.ts", &[]),
            file("server/ws.ts", &[]),
            file("server/device/Host.test.ts", &[]),
            file("web/settings.test.ts", &[]),
        ]),
        [
            "server/device/Host.ts",
            "server/device/Host.test.ts",
            "server/ws.ts",
            "web/settings.ts",
            "web/settings.test.ts",
        ]
    );
}

#[test]
fn import_relativo_diretorio_e_extensao() {
    assert_eq!(
        names(&[file("src/ui/a.ts", &["import { b } from \"../lib/b\";"]), file("src/lib/b.ts", &[])]),
        ["src/lib/b.ts", "src/ui/a.ts"]
    );
    assert_eq!(
        names(&[file("src/a.ts", &["import { b } from \"./lib\";"]), file("src/lib/index.ts", &[])]),
        ["src/lib/index.ts", "src/a.ts"]
    );
    assert_eq!(
        names(&[file("a.mts", &["import { z } from \"./z.mjs\";"]), file("z.mts", &[])]),
        ["z.mts", "a.mts"]
    );
    assert_eq!(
        names(&[file("a.ts", &["import { z } from \"./z\";"]), file("z.cts", &[])]),
        ["z.cts", "a.ts"]
    );
    assert_eq!(
        names(&[file("src/a.ts", &["import { b } from \"~/lib/b\";"]), file("lib/b.ts", &[])]),
        ["lib/b.ts", "src/a.ts"]
    );
    assert_eq!(
        names(&[file("src/a.ts", &["import { b } from \"~/z/b.logic\";"]), file("z/b.logic.ts", &[])]),
        ["z/b.logic.ts", "src/a.ts"]
    );
    assert_eq!(
        names(&[
            file("src/a.ts", &["import { b } from \"~/z/b.logic\";"]),
            file("z/b.logic.ts", &[]),
            file("other/b.ts", &[]),
        ]),
        ["other/b.ts", "z/b.logic.ts", "src/a.ts"]
    );
    assert_eq!(
        names(&[
            file("src/a.ts", &["import { b } from \"~/somewhere/b\";"]),
            file("one/b.ts", &[]),
            file("two/b.ts", &[]),
        ]),
        ["one/b.ts", "src/a.ts", "two/b.ts"]
    );
    assert_eq!(
        names(&[file("src/a.ts", &["import { b } from \"./b.js\";"]), file("src/b.ts", &[])]),
        ["src/b.ts", "src/a.ts"]
    );
    assert_eq!(
        names(&[file("src/a.js", &["import Worker from \"./z.js?worker\";"]), file("src/z.js", &[])]),
        ["src/z.js", "src/a.js"]
    );
    assert_eq!(
        names(&[file("a.ts", &["import url from \"~/lib/b.logic?url\";"]), file("lib/b.logic.ts", &[])]),
        ["lib/b.logic.ts", "a.ts"]
    );
    assert_eq!(
        names(&[file("src/a.ts", &["import { z } from \"#internal/z\";"]), file("src/z.ts", &[])]),
        ["src/z.ts", "src/a.ts"]
    );
    assert_eq!(
        names(&[
            file("src/a.ts", &["const b = require(\"./b\");", "import \"./c\";"]),
            file("src/b.ts", &[]),
            file("src/c.ts", &[]),
        ]),
        ["src/b.ts", "src/c.ts", "src/a.ts"]
    );
    assert_eq!(
        names(&[
            file("src/b.ts", &["import { a } from \"./a\";"]),
            file("src/a.ts", &["import { b } from \"./b\";"]),
        ]),
        ["src/a.ts", "src/b.ts"]
    );
}

#[test]
fn teste_segue_a_fonte_que_cobre() {
    assert_eq!(
        names(&[
            file("pnpm-lock.yaml", &[]),
            file("src/a.test.ts", &[]),
            file("src/__tests__/b.ts", &[]),
            file("src/a.ts", &["import { b } from \"./b\";"]),
            file("src/b.ts", &[]),
            file("dist/a.js", &[]),
        ]),
        ["src/b.ts", "src/a.ts", "src/__tests__/b.ts", "src/a.test.ts", "dist/a.js", "pnpm-lock.yaml"]
    );
    assert_eq!(
        names(&[file("src/orphan.spec.ts", &[]), file("src/a.test.ts", &[]), file("src/a.ts", &[])]),
        ["src/a.ts", "src/a.test.ts", "src/orphan.spec.ts"]
    );
    assert_eq!(
        names(&[
            file("src/c.browser.test.tsx", &[]),
            file("src/b.test.ts", &[]),
            file("src/a.logic.test.ts", &[]),
            file("src/c.tsx", &[]),
            file("src/b.ts", &[]),
            file("src/a.logic.ts", &[]),
        ]),
        [
            "src/a.logic.ts",
            "src/b.ts",
            "src/c.tsx",
            "src/a.logic.test.ts",
            "src/b.test.ts",
            "src/c.browser.test.tsx",
        ]
    );
}
