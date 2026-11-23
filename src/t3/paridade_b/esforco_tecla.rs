//! Teclado no seletor de esforço. Origem: apps/web/src/components/chat/ComposerModelEffort.tsx (T3 #40798):
//! as setas andam um nível; uma letra pula para o próximo nível cujo rótulo começa com ela, dando a volta.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeclaEsforco {
    Anterior,
    Proximo,
    Letra(char),
}

/// Índice do nível que a tecla escolhe, a partir de `atual`; `None` se nada combina.
pub fn nivel_pela_tecla(rotulos: &[String], atual: usize, tecla: TeclaEsforco) -> Option<usize> {
    if rotulos.is_empty() {
        return None;
    }
    let atual = atual.min(rotulos.len() - 1);
    match tecla {
        TeclaEsforco::Anterior => Some(atual.saturating_sub(1)),
        TeclaEsforco::Proximo => Some((atual + 1).min(rotulos.len() - 1)),
        TeclaEsforco::Letra(c) if c.is_whitespace() || c.is_control() => None,
        TeclaEsforco::Letra(c) => {
            let letra: String = c.to_lowercase().collect();
            (1..=rotulos.len()).map(|passo| (atual + passo) % rotulos.len()).find(|&i| rotulos[i].to_lowercase().starts_with(&letra))
        }
    }
}

/// A tecla do quadro, se for uma que o seletor usa: setas, ou um único caractere digitado sem Ctrl/Alt/Cmd.
pub fn tecla_do_evento(ev: &eframe::egui::Event) -> Option<TeclaEsforco> {
    match ev {
        eframe::egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() => match key {
            eframe::egui::Key::ArrowLeft | eframe::egui::Key::ArrowUp => Some(TeclaEsforco::Anterior),
            eframe::egui::Key::ArrowRight | eframe::egui::Key::ArrowDown => Some(TeclaEsforco::Proximo),
            _ => None,
        },
        eframe::egui::Event::Text(t) => {
            let mut chars = t.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if !c.is_whitespace() => Some(TeclaEsforco::Letra(c)),
                _ => None,
            }
        }
        _ => None,
    }
}
