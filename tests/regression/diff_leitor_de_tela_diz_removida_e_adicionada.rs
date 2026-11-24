// No diff, o leitor de tela distingue a linha removida da adicionada, não só pela cor (T3 #40152).
use crate::desktop::commits::{linhas_do_arquivo, rotulo_para_leitor_de_tela};
use crate::t3::diff::{parse_unified, LineKind};
use egui_kittest::{kittest::Queryable, Harness};

const PATCH: &str = "diff --git a/limits.ts b/limits.ts\n--- a/limits.ts\n+++ b/limits.ts\n@@ -1,2 +1,2 @@\n export const name = 1;\n-const limit = 10;\n+const limit = 20;\n";

#[test]
fn rotulo_de_cada_tipo_de_linha() {
    assert_eq!(rotulo_para_leitor_de_tela(LineKind::Del, "a"), "Removida: a");
    assert_eq!(rotulo_para_leitor_de_tela(LineKind::Add, "b"), "Adicionada: b");
    assert_eq!(rotulo_para_leitor_de_tela(LineKind::Context, "c"), "c");
}

#[test]
fn arvore_de_acessibilidade_nomeia_as_linhas_mudadas() {
    let files = parse_unified(PATCH);
    let file = files[0].clone();
    let harness = Harness::new_ui(move |ui| linhas_do_arquivo(ui, &file, "diff-leitor", 100));
    harness.get_by_label("Removida: const limit = 10;");
    harness.get_by_label("Adicionada: const limit = 20;");
    harness.get_by_label("export const name = 1;");
}
