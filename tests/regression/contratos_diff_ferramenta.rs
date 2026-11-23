// Diff de chamada de ferramenta sem ler o repositório: trechos soltos, arquivo criado/apagado, patches completos, caminhos relativos ao workspace e marca de corte (porte de toolCallDiff.test.ts do T3).
use crate::contratos::conteudo_diff::{ler_patch, resolve_file_diff_path};
use crate::contratos::diff_ferramenta::*;

fn item(nome: &str, diff: Option<&str>) -> ItemMudanca {
    ItemMudanca { file_name: nome.into(), diff_str: diff.map(String::from), ..Default::default() }
}

fn mudanca(op: &str, path: &str) -> Vec<MudancaArquivo> {
    vec![MudancaArquivo { operation: op.into(), path: path.into(), old_path: None }]
}

fn caminhos(patch: Option<&str>) -> Vec<String> {
    let f = ler_patch(patch.expect("patch"));
    assert!(!f.is_empty(), "esperava um diff de arquivo");
    f.iter().map(resolve_file_diff_path).collect()
}

#[test]
fn trechos_registrados_viram_diff_com_o_caminho_renomeado() {
    for renome in [false, true] {
        let mut i = item("old.ts", Some("@@ -1 +1 @@\n-before\n+after\n"));
        if renome {
            i.changes = Some(vec![MudancaArquivo { operation: "update".into(), path: "new.ts".into(), old_path: Some("old.ts".into()) }]);
        }
        let d = tool_call_diff(&i, None);
        let f = ler_patch(d.patch.as_deref().unwrap());
        assert_eq!(f.len(), 1);
        assert_eq!(resolve_file_diff_path(&f[0]), if renome { "new.ts" } else { "old.ts" });
        assert!(f[0].addition_lines.concat().contains("after"));
        assert!(f[0].deletion_lines.concat().contains("before"));
    }
}

#[test]
fn conteudo_de_arquivo_criado_ou_apagado_vira_diff_do_arquivo() {
    let casos: [(&str, &str); 8] = [
        ("first\nsecond", ""),
        ("@@ -0,0 +1 @@\n+content", "\n"),
        ("@@ -1 +0,0 @@\n-content", "\n"),
        ("first\nsecond", "\n"),
        ("--- notes\nsecond", "\n"),
        ("diff --git notes\nsecond", "\n"),
        ("--- a/embedded.ts\n+++ b/embedded.ts\n@@ -1 +1 @@\n-before\n+after", "\n"),
        ("diff --git a/embedded.ts b/embedded.ts\n--- a/embedded.ts\n+++ b/embedded.ts\n@@ -1 +1 @@\n-before\n+after", "\n"),
    ];
    for op in ["add", "delete"] {
        for (conteudo, fim) in casos {
            let registrado = format!("{conteudo}{fim}");
            let i = ItemMudanca { changes: Some(mudanca(op, "file with spaces.ts")), ..item("file with spaces.ts", Some(&registrado)) };
            let d = tool_call_diff(&i, None);
            let f = ler_patch(d.patch.as_deref().unwrap());
            assert_eq!(f.len(), 1, "{op} {conteudo:?}");
            assert_eq!(resolve_file_diff_path(&f[0]), "file with spaces.ts");
            let n = conteudo.split('\n').count();
            assert_eq!(f[0].addition_lines.len(), if op == "add" { n } else { 0 }, "{op} {conteudo:?}");
            assert_eq!(f[0].deletion_lines.len(), if op == "delete" { n } else { 0 }, "{op} {conteudo:?}");
            let lado = if op == "add" { &f[0].addition_lines } else { &f[0].deletion_lines };
            assert_eq!(lado.concat(), registrado);
        }
    }
}

#[test]
fn escrita_so_de_conteudo_fica_fora_do_patch_e_conteudo_vazio_fica() {
    for op in ["add", "delete"] {
        let i = ItemMudanca { changes: Some(mudanca(op, "empty.ts")), ..item("empty.ts", Some("")) };
        assert_eq!(tool_call_diff(&i, None).content, vec![(if op == "add" { ROTULO_DEPOIS } else { ROTULO_ANTES }.to_string(), String::new())]);
    }
    let i = ItemMudanca { old_str: Some("before".into()), new_str: Some(String::new()), ..item("a.ts", None) };
    assert_eq!(
        tool_call_diff(&i, None),
        DiffFerramenta { patch: None, content: vec![(ROTULO_ANTES.into(), "before".into()), (ROTULO_DEPOIS.into(), String::new())], truncated: false }
    );
    let i = ItemMudanca { new_str: Some("after".into()), ..item("a.ts", None) };
    assert_eq!(tool_call_diff(&i, None).content, vec![(ROTULO_DEPOIS.to_string(), "after".to_string())]);
}

#[test]
fn tira_a_marca_de_corte_do_transporte() {
    let sufixo = "\n… output truncated for transport";
    let i = ItemMudanca { changes: Some(mudanca("add", "a.ts")), ..item("a.ts", Some(&format!("first\nsecond{sufixo}"))) };
    let d = tool_call_diff(&i, None);
    assert!(d.truncated);
    assert!(!d.patch.as_deref().unwrap().contains("output truncated"));
    assert_eq!(ler_patch(d.patch.as_deref().unwrap()).len(), 1);
    let i = ItemMudanca { new_str: Some(format!("content{sufixo}")), ..item("a.ts", None) };
    let d = tool_call_diff(&i, None);
    assert_eq!(d.content, vec![(ROTULO_DEPOIS.to_string(), "content".to_string())]);
    assert!(d.truncated);
}

#[test]
fn caminhos_dentro_do_workspace_viram_relativos_so_nos_cabecalhos() {
    let root = "/Users/me/project";
    let claude = format!("--- {root}/docs/plan.md\n+++ {root}/docs/plan.md\n@@ -2 +2 @@\n-- {root}/x\n++ {root}/y\n");
    let p = tool_call_diff(&item(&format!("{root}/docs/plan.md"), Some(&claude)), Some(root)).patch;
    assert_eq!(caminhos(p.as_deref()), vec!["docs/plan.md"]);
    assert!(p.unwrap().contains(&format!("\n-- {root}/x\n++ {root}/y\n")));
    let hunk = "@@ -1 +1 @@\n-x\n+y\n";
    let p = tool_call_diff(&item(&format!("{root}/src/a.ts"), Some(hunk)), Some(&format!("{root}/"))).patch;
    assert_eq!(caminhos(p.as_deref()), vec!["src/a.ts"]);
    let p = tool_call_diff(&item("/elsewhere/b.ts", Some(hunk)), Some(root)).patch;
    assert_eq!(caminhos(p.as_deref()), vec!["/elsewhere/b.ts"]);
    for (nome, ws) in [("repo/src/a.ts", "/repo"), ("/repo/back/slash/a.ts", "/repo/back\\slash")] {
        let d = format!("--- {nome}\n+++ {nome}\n{hunk}");
        assert_eq!(tool_call_diff(&item(nome, Some(&d)), Some(ws)).patch.as_deref(), Some(d.as_str()));
    }
    let p = tool_call_diff(&item("/repo/back\\slash/a.ts", Some(hunk)), Some("/repo/back\\slash")).patch;
    assert_eq!(caminhos(p.as_deref()), vec!["a.ts"]);
    let dois = [
        format!("diff --git a/{root}/a.ts b/{root}/a.ts"),
        format!("--- a/{root}/a.ts"),
        format!("+++ b/{root}/a.ts"),
        hunk.trim_end().to_string(),
        format!("diff --git a/backup{root}/b.ts b/backup{root}/b.ts"),
        format!("--- a/backup{root}/b.ts"),
        format!("+++ b/backup{root}/b.ts"),
        hunk.to_string(),
    ]
    .join("\n");
    let p = tool_call_diff(&item(&format!("{root}/a.ts"), Some(&dois)), Some(root)).patch;
    assert_eq!(caminhos(p.as_deref()), vec!["a.ts".to_string(), format!("backup{root}/b.ts")]);
    assert!(p.unwrap().contains("diff --git a/a.ts b/a.ts"));
    let p = tool_call_diff(&item(&format!("{root}/docs {root}/a.md"), Some(hunk)), Some(root)).patch;
    assert_eq!(caminhos(p.as_deref()), vec![format!("docs {root}/a.md")]);
    let p = tool_call_diff(&item(&format!("/backup {root}/a.md"), Some(hunk)), Some(root)).patch;
    assert_eq!(caminhos(p.as_deref()), vec![format!("/backup {root}/a.md")]);
    let p = tool_call_diff(&item("C:\\repo\\src\\a.ts", Some(hunk)), Some("c:\\repo")).patch;
    assert_eq!(caminhos(p.as_deref()), vec!["src\\a.ts"]);
}

#[test]
fn patches_completos_e_saida_sem_suporte_ficam_como_vieram() {
    for op in ["add", "delete"] {
        let d = [
            "diff --git a/a.ts b/a.ts",
            if op == "add" { "--- /dev/null" } else { "--- a/a.ts" },
            if op == "add" { "+++ b/a.ts" } else { "+++ /dev/null" },
            if op == "add" { "@@ -0,0 +1 @@" } else { "@@ -1 +0,0 @@" },
            if op == "add" { "+content" } else { "-content" },
            "",
        ]
        .join("\n");
        let i = ItemMudanca { changes: Some(mudanca(op, "a.ts")), ..item("a.ts", Some(&d)) };
        assert_eq!(tool_call_diff(&i, None).patch, Some(d));
    }
    for d in [None, Some(""), Some("provider output"), Some("--- a/a.ts\n+++ b/a.ts\n@@ -1 +1 @@\n-a\n+b\n")] {
        assert_eq!(tool_call_diff(&item("a.ts", d), None).patch.as_deref(), d);
    }
}
