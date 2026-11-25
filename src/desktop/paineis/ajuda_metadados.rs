//! `useFileMetadata` do T3: o tipo (pasta ou arquivo) e o tamanho de um caminho, para a dica de um arquivo
//! (`WorkspaceEntryTooltip`: "rótulo · 12 KB") e para o cabeçalho do visualizador. O alvo segue `getFileMetadataQueryAtom`:
//! `file://` vira caminho, a posição (`:12:3`) sai, `~/` e relativo resolvem pela pasta; só caminho absoluto, nunca
//! caminho de rede (no Windows, consultar `\host\…` entrega a credencial do usuário ao host) e até 512 caracteres.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/hooks/useFileMetadata.ts,
//! components/chat/WorkspaceEntryIcon.tsx e `formatAttachmentSize` de packages/client-runtime).

use crate::contratos::caminhos::{is_absolute_path, is_network_path};
use crate::contratos::links_arquivo::{parse_file_url_href, resolve_path_link_target, split_file_path_position};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct Metadados {
    pub pasta: bool,
    pub bytes: Option<u64>,
}

/// O caminho que pode ser consultado, ou `None` (relativo sem pasta, de rede, longo demais).
pub(in crate::desktop) fn alvo(caminho: &str, cwd: &str) -> Option<String> {
    let caminho = caminho.trim();
    let alvo = if caminho.to_ascii_lowercase().starts_with("file://") {
        parse_file_url_href(caminho, None).map(|(p, _)| p)?
    } else {
        let sem_posicao = split_file_path_position(caminho, "").path;
        if sem_posicao.starts_with("~/") || cwd.is_empty() { sem_posicao } else { split_file_path_position(&resolve_path_link_target(&sem_posicao, cwd), "").path }
    };
    let absoluto = is_absolute_path(&alvo) || alvo.starts_with("~/");
    (absoluto && !is_network_path(&alvo) && alvo.chars().count() <= 512).then_some(alvo)
}

/// Lê os metadados do disco (o `stat` do servidor do T3).
pub(in crate::desktop) fn ler(caminho: &str, cwd: &str) -> Option<Metadados> {
    crate::desktop::carga_bg::registrar_leitura("metadados", caminho);
    let alvo = alvo(caminho, cwd)?;
    let local = match alvo.strip_prefix("~/") {
        Some(resto) => PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?).join(resto),
        None => PathBuf::from(&alvo),
    };
    let m = std::fs::metadata(local).ok()?;
    Some(Metadados { pasta: m.is_dir(), bytes: m.is_file().then_some(m.len()) })
}

/// `formatAttachmentSize`: KB arredondado para cima (no mínimo 1); a unidade é escolhida depois de arredondar.
pub(in crate::desktop) fn tamanho(bytes: u64) -> String {
    let kb = bytes.div_ceil(1024).max(1);
    if kb >= 1024 { format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0)).replace('.', ",") } else { format!("{kb} KB") }
}

/// `WorkspaceEntryTooltip`: o rótulo e, se houver, " · tamanho".
pub(in crate::desktop) fn dica(rotulo: &str, meta: Option<Metadados>) -> String {
    match meta.and_then(|m| m.bytes) {
        Some(bytes) => format!("{rotulo} · {}", tamanho(bytes)),
        None => rotulo.to_owned(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tamanho_como_o_t3() {
        assert_eq!(tamanho(0), "1 KB");
        assert_eq!(tamanho(1), "1 KB");
        assert_eq!(tamanho(1025), "2 KB");
        assert_eq!(tamanho(1023 * 1024 + 512), "1,0 MB", "arredonda antes de escolher a unidade");
        assert_eq!(tamanho(5 * 1024 * 1024), "5,0 MB");
    }

    #[test]
    fn alvo_recusa_rede_relativo_sem_pasta_e_longo() {
        assert_eq!(alvo("src/a.rs:12:3", "/repo").as_deref(), Some("/repo/src/a.rs"));
        assert_eq!(alvo("file:///repo/b.txt", "").as_deref(), Some("/repo/b.txt"));
        assert_eq!(alvo("a.rs", ""), None, "relativo sem pasta");
        assert_eq!(alvo(r"\\servidor\c\x.txt", ""), None, "rede: não consulta");
        assert_eq!(alvo("//servidor/x.txt", ""), None);
        assert_eq!(alvo(&format!("/{}", "a".repeat(600)), ""), None, "longo demais");
        assert_eq!(alvo("~/notas.md", "/repo").as_deref(), Some("~/notas.md"));
    }

    #[test]
    fn ler_arquivo_e_pasta_reais() {
        let dir = std::env::temp_dir().join(format!("rz18-pb-meta-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), vec![b'x'; 3000]).unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        assert_eq!(ler("a.txt", &cwd), Some(Metadados { pasta: false, bytes: Some(3000) }));
        assert_eq!(ler("sub", &cwd), Some(Metadados { pasta: true, bytes: None }));
        assert_eq!(ler("nao-existe.txt", &cwd), None);
        assert_eq!(dica("a.txt", ler("a.txt", &cwd)), "a.txt · 3 KB");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
