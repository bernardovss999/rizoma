//! Testes do diff: leitura do formato unificado, árvore de arquivos, rótulos, estado do git e links de commit.

use super::*;

fn st(additions: u32, deletions: u32) -> Option<Stat> {
    Some(Stat { additions, deletions })
}

fn nomes(nodes: &[TreeNode]) -> Vec<&str> {
    nodes.iter().map(TreeNode::name).collect()
}

// Saída real de `git diff` (Git 2.55, Windows), com arquivo alterado, novo, apagado, renomeado e binário.
const DIFF: &str = "diff --git a/src/a.rs b/src/a.rs
index 3b18e51..9f2c1a0 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,4 +1,5 @@ fn main() {
 linha um
-linha dois
+linha dois nova
+linha extra
 linha três
 linha quatro
@@ -10,2 +11,2 @@ fn outra()
 dez
-onze
+onze!
diff --git a/novo.txt b/novo.txt
new file mode 100644
index 0000000..e69de29
--- /dev/null
+++ b/novo.txt
@@ -0,0 +1,2 @@
+olá
+mundo
\\ No newline at end of file
diff --git a/velho.txt b/velho.txt
deleted file mode 100644
index e69de29..0000000
--- a/velho.txt
+++ /dev/null
@@ -1 +0,0 @@
-tchau
diff --git a/docs/antes.md b/docs/depois.md
similarity index 90%
rename from docs/antes.md
rename to docs/depois.md
index 1111111..2222222 100644
--- a/docs/antes.md
+++ b/docs/depois.md
@@ -1 +1 @@
-título
+Título
diff --git a/img/logo.png b/img/logo.png
index 1234567..89abcde 100644
Binary files a/img/logo.png and b/img/logo.png differ
";

#[test]
fn le_arquivos_status_e_contagens_do_git_diff() {
    let files = parse_unified(DIFF);
    let resumo: Vec<(&str, FileStatus, u32, u32, bool)> =
        files.iter().map(|f| (f.path(), f.status, f.additions, f.deletions, f.binary)).collect();
    assert_eq!(
        resumo,
        vec![
            ("src/a.rs", FileStatus::Modified, 3, 2, false),
            ("novo.txt", FileStatus::Added, 2, 0, false),
            ("velho.txt", FileStatus::Deleted, 0, 1, false),
            ("docs/depois.md", FileStatus::Renamed, 1, 1, false),
            ("img/logo.png", FileStatus::Modified, 0, 0, true),
        ]
    );
    assert_eq!(files[3].old_path.as_deref(), Some("docs/antes.md"));
    assert_eq!(files[1].old_path, None);
    assert_eq!(files[2].new_path, None);
    assert_eq!(total(&files), Stat { additions: 6, deletions: 4 });
}

#[test]
fn numera_as_linhas_de_cada_trecho_e_guarda_o_cabecalho() {
    let files = parse_unified(DIFF);
    let a = &files[0];
    assert_eq!(a.hunks.len(), 2);
    assert_eq!(a.hunks[0].section, "fn main() {");
    assert_eq!((a.hunks[0].old_start, a.hunks[0].old_len, a.hunks[0].new_start, a.hunks[0].new_len), (1, 4, 1, 5));
    let l = &a.hunks[0].lines;
    assert_eq!(l[0], DiffLine { kind: LineKind::Context, old_no: Some(1), new_no: Some(1), text: "linha um".into() });
    assert_eq!(l[1], DiffLine { kind: LineKind::Del, old_no: Some(2), new_no: None, text: "linha dois".into() });
    assert_eq!(l[2], DiffLine { kind: LineKind::Add, old_no: None, new_no: Some(2), text: "linha dois nova".into() });
    assert_eq!(l[3].new_no, Some(3));
    assert_eq!(l[4], DiffLine { kind: LineKind::Context, old_no: Some(3), new_no: Some(4), text: "linha três".into() });
    assert_eq!(a.hunks[1].lines[2].new_no, Some(12));
    // o aviso de "sem quebra de linha no fim" não vira linha
    assert_eq!(files[1].hunks[0].lines.len(), 2);
}

#[test]
fn linha_que_parece_cabecalho_dentro_do_trecho_continua_conteudo() {
    let diff = "diff --git a/x.md b/x.md\n--- a/x.md\n+++ b/x.md\n@@ -1,2 +1,2 @@\n---- separador\n+--- titulo\n-x\n++++ y\n";
    let f = &parse_unified(diff)[0];
    assert_eq!((f.additions, f.deletions), (2, 2));
    assert_eq!(f.hunks[0].lines[0].text, "--- separador");
    assert_eq!(f.hunks[0].lines[3].text, "+++ y");
}

#[test]
fn diff_cortado_no_streaming_e_crlf_nao_quebram() {
    let diff = "diff --git a/a.txt b/a.txt\r\n--- a/a.txt\r\n+++ b/a.txt\r\n@@ -1,3 +1,3 @@\r\n um\r\n-dois\r\n+DOIS";
    let f = &parse_unified(diff)[0];
    assert_eq!((f.additions, f.deletions), (1, 1));
    assert_eq!(f.hunks[0].lines[2].text, "DOIS");
    assert!(parse_unified("").is_empty());
    assert!(parse_unified("lixo sem diff\n").is_empty());
}

#[test]
fn caminhos_com_espaco_aspas_e_acentos() {
    let diff = "diff --git a/minha pasta/a b.txt b/minha pasta/a b.txt\n--- a/minha pasta/a b.txt\n+++ b/minha pasta/a b.txt\n@@ -1 +1 @@\n-a\n+b\n\
                    diff --git \"a/caf\\303\\251.txt\" \"b/caf\\303\\251.txt\"\nnew file mode 100644\n--- /dev/null\n+++ \"b/caf\\303\\251.txt\"\n@@ -0,0 +1 @@\n+x\n";
        let files = parse_unified(diff);
        assert_eq!(files[0].path(), "minha pasta/a b.txt");
        assert_eq!(files[1].path(), "café.txt");
        assert_eq!(files[1].status, FileStatus::Added);
    }

    #[test]
    fn diff_sem_cabecalho_do_git_tambem_e_lido() {
        let diff = "--- a/um.txt\t2026-11-18\n+++ b/um.txt\t2026-11-18\n@@ -1 +1,2 @@\n x\n+y\n--- a/dois.txt\n+++ b/dois.txt\n@@ -1 +1 @@\n-p\n+q\n";
        let files = parse_unified(diff);
        assert_eq!(files.iter().map(FileDiff::path).collect::<Vec<_>>(), vec!["um.txt", "dois.txt"]);
        assert_eq!(files[0].additions, 1);
    }

    // turnDiffTree.test.ts: "sorts directory and file names numerically with directories first"
    #[test]
    fn arvore_ordena_numericamente_com_pastas_primeiro() {
        let tree = tree_nodes(&[
            ("file10.ts".into(), st(1, 0)),
            ("dir10/file10.ts".into(), st(1, 0)),
            ("file2.ts".into(), st(1, 0)),
            ("dir2/file10.ts".into(), st(1, 0)),
            ("dir2/file2.ts".into(), st(1, 0)),
        ]);
        assert_eq!(nomes(&tree), vec!["dir2", "dir10", "file2.ts", "file10.ts"]);
        let TreeNode::Dir { children, .. } = &tree[0] else { panic!() };
        assert_eq!(nomes(children), vec!["file2.ts", "file10.ts"]);
    }

    // turnDiffTree.test.ts: "preserves input order for case- and accent-insensitive name ties"
    #[test]
    fn arvore_mantem_a_ordem_de_chegada_em_empates_de_maiusculas_e_acentos() {
        let tree = tree_nodes(&[
            ("a.ts".into(), st(1, 0)),
            ("A.ts".into(), st(2, 0)),
            ("FOLDER/a.ts".into(), st(3, 0)),
            ("folder/a.ts".into(), st(4, 0)),
            ("café.ts".into(), st(5, 0)),
            ("Cafe.ts".into(), st(6, 0)),
            ("cafe.ts".into(), st(7, 0)),
        ]);
        assert_eq!(nomes(&tree), vec!["FOLDER", "folder", "a.ts", "A.ts", "café.ts", "Cafe.ts", "cafe.ts"]);
    }

    // turnDiffTree.test.ts: "builds nested directory nodes with aggregated stats"
    #[test]
    fn arvore_soma_as_linhas_de_cada_pasta() {
        let tree = tree_nodes(&[
            ("src/index.ts".into(), st(2, 1)),
            ("src/components/Button.tsx".into(), st(4, 2)),
            ("README.md".into(), st(1, 0)),
        ]);
        assert_eq!(
            tree,
            vec![
                TreeNode::Dir {
                    name: "src".into(),
                    path: "src".into(),
                    stat: Stat { additions: 6, deletions: 3 },
                    children: vec![
                        TreeNode::Dir {
                            name: "components".into(),
                            path: "src/components".into(),
                            stat: Stat { additions: 4, deletions: 2 },
                            children: vec![TreeNode::File { name: "Button.tsx".into(), path: "src/components/Button.tsx".into(), stat: st(4, 2) }],
                        },
                        TreeNode::File { name: "index.ts".into(), path: "src/index.ts".into(), stat: st(2, 1) },
                    ],
                },
                TreeNode::File { name: "README.md".into(), path: "README.md".into(), stat: st(1, 0) },
            ]
        );
    }

    // turnDiffTree.test.ts: "compacts only single-directory chains and stops at branch points"
    #[test]
    fn arvore_compacta_so_cadeias_de_uma_pasta() {
        let tree = tree_nodes(&[("src/a/b/first.ts".into(), st(1, 0)), ("src/c/d/second.ts".into(), st(2, 0))]);
        let TreeNode::Dir { name, children, .. } = &tree[0] else { panic!() };
        assert_eq!(name, "src");
        assert_eq!(nomes(children), vec!["a/b", "c/d"]);
        let TreeNode::Dir { path, .. } = &children[0] else { panic!() };
        assert_eq!(path, "src/a/b");

        let tree = tree_nodes(&[("apps/server/src/index.ts".into(), st(2, 1)), ("apps/server/main.ts".into(), st(4, 0))]);
        let TreeNode::Dir { name, path, stat, children } = &tree[0] else { panic!() };
        assert_eq!((name.as_str(), path.as_str(), *stat), ("apps/server", "apps/server", Stat { additions: 6, deletions: 1 }));
        assert_eq!(nomes(children), vec!["src", "main.ts"]);
    }

    // turnDiffTree.test.ts: "keeps a literal backslash in a POSIX file name instead of splitting it into a folder"
    #[test]
    fn arvore_nao_quebra_nome_com_barra_invertida() {
        let tree = tree_nodes(&[("back\\slash.txt".into(), st(1, 0)), ("back/slash.txt".into(), st(2, 0))]);
        assert_eq!(nomes(&tree), vec!["back", "back\\slash.txt"]);
    }

    #[test]
    fn arvore_achatada_tem_profundidade_e_recolhe_pastas() {
        let files = parse_unified(DIFF);
        let rows = tree(&files);
        let linhas: Vec<String> = rows.iter().map(|r| format!("{}{}", "  ".repeat(r.depth), r.name)).collect();
        assert_eq!(linhas, vec!["docs", "  depois.md", "img", "  logo.png", "src", "  a.rs", "novo.txt", "velho.txt"]);
        assert_eq!(rows[2].stat, Some(Stat::default()), "binário entra sem linhas na soma da pasta");
        assert_eq!(rows[3].stat, None);
        let recolhidas: HashSet<String> = ["src".to_string()].into();
        let visiveis: Vec<&str> = visible_rows(&rows, &recolhidas).iter().map(|r| r.name.as_str()).collect();
        assert_eq!(visiveis, vec!["docs", "depois.md", "img", "logo.png", "src", "novo.txt", "velho.txt"]);
    }

    // DiffStatLabel.test.ts: "promotes counts when rounding reaches the next suffix"
    #[test]
    fn contagem_compacta_sobe_de_unidade_ao_arredondar() {
        assert_eq!(compact_count(999_499), "999k");
        assert_eq!(compact_count(999_500), "1m");
        assert_eq!(compact_count(999_499_999), "999m");
        assert_eq!(compact_count(999_500_000), "1b");
        assert_eq!(compact_count(999), "999");
        assert_eq!(compact_count(1_200), "1.2k");
        assert_eq!(compact_count(1_000), "1k");
        assert_eq!(stat_label(12, 3), "+12 -3");
    }

    #[test]
    fn status_porcelain_le_branch_a_frente_atras_e_arquivos() {
        let saida = "# branch.oid 1234\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
                 1 .M N... 100644 100644 100644 aaa bbb src/a.rs\0\
                 2 R. N... 100644 100644 100644 aaa bbb R100 docs/depois.md\0docs/antes.md\0\
                 u UU N... 100644 100644 100644 100644 a b c conflito.txt\0? novo.txt\0! ignorado.log\0";
        assert_eq!(
            parse_porcelain_v2(saida),
            GitInfo {
                is_repo: true,
                branch: Some("main".into()),
                upstream: Some("origin/main".into()),
                ahead: 2,
                behind: 1,
                dirty_files: 4,
                untracked: 1,
                conflicts: 1,
            }
        );
        let destacado = parse_porcelain_v2("# branch.oid 1234\0# branch.head (detached)\0");
        assert_eq!((destacado.branch, destacado.dirty_files), (None, 0));
    }

    #[test]
    fn git_status_de_verdade_numa_pasta_temporaria() {
        let pasta = std::env::temp_dir().join(format!("rizoma-t3-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let Some(fora) = git_status(&pasta) else {
            eprintln!("git não encontrado: teste pulado");
            return;
        };
        assert!(!fora.is_repo, "pasta sem repositório");
        let git = |args: &[&str]| {
            let mut c = Command::new("git");
            c.args(args).current_dir(&pasta).stdout(Stdio::null()).stderr(Stdio::null());
            assert!(hidden(&mut c).status().unwrap().success(), "git {args:?}");
        };
        git(&["init", "-q", "-b", "principal"]);
        std::fs::write(pasta.join("a.txt"), "x").unwrap();
        std::fs::write(pasta.join("b.txt"), "y").unwrap();
        let info = git_status(&pasta).unwrap();
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(info.is_repo);
        assert_eq!(info.branch.as_deref(), Some("principal"));
        assert_eq!((info.dirty_files, info.untracked), (2, 2));
    }

    #[test]
    fn links_de_commit_dos_hosts_conhecidos() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        for url in [
            format!("https://github.com/pingdotgg/t3code/commit/{sha}"),
            format!("https://gitlab.com/g/s/p/-/commit/{sha}"),
            format!("https://bitbucket.org/o/r/commits/{sha}"),
            format!("https://codeberg.org/o/r/commit/{sha}?diff=split#x"),
            format!("https://dev.azure.com/org/proj/_git/repo/commit/{sha}"),
        ] {
            assert!(matches!(parse_commit_link(&url), Some(CommitLink::Commit { .. })), "{url}");
        }
        assert_eq!(parse_commit_link("https://github.com/o/r/commit/ABCDEF1"), Some(CommitLink::Commit { host: "github.com".into(), sha: "abcdef1".into() }));
        let pr = parse_commit_link(&format!("https://github.com/o/r/pull/12/commits/{sha}")).unwrap();
        assert_eq!(pr, CommitLink::PullCommit { host: "github.com".into(), pr_url: "https://github.com/o/r/pull/12".into(), sha: sha.into() });
        for nao in ["https://github.com/o/r/commits/main", "https://github.com/o/r/commit/xyz1234", "https://github.com/o/r", "ftp://github.com/o/r/commit/abcdef1", "commit/abcdef1"] {
            assert_eq!(parse_commit_link(nao), None, "{nao}");
        }
    }

    #[test]
    fn acha_links_de_commit_no_texto_da_resposta_sem_repetir() {
        let texto = "Veja [o commit](https://github.com/o/r/commit/abcdef1234) e https://github.com/o/r/commit/abcdef1234. Também <https://gitlab.com/a/b/-/commit/1234567>.";
        let links = commit_links_in(texto);
        assert_eq!(links.len(), 2);
        assert!(commit_links_in("nada aqui https://sett.company").is_empty());
    }

    #[test]
    fn le_o_log_do_git_e_ignora_lixo() {
        let log = "aaaaaaa1111111Ana2026-11-19Corrige: algo bbbbbbb2222222Bia2026-11-18semseparador lixo ";
        let commits = parse_log(log);
        assert_eq!(commits.len(), 2);
        assert_eq!((commits[0].short.as_str(), commits[0].author.as_str(), commits[0].subject.as_str()), ("aaaaaaa", "Ana", "Corrige: algo"));
        assert_eq!(commits[1].subject, "semseparador");
    }

    #[test]
    fn sha_so_aceita_hexadecimal_nao_vira_opcao_do_git() {
        assert!(is_sha("abcdef1"));
        assert!(!is_sha("--output=x"));
        assert!(!is_sha("abc"));
        assert!(commit_diff(Path::new("."), "--help").is_none());
    }

    #[test]
    fn commits_de_verdade_lista_mostra_diff_e_merge_contra_o_primeiro_pai() {
        let pasta = std::env::temp_dir().join(format!("rizoma-t3-commits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let ok = |args: &[&str]| -> bool {
            let mut c = Command::new("git");
            c.args(["-c", "user.name=T", "-c", "user.email=t@t.t", "-c", "commit.gpgsign=false"]).args(args).current_dir(&pasta).stdout(Stdio::null()).stderr(Stdio::null());
            hidden(&mut c).status().map(|s| s.success()).unwrap_or(false)
        };
        if !ok(&["init", "-q", "-b", "principal"]) {
            eprintln!("git não encontrado: teste pulado");
            let _ = std::fs::remove_dir_all(&pasta);
            return;
        }
        std::fs::write(pasta.join("a.txt"), "um
").unwrap();
        assert!(ok(&["add", "."]) && ok(&["commit", "-q", "-m", "primeiro"]));
        assert!(ok(&["checkout", "-q", "-b", "lateral"]));
        std::fs::write(pasta.join("b.txt"), "lado
").unwrap();
        assert!(ok(&["add", "."]) && ok(&["commit", "-q", "-m", "do lado"]));
        assert!(ok(&["checkout", "-q", "principal"]));
        std::fs::write(pasta.join("a.txt"), "um
dois
").unwrap();
        assert!(ok(&["commit", "-q", "-am", "segundo"]));
        assert!(ok(&["merge", "-q", "--no-ff", "-m", "junta", "lateral"]));
        let lista = list_commits(&pasta, 100).unwrap();
        let assuntos: Vec<&str> = lista.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(assuntos, ["junta", "segundo", "do lado", "primeiro"]);
        // O commit raiz também tem diff.
        let raiz = commit_diff(&pasta, &lista[3].sha).unwrap();
        assert_eq!(parse_unified(&raiz).iter().map(|f| f.path().to_string()).collect::<Vec<_>>(), ["a.txt"]);
        // O merge mostra o que veio da branch lateral (b.txt), contra o primeiro pai.
        let merge = parse_unified(&commit_diff(&pasta, &lista[0].sha).unwrap());
        assert_eq!(merge.iter().map(|f| f.path().to_string()).collect::<Vec<_>>(), ["b.txt"], "merge contra o primeiro pai");
        assert!(commit_exists(&pasta, &lista[2].sha));
        assert!(!commit_exists(&pasta, "0123456789abcdef0123456789abcdef01234567"));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn parse_all_traz_total_e_arvore_junto() {
        let p = parse_all("diff --git a/x/a.rs b/x/a.rs
--- a/x/a.rs
+++ b/x/a.rs
@@ -1 +1,2 @@
 a
+b
");
        assert_eq!(p.files.len(), 1);
        assert_eq!((p.total.additions, p.total.deletions), (1, 0));
        assert_eq!(*p.rows, tree(&p.files));
    }
