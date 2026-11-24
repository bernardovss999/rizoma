//! AltGr digita texto, não dispara atalho (`surfaceShortcutKey.ts` do T3, `surface_shortcut_key` em
//! `contratos::utilitarios_web`).
//!
//! No Windows o AltGr chega ao egui como Ctrl+Alt, junto com o caractere digitado (no ABNT2, AltGr+Q é `/` e AltGr+W
//! é `?`). Se no mesmo quadro veio um texto que o T3 trata como texto do AltGr (não é uma letra ou um número só),
//! a tecla com Ctrl+Alt fica para o campo de texto e nenhum atalho a consome. A letra de teclado não latino já cai na
//! tecla física: o egui só dá `Key::A`…`Key::Z` pelo caractere latino e, sem ele, usa a tecla física.

use crate::contratos::utilitarios_web::{surface_shortcut_key, EventoTecla};
use eframe::egui;

/// Algum texto deste quadro é texto do AltGr (o T3 devolve `None` para ele).
pub(in crate::desktop) fn digitou_com_altgr(eventos: &[egui::Event]) -> bool {
    eventos.iter().any(|e| match e {
        egui::Event::Text(t) => !t.is_empty() && surface_shortcut_key(&EventoTecla { key: t, code: None, alt_graph: true }).is_none(),
        _ => false,
    })
}
