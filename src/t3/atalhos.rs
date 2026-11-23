//! Atalhos que a pessoa pode trocar: os comandos do Início que têm tecla própria, o que ela escolheu, os conflitos e o
//! arquivo `atalhos.json`. A leitura de teclas do egui e a janela ficam em `desktop/atalhos.rs`; aqui é só lógica.
//!
//! Os padrões vêm de `keys::DEFAULTS` (os do t3code). Só o que difere do padrão é gravado.

use super::keys::{Pressed, Shortcut, parse_shortcut, shortcut_label};
use std::collections::BTreeMap;

/// Os comandos que a tela de atalhos deixa trocar: `(comando, rótulo)`. A tecla padrão sai de `keys::DEFAULTS`.
pub const CONFIGURABLE: &[(&str, &str)] = &[
    ("commandPalette.toggle", "Paleta de comandos"),
    ("chat.new", "Nova thread"),
    ("sidebar.toggle", "Mostrar ou esconder a barra lateral"),
    ("composer.dictate", "Ditar por voz"),
    ("diff.toggle", "Mostrar ou esconder o diff"),
    ("terminal.toggle", "Abrir ou fechar o terminal"),
    ("thread.previous", "Thread anterior"),
    ("thread.next", "Próxima thread"),
    ("thread.rename", "Renomear a thread"),
    ("thread.menu", "Abrir o menu da thread"),
    ("navigation.back", "Voltar"),
    ("navigation.forward", "Avançar"),
    ("view.reopenClosed", "Reabrir a última visão fechada"),
    ("thread.pin", "Fixar a thread"),
    ("chat.newLocal", "Nova thread neste projeto"),
    ("chat.newWithoutProject", "Nova thread sem projeto"),
    ("thread.copyReference", "Copiar referência da thread"),
    ("filePicker.toggle", "Abrir arquivo do projeto"),
];

/// A busca de ações da janela de atalhos (T3 #28612): casa o nome ou o id do comando (`sidebar.toggle`), melhor
/// primeiro; consulta vazia devolve todas na ordem da lista.
pub fn buscar_acoes(consulta: &str) -> Vec<(&'static str, &'static str)> {
    if consulta.trim().is_empty() {
        return CONFIGURABLE.to_vec();
    }
    let textos: Vec<String> = CONFIGURABLE.iter().map(|(c, l)| format!("{l} {c}")).collect();
    let refs: Vec<&str> = textos.iter().map(String::as_str).collect();
    super::keys::rank(consulta, &refs).into_iter().map(|(i, _, _)| CONFIGURABLE[i]).collect()
}

/// A tecla padrão de um comando (`mod+k`), do `keys::DEFAULTS`.
pub fn default_key(command: &str) -> Option<&'static str> {
    super::keys::DEFAULTS.iter().find(|b| b.command == command).map(|b| b.key)
}

/// As trocas da pessoa: comando → tecla (`mod+shift+k`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Custom(pub BTreeMap<String, String>);

fn same(a: &Shortcut, b: &Shortcut) -> bool {
    // `mod` e `ctrl` são a mesma tecla fora do Mac.
    (a.modifier || a.ctrl) == (b.modifier || b.ctrl) && a.meta == b.meta && a.shift == b.shift && a.alt == b.alt && a.key == b.key
}

/// Tecla de função, ou com Ctrl/Alt: uma letra solta digitada no compositor nunca pode virar atalho.
fn valid(s: &Shortcut) -> bool {
    let function = s.key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)));
    function || s.modifier || s.ctrl || s.alt || s.meta
}

impl Custom {
    /// Lê o `atalhos.json`. Arquivo ruim ou comando/tecla inválidos são ignorados: voltam ao padrão.
    pub fn parse(raw: &str) -> Self {
        let map: BTreeMap<String, String> = serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_default();
        let mut custom = Custom::default();
        for (command, key) in map {
            if CONFIGURABLE.iter().any(|(c, _)| *c == command) && parse_shortcut(&key).is_some_and(|s| valid(&s)) {
                custom.0.insert(command, key);
            }
        }
        custom
    }

    /// `KeybindingsConfigWarning.tsx`: o que do `atalhos.json` foi ignorado (arquivo ilegível ou comando/tecla inválidos).
    pub fn warnings(raw: &str) -> Vec<String> {
        let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(raw.trim_start_matches('\u{feff}')) else {
            return vec!["o arquivo de atalhos não pôde ser lido".into()];
        };
        map.into_iter()
            .filter(|(command, key)| !(CONFIGURABLE.iter().any(|(c, _)| c == command) && parse_shortcut(key).is_some_and(|s| valid(&s))))
            .map(|(command, key)| format!("{command} = {key}"))
            .collect()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.0).unwrap_or_else(|_| "{}".into())
    }

    /// A tecla em vigor de um comando.
    pub fn key_for(&self, command: &str) -> String {
        self.0.get(command).cloned().unwrap_or_else(|| default_key(command).unwrap_or_default().to_owned())
    }

    pub fn shortcut_for(&self, command: &str) -> Option<Shortcut> {
        parse_shortcut(&self.key_for(command))
    }

    pub fn label_for(&self, command: &str) -> String {
        self.shortcut_for(command).map(|s| shortcut_label(&s, false)).unwrap_or_else(|| "sem atalho".into())
    }

    pub fn is_custom(&self, command: &str) -> bool {
        self.0.contains_key(command)
    }

    /// O rótulo do outro comando configurável que já usa esta tecla.
    pub fn conflict(&self, command: &str, key: &str) -> Option<&'static str> {
        let wanted = parse_shortcut(key)?;
        CONFIGURABLE.iter().filter(|(c, _)| *c != command).find(|(c, _)| self.shortcut_for(c).is_some_and(|s| same(&s, &wanted))).map(|(_, label)| *label)
    }

    /// Troca a tecla de um comando. Recusa tecla inválida, sem Ctrl/Alt e a que outro comando já usa.
    pub fn set(&mut self, command: &str, key: &str) -> Result<(), String> {
        if !CONFIGURABLE.iter().any(|(c, _)| *c == command) {
            return Err("Este comando não tem atalho configurável.".into());
        }
        let shortcut = parse_shortcut(key).filter(valid).ok_or("Use Ctrl ou Alt junto com a tecla (ou uma tecla F1 a F12).")?;
        if let Some(other) = self.conflict(command, key) {
            return Err(format!("“{}” já usa {}.", other, shortcut_label(&shortcut, false)));
        }
        if default_key(command).and_then(parse_shortcut).is_some_and(|d| same(&d, &shortcut)) {
            self.0.remove(command);
        } else {
            self.0.insert(command.to_owned(), key.to_owned());
        }
        Ok(())
    }

    pub fn reset(&mut self, command: &str) {
        self.0.remove(command);
    }

    /// O comando da tecla apertada, entre os configuráveis.
    pub fn command_for(&self, pressed: &Pressed) -> Option<&'static str> {
        CONFIGURABLE.iter().find(|(c, _)| self.shortcut_for(c).is_some_and(|s| matches_pressed(&s, pressed))).map(|(c, _)| *c)
    }
}

fn matches_pressed(s: &Shortcut, p: &Pressed) -> bool {
    (s.modifier || s.ctrl) == p.ctrl && s.meta == p.meta && s.shift == p.shift && s.alt == p.alt && s.key == p.key.to_lowercase()
}

/// O texto do atalho (`mod+shift+k`) a partir do que foi apertado, com `ctrl` valendo `mod`. `None` se a combinação não
/// serve (sem Ctrl/Alt e sem ser F1 a F12).
pub fn key_string(key: &str, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    let mut text = String::new();
    if ctrl {
        text.push_str("mod+");
    }
    if alt {
        text.push_str("alt+");
    }
    if shift {
        text.push_str("shift+");
    }
    text.push_str(&key.to_lowercase());
    parse_shortcut(&text).filter(valid)?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_comando_configuravel_tem_tecla_padrao_valida() {
        for (command, _) in CONFIGURABLE {
            let key = default_key(command).unwrap_or_else(|| panic!("{command} sem padrão"));
            assert!(parse_shortcut(key).is_some());
        }
        let custom = Custom::default();
        assert_eq!(custom.label_for("commandPalette.toggle"), "Ctrl+K");
        assert_eq!(custom.label_for("thread.next"), "Ctrl+Shift+]");
    }

    #[test]
    fn trocar_grava_so_a_diferenca_e_voltar_ao_padrao_apaga() {
        let mut c = Custom::default();
        c.set("sidebar.toggle", "mod+shift+b").unwrap();
        assert_eq!(c.key_for("sidebar.toggle"), "mod+shift+b");
        assert_eq!(c.0.len(), 1);
        assert_eq!(c.label_for("sidebar.toggle"), "Ctrl+Shift+B");
        c.set("sidebar.toggle", "mod+b").unwrap();
        assert!(c.0.is_empty(), "igual ao padrão não fica no arquivo");
        c.set("diff.toggle", "alt+d").unwrap();
        c.reset("diff.toggle");
        assert_eq!(c.key_for("diff.toggle"), "mod+d");
    }

    #[test]
    fn recusa_conflito_tecla_solta_e_comando_desconhecido() {
        let mut c = Custom::default();
        assert!(c.set("diff.toggle", "mod+k").unwrap_err().contains("Paleta de comandos"));
        assert!(c.set("diff.toggle", "k").is_err(), "letra solta digitaria no compositor");
        assert!(c.set("diff.toggle", "shift+k").is_err());
        assert!(c.set("diff.toggle", "f6").is_ok(), "tecla de função vale sozinha");
        assert!(c.set("nada", "mod+x").is_err());
        // A tecla padrão de outro comando fica livre quando ele muda.
        c.set("commandPalette.toggle", "mod+shift+k").unwrap();
        assert!(c.set("diff.toggle", "mod+k").is_ok());
    }

    #[test]
    fn arquivo_ruim_ou_com_lixo_volta_ao_padrao() {
        assert_eq!(Custom::parse("{quebrado"), Custom::default());
        let c = Custom::parse(r#"{"chat.new":"mod+shift+n","comando.falso":"mod+x","diff.toggle":"d","terminal.toggle":"???"}"#);
        assert_eq!(c.0.len(), 1);
        assert_eq!(c.key_for("chat.new"), "mod+shift+n");
        assert_eq!(c.key_for("diff.toggle"), "mod+d");
        assert_eq!(Custom::parse(&c.to_json()), c, "ida e volta");
    }

    #[test]
    fn tecla_apertada_acha_o_comando_pelo_atalho_em_vigor() {
        let mut c = Custom::default();
        let k = |key: &str, shift: bool| Pressed { ctrl: true, shift, key: key.into(), ..Default::default() };
        assert_eq!(c.command_for(&k("k", false)), Some("commandPalette.toggle"));
        assert_eq!(c.command_for(&k("[", true)), Some("thread.previous"));
        c.set("commandPalette.toggle", "mod+shift+y").unwrap();
        assert_eq!(c.command_for(&k("k", false)), None, "o padrão antigo deixa de valer");
        assert_eq!(c.command_for(&k("y", true)), Some("commandPalette.toggle"));
    }

    #[test]
    fn texto_do_atalho_a_partir_da_tecla_apertada() {
        assert_eq!(key_string("K", true, false, true).as_deref(), Some("mod+shift+k"));
        assert_eq!(key_string("f6", false, false, false).as_deref(), Some("f6"));
        assert_eq!(key_string("d", false, true, false).as_deref(), Some("alt+d"));
        assert_eq!(key_string("k", false, false, false), None);
        assert_eq!(key_string("k", false, false, true), None);
    }
}
