// Expandir o contexto do diff: carrega o antes e o depois pelo caminho exato e recusa conteúdo que mudou desde o diff (porte de diffFileContents.test.ts do T3).
use crate::contratos::conteudo_diff::*;

fn originais() -> Vec<String> {
    (1..=40).map(|i| format!("line {i}")).collect()
}

fn mudadas() -> Vec<String> {
    originais().into_iter().enumerate().map(|(i, l)| if i == 29 { "line 30 changed".into() } else { l }).collect()
}

fn conteudo(l: &[String]) -> String {
    format!("{}\n", l.join("\n"))
}

fn parcial() -> MetaDiffArquivo {
    let patch = [
        "diff --git a/src/file01.ts b/src/file01.ts",
        "index 1111111..2222222 100644",
        "--- a/src/file01.ts",
        "+++ b/src/file01.ts",
        "@@ -27,7 +27,7 @@",
        " line 27",
        " line 28",
        " line 29",
        "-line 30",
        "+line 30 changed",
        " line 31",
        " line 32",
        " line 33",
        "",
    ]
    .join("\n");
    ler_patch_arquivo(&patch).unwrap()
}

fn carregar(m: &MetaDiffArquivo, antigo: String, novo: String) -> Result<ConteudoCarregado, String> {
    carregar_conteudo_diff(m, "diff-hash", |_, _, _| Ok((antigo, novo)))
}

#[test]
fn le_o_patch_parcial_com_os_lados_de_cada_trecho() {
    let m = parcial();
    assert_eq!(m.name, "src/file01.ts");
    assert_eq!(m.tipo, "change");
    assert_eq!(m.hunks, vec![TrechoDiff { deletion_start: 27, deletion_count: 7, deletion_line_index: 0, addition_start: 27, addition_count: 7, addition_line_index: 0 }]);
    assert_eq!(m.deletion_lines.len(), 7);
    assert_eq!(m.addition_lines[3], "line 30 changed\n");
}

#[test]
fn carrega_conteudo_que_ainda_reproduz_o_patch() {
    let r = carregar(&parcial(), conteudo(&originais()), conteudo(&mudadas())).unwrap();
    assert_eq!(r.new_file.contents, conteudo(&mudadas()));
    assert_eq!(r.new_file.cache_key, "diff-hash:new:src/file01.ts");
    assert_eq!(r.old_file.unwrap().cache_key, "diff-hash:old:src/file01.ts");
}

#[test]
fn recusa_conteudo_que_mudou_desde_o_diff() {
    let casos = [
        // termina antes do trecho
        (originais()[..30].to_vec(), mudadas()[..30].to_vec()),
        // caudas sem mudança que não batem mais entre os lados
        (originais(), mudadas().into_iter().chain(["line 41 appended".to_string()]).collect()),
        // linhas do trecho editadas sem mudar de lugar
        (originais(), mudadas().into_iter().enumerate().map(|(i, l)| if i == 30 { "edited since".into() } else { l }).collect()),
    ];
    for (a, n) in casos {
        assert_eq!(carregar(&parcial(), conteudo(&a), conteudo(&n)), Err(ERRO_MUDOU_DESDE_O_DIFF.into()));
    }
}

#[test]
fn pede_os_caminhos_exatos_com_espacos_nas_pontas() {
    let casos = [
        (vec!["diff --git a/ leading.txt b/renamed.txt ", "similarity index 100%", "rename from  leading.txt", "rename to renamed.txt ", ""], " leading.txt", "renamed.txt ", "rename-pure"),
        (
            vec!["diff --git a/trailing.txt  b/trailing.txt ", "index 422c2b7..55dce13 100644", "--- a/trailing.txt \t", "+++ b/trailing.txt \t", "@@ -1,2 +1,2 @@", " a", "-b", "+B", ""],
            "trailing.txt ",
            "trailing.txt ",
            "change",
        ),
    ];
    for (patch, antigo, novo, tipo) in casos {
        let m = ler_patch_arquivo(&patch.join("\n")).unwrap();
        assert_eq!(m.tipo, tipo);
        let mut pedido = None;
        let r = carregar_conteudo_diff(&m, "k", |t, a, n| {
            pedido = Some((t.to_string(), a.to_string(), n.to_string()));
            Ok(("a\nb\n".into(), "a\nB\n".into()))
        })
        .unwrap();
        assert_eq!(pedido, Some((tipo.to_string(), antigo.to_string(), novo.to_string())));
        assert_eq!(r.old_file.is_none(), tipo == "rename-pure");
    }
}

#[test]
fn carrega_patch_que_ignora_espacos_com_contexto_de_um_lado() {
    let patch = [
        "diff --git a/src/file01.ts b/src/file01.ts",
        "index 1111111..2222222 100644",
        "--- a/src/file01.ts",
        "+++ b/src/file01.ts",
        "@@ -2,4 +2,4 @@ a",
        " b",
        " c",
        " d",
        "-e",
        "\\ No newline at end of file",
        "+E",
        "\\ No newline at end of file",
        "",
    ]
    .join("\n");
    let m = ler_patch_arquivo(&patch).unwrap();
    let r = carregar(&m, "a\nb\n  c\nd\ne".into(), "a\nb\nc\nd\nE".into()).unwrap();
    assert_eq!(r.old_file.unwrap().contents, "a\nb\n  c\nd\ne");
}

#[test]
fn erro_do_comando_passa_adiante_e_patch_sem_trecho_sempre_reproduz() {
    let r = carregar_conteudo_diff(&parcial(), "k", |_, _, _| Err("sem acesso".into()));
    assert_eq!(r, Err("sem acesso".into()));
    let sem = MetaDiffArquivo { name: "x".into(), tipo: "change".into(), ..Default::default() };
    assert!(reproduz_patch(&sem, "qualquer", "coisa"));
}
