// Utilitários do cliente T3: data ISO, URL, imagem anexada, idiomas, visões salvas, PR atrasado, preparo da worktree, bytes e atalhos.
use crate::contratos::idiomas::*;
use crate::contratos::utilitarios_web::*;
use std::collections::{BTreeSet, HashMap};

#[test]
fn lista_com_conjuncao() {
    assert_eq!(format_conjunction_list(&[], "pt-BR"), "");
    assert_eq!(format_conjunction_list(&["A"], "pt-BR"), "A");
    assert_eq!(format_conjunction_list(&["A", "B"], "pt-BR"), "A e B");
    assert_eq!(format_conjunction_list(&["A", "B", "C"], "pt-BR"), "A, B e C");
    assert_eq!(format_conjunction_list(&["A", "B", "C"], "en"), "A, B, and C");
}

// Porte de apps/web/src/lib/formatBytes.test.ts.
#[test]
fn formata_bytes() {
    for (v, r) in [
        (0.0, "0 B"),
        (1023.0, "1023 B"),
        (1024.0, "1.00 KB"),
        (1536.0, "1.50 KB"),
        (1_047_552.0, "1023 KB"),
        (1_048_576.0, "1.00 MB"),
        (5.0 * 1024f64.powi(4), "5.00 TB"),
        (2048.0 * 1024f64.powi(4), "2048 TB"),
        (1023.6, "1.00 KB"),
        (1_048_100.0, "1.00 MB"),
        (1_073_217_536.0, "1.00 GB"),
    ] {
        assert_eq!(format_bytes(v), r, "{v}");
    }
}

// Porte de apps/web/src/lib/diffCollapse.test.ts.
#[test]
fn dobra_todos_os_arquivos_do_diff() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(toggle_all_diff_files(&["a", "b"], &s(&["a", "b", "hidden"])), s(&["hidden"]));
    assert_eq!(toggle_all_diff_files(&["a", "b"], &s(&["a", "hidden"])), s(&["a", "b", "hidden"]));
    assert!(!are_all_diff_files_collapsed(&[], &s(&["a"])));
}

#[test]
fn tecla_do_atalho() {
    let t = |key, code, alt_graph| surface_shortcut_key(&EventoTecla { key, code, alt_graph });
    assert_eq!(t("K", Some("KeyK"), false).as_deref(), Some("k"));
    assert_eq!(t("л", Some("KeyK"), false).as_deref(), Some("k"));
    assert_eq!(t("é", Some("Digit2"), false).as_deref(), Some("é"));
    assert_eq!(t("@", Some("KeyQ"), true), None);
    assert_eq!(t("q", Some("KeyQ"), true).as_deref(), Some("q"));
    assert_eq!(t("/", Some("Slash"), false).as_deref(), Some("/"));
}

