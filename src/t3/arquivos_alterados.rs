//! A árvore do cartão "arquivos alterados" da resposta (`ChangedFilesTree.tsx`): pastas compactadas, recolhíveis, com
//! somas de +/− por pasta; também lista só os caminhos que não têm diff.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ChangedFilesTree.tsx).

use super::diff::{flatten_rows, tree_nodes, Stat, TreeRow};
use std::collections::HashSet;

/// As linhas do cartão, na ordem da tela, a partir de `(caminho, +/−)`.
pub fn linhas(entries: &[(String, Option<Stat>)]) -> Vec<TreeRow> {
    let normalizado: Vec<(String, Option<Stat>)> = entries.iter().map(|(p, s)| (p.replace('\\', "/"), *s)).collect();
    flatten_rows(&tree_nodes(&normalizado))
}

/// Os caminhos de todas as pastas (para "Recolher tudo").
pub fn todas_as_pastas(rows: &[TreeRow]) -> HashSet<String> {
    rows.iter().filter(|r| r.is_dir).map(|r| r.path.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::diff::visible_rows;

    fn s(a: u32, d: u32) -> Option<Stat> {
        Some(Stat { additions: a, deletions: d })
    }

    #[test]
    fn pasta_soma_e_compacta_cadeia() {
        let rows = linhas(&[(r"src\a\b\x.rs".into(), s(2, 1)), ("src/a/b/y.rs".into(), s(3, 0)), ("README.md".into(), None)]);
        let pasta = rows.iter().find(|r| r.is_dir).expect("pasta");
        assert_eq!(pasta.name, "src/a/b");
        assert_eq!(pasta.stat, s(5, 1));
        assert_eq!(rows.iter().filter(|r| !r.is_dir).count(), 3);
    }

    #[test]
    fn recolher_esconde_so_os_filhos() {
        let rows = linhas(&[("a/x.rs".into(), s(1, 0)), ("a/y.rs".into(), s(1, 0)), ("z.rs".into(), s(1, 0))]);
        let fechadas = todas_as_pastas(&rows);
        let visiveis = visible_rows(&rows, &fechadas);
        assert_eq!(visiveis.len(), 2);
        assert!(visiveis.iter().any(|r| r.path == "z.rs"));
    }
}
