// Classificação de diff: lockfile e pasta generated não caem no balde de teste.
use crate::contratos::arquivos_alterados::{classify_changed_file, ChangedFileKind};

#[test]
fn caminho_cai_no_balde_do_t3() {
    let cases = [
        ("src/contest.py", ChangedFileKind::Code),
        ("test/fixtures/pr.json", ChangedFileKind::Mocks),
        ("pnpm-lock.yaml", ChangedFileKind::Generated),
        ("convex/_generated/api.d.ts", ChangedFileKind::Generated),
        ("src/agent.eval.ts", ChangedFileKind::Tests),
        ("evals/title-generation.ts", ChangedFileKind::Tests),
        ("src/Button.stories.tsx", ChangedFileKind::Tests),
        ("src/Button.stories.mdx", ChangedFileKind::Tests),
        ("src\\Button.STORIES.TSX", ChangedFileKind::Tests),
        ("src/Button.stories.generated.ts", ChangedFileKind::Generated),
        ("__mocks__/Button.stories.tsx", ChangedFileKind::Mocks),
        ("src/stories.ts", ChangedFileKind::Code),
        ("src/stories/Button.tsx", ChangedFileKind::Code),
        (".storybook/main.ts", ChangedFileKind::Code),
        ("README.md", ChangedFileKind::Docs),
        ("tests/README.md", ChangedFileKind::Tests),
    ];
    for (path, kind) in cases {
        assert_eq!(classify_changed_file(path), kind, "{path}");
    }
}
