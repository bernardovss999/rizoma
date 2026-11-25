//! Caminhos do compositor e de projetos (`packages/shared/src/path.ts`): Windows/UNC/WSL, nome de pasta,
//! caminho colado com aspas do Finder/Explorer e caminho relativo ao projeto.
//! `foldLatinDiacritics` cobre Latin-1, Latin Estendido-A e o vietnamita (tabela própria, sem NFKD completo).

pub fn is_windows_drive_path(value: &str) -> bool {
    let mut c = value.chars();
    match (c.next(), c.next()) {
        (Some(d), Some(':')) if d.is_ascii_alphabetic() => matches!(c.next(), None | Some('/') | Some('\\')),
        _ => false,
    }
}

pub fn is_unc_path(value: &str) -> bool {
    value.starts_with("\\\\")
}

pub fn is_network_path(value: &str) -> bool {
    let mut c = value.chars();
    matches!((c.next(), c.next()), (Some('/' | '\\'), Some('/' | '\\')))
}

pub fn is_windows_absolute_path(value: &str) -> bool {
    is_unc_path(value) || is_windows_drive_path(value)
}

pub fn is_absolute_path(value: &str) -> bool {
    value.starts_with('/') || is_windows_absolute_path(value)
}

