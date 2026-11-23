//! "Recolher/Expandir todas as pastas" no painel de diff (`diffCollapse.ts` do T3: `areAllDiffFilesCollapsed` e
//! `toggleAllDiffFiles`). O diff do Rizoma mostra um arquivo por vez com a árvore ao lado; a dobra que vale aqui é a
//! das pastas da árvore. O botão age só sobre as pastas listadas agora: as que o filtro escondeu mantêm a dobra.

use crate::contratos::utilitarios_web::{are_all_diff_files_collapsed, toggle_all_diff_files};
use crate::desktop::icones::Icon;
use crate::t3::diff::TreeRow;
use eframe::egui::Ui;
use std::collections::{BTreeSet, HashSet};

/// O rótulo do botão: "Expandir todas as pastas" quando todas as pastas listadas estão recolhidas.
pub(in crate::desktop) fn rotulo(rows: &[TreeRow], recolhidas: &HashSet<String>) -> Option<&'static str> {
    let chaves: Vec<&str> = rows.iter().filter(|r| r.is_dir).map(|r| r.path.as_str()).collect();
    if chaves.is_empty() {
        return None;
    }
    let atual: BTreeSet<String> = recolhidas.iter().cloned().collect();
    Some(if are_all_diff_files_collapsed(&chaves, &atual) { "Expandir todas as pastas" } else { "Recolher todas as pastas" })
}

/// Desenha o botão (só com pastas na árvore) e aplica o clique.
pub(in crate::desktop) fn botao(ui: &mut Ui, rows: &[TreeRow], recolhidas: &mut HashSet<String>) {
    let Some(texto) = rotulo(rows, recolhidas) else { return };
    let icone = if texto == "Expandir todas as pastas" { Icon::ChevronDown } else { Icon::ChevronRight };
    if crate::desktop::t3::ghost_button(ui, icone, texto).clicked() {
        let chaves: Vec<&str> = rows.iter().filter(|r| r.is_dir).map(|r| r.path.as_str()).collect();
        let atual: BTreeSet<String> = recolhidas.iter().cloned().collect();
        *recolhidas = toggle_all_diff_files(&chaves, &atual).into_iter().collect();
    }
}
