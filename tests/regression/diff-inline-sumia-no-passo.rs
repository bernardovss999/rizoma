//! A edição no passo não mostrava o diff daquele arquivo.
use super::*;

#[test]
fn passo_de_edicao_recorta_o_diff_do_arquivo() {
    let diff = "\
diff --git a/src/main.rs b/src/main.rs
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,2 +1,2 @@
-velho
+novo
";
    let trecho = diff_do_passo(StepKind::Edit, "src/main.rs", diff);
    assert!(trecho.contains("+novo"), "{trecho}");
    assert!(trecho.contains("-velho"), "{trecho}");
    assert!(diff_do_passo(StepKind::Read, "src/main.rs", diff).is_empty());
}
