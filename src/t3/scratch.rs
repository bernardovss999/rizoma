//! D4: thread sem projeto (docs/user/thread-sidebar.md, "Start without a project"). Cada thread sem projeto trabalha
//! numa pasta própria dentro da pasta `scratch` dos dados do Rizoma, com o nome `aaaa-mm-dd-primeiras-palavras-id`.
//! Apagar a thread mantém a pasta. A pasta não é um repositório git, então diff e worktree ficam fora.

use std::path::{Path, PathBuf};

/// Quantas palavras da primeira mensagem entram no nome da pasta.
const WORDS: usize = 5;
/// Limite do trecho de palavras no nome (o Windows limita o caminho inteiro).
const SLUG_MAX: usize = 40;

/// `2026-11-19-converte-estes-pngs-a1b2c3d4`: data, primeiras palavras da mensagem e um id curto.
pub fn folder_name(date: &str, first_message: &str, id: &str) -> String {
    let date: String = date.chars().take(10).filter(|c| c.is_ascii_digit() || *c == '-').collect();
    let words: Vec<&str> = first_message.split_whitespace().take(WORDS).collect();
    let mut slug = crate::local::slugify(&words.join(" "));
    slug.truncate(SLUG_MAX);
    let slug = slug.trim_matches('-').to_owned();
    let alnum: Vec<char> = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let short: String = alnum[alnum.len().saturating_sub(8)..].iter().collect();
    let mut name = date.trim_matches('-').to_owned();
    for part in [slug, short] {
        if !part.is_empty() {
            if !name.is_empty() {
                name.push('-');
            }
            name.push_str(&part);
        }
    }
    if name.is_empty() { "thread".into() } else { name }
}

/// Cria (se faltar) a pasta da thread sem projeto sob `root/scratch`. Devolve o caminho.
pub fn create(root: &Path, date: &str, first_message: &str, id: &str) -> std::io::Result<PathBuf> {
    let path = root.join("scratch").join(folder_name(date, first_message, id));
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

/// A pasta fica dentro de `root/scratch`? (usado para esconder diff, branch e worktree nessas threads).
pub fn is_scratch(root: &Path, cwd: &str) -> bool {
    !cwd.is_empty() && Path::new(cwd).starts_with(root.join("scratch"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_da_pasta_tem_data_palavras_e_id() {
        assert_eq!(folder_name("2026-09-25 10:11:12", "Convert these PNGs to WebP, please and thanks", "t17-a1b2c3d4e5f6"), "2026-09-25-convert-these-pngs-to-webp-c3d4e5f6");
        assert_eq!(folder_name("2026-11-19", "Converta as imagens", "xy"), "2026-11-19-converta-as-imagens-xy");
        assert_eq!(folder_name("2026-11-19", "   ", "abc"), "2026-11-19-abc");
        assert_eq!(folder_name("", "", ""), "thread");
    }

    #[test]
    fn nome_nunca_tem_caractere_proibido_no_windows() {
        let name = folder_name("2026-11-19", "a/b\\c:d*e?f\"g<h>i|j k", "id");
        assert!(!name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']), "{name}");
        let longo = folder_name("2026-11-19", &"palavra ".repeat(30), "id");
        assert!(longo.len() <= 10 + 1 + SLUG_MAX + 1 + 8, "{longo}");
    }

    #[test]
    fn cria_a_pasta_e_reconhece_que_e_sem_projeto() {
        let root = std::env::temp_dir().join(format!("rizoma-scratch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = create(&root, "2026-11-19", "oi mundo", "abcdef123456").unwrap();
        assert!(path.is_dir());
        assert!(is_scratch(&root, &path.to_string_lossy()));
        assert!(!is_scratch(&root, &root.to_string_lossy()));
        assert!(!is_scratch(&root, ""));
        // Criar de novo não falha (a pasta já existe).
        assert!(create(&root, "2026-11-19", "oi mundo", "abcdef123456").is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }
}
