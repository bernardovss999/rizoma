//! Atalhos padrão irmãos. Origem: apps/server/src/keybindings.ts (T3 #40525): um comando pode ter mais de um atalho
//! padrão (Nova thread: Ctrl+N e Ctrl+Shift+O); todos valem, e trocar o atalho mostrado (o primeiro) mantém os outros.
use crate::t3::atalhos::Custom;
use crate::t3::keys::{parse_shortcut, Shortcut, DEFAULTS};

/// As teclas em vigor de um comando configurável: a trocada (ou o primeiro padrão) e os demais padrões do comando.
pub fn teclas_ativas(custom: &Custom, command: &str) -> Vec<String> {
    let padroes: Vec<&str> = DEFAULTS.iter().filter(|b| b.command == command).map(|b| b.key).collect();
    let mut teclas = vec![custom.key_for(command)];
    for irmao in padroes.iter().skip(1) {
        if !teclas.iter().any(|t| t == irmao) {
            teclas.push((*irmao).to_owned());
        }
    }
    teclas.retain(|t| !t.is_empty());
    teclas
}

pub fn atalhos_ativos(custom: &Custom, command: &str) -> Vec<Shortcut> {
    teclas_ativas(custom, command).iter().filter_map(|t| parse_shortcut(t)).collect()
}
