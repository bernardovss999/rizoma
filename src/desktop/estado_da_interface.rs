//! Estado de interface que NÃO pode morar na pasta do projeto do usuário. O T3 guarda isso no estado do app
//! (`uiStateStore`, `rightPanelStore`), nunca na árvore do repositório. Aqui ele vai para a pasta de dados do app, por
//! hash do caminho do projeto (`<dados>/projetos/<hash>/…`), e o que já existia em `<pasta>/.rizoma/*.json` migra para
//! lá na primeira leitura (move e, se a pasta `.rizoma` ficar vazia, apaga).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static BASE: OnceLock<PathBuf> = OnceLock::new();

/// Chamado uma vez ao abrir o app, com a pasta de dados (`Local::data_path("")`).
pub(in crate::desktop) fn definir_base(pasta_de_dados: PathBuf) {
    let _ = BASE.set(pasta_de_dados);
}

fn base() -> PathBuf {
    BASE.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("rizoma-estado-da-interface"))
}

/// FNV-1a de 64 bits: estável entre versões do Rust (o `DefaultHasher` não garante isso).
fn hash_do_caminho(cwd: &Path) -> String {
    let normal = cwd.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in normal.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// A pasta de estado de interface deste projeto, dentro dos dados do app.
pub(in crate::desktop) fn pasta_do_projeto(cwd: &Path) -> PathBuf {
    base().join("projetos").join(hash_do_caminho(cwd))
}

/// O arquivo de estado `nome` deste projeto. Se ainda não existe e há um antigo em `<cwd>/.rizoma/<nome>`, ele é movido
/// para cá (migração). Faz `stat`/cópia: chame de uma thread de trabalho, nunca do quadro.
pub(in crate::desktop) fn arquivo_migrando(cwd: &Path, nome: &str) -> PathBuf {
    let novo = pasta_do_projeto(cwd).join(nome);
    if novo.exists() {
        return novo;
    }
    let velho = cwd.join(".rizoma").join(nome);
    if velho.is_file() {
        if let Some(pai) = novo.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        // Copia e só então apaga: se a cópia falhar, o arquivo antigo continua sendo lido de onde estava.
        if std::fs::copy(&velho, &novo).is_ok() {
            let _ = std::fs::remove_file(&velho);
            let _ = std::fs::remove_dir(cwd.join(".rizoma")); // só some se ficou vazia
        } else {
            return velho;
        }
    }
    novo
}

/// Grava `conteudo` no arquivo de estado do projeto (cria a pasta). Pode bloquear: use numa thread.
pub(in crate::desktop) fn gravar(cwd: &Path, nome: &str, conteudo: &str) -> std::io::Result<()> {
    let caminho = pasta_do_projeto(cwd).join(nome);
    if let Some(pai) = caminho.parent() {
        std::fs::create_dir_all(pai)?;
    }
    std::fs::write(caminho, conteudo)
}

/// Grava numa thread (o quadro não espera o disco).
pub(in crate::desktop) fn gravar_em_segundo_plano(cwd: &Path, nome: &str, conteudo: String) {
    // Nos testes de tela a gravação é imediata (eles leem o arquivo logo depois), salvo no modo assíncrono.
    #[cfg(test)]
    if !super::carga_bg::assincrono_neste_teste() {
        let _ = gravar(cwd, nome, &conteudo);
        return;
    }
    let (cwd, nome) = (cwd.to_path_buf(), nome.to_owned());
    std::thread::spawn(move || {
        let _ = gravar(&cwd, &nome, &conteudo);
    });
}

/// Lê o arquivo de estado (migrando o antigo). Pode bloquear: use numa thread.
pub(in crate::desktop) fn ler_migrando(cwd: &Path, nome: &str) -> Option<String> {
    std::fs::read_to_string(arquivo_migrando(cwd, nome)).ok()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn hash_ignora_barra_final_e_maiusculas_mas_separa_pastas() {
        assert_eq!(hash_do_caminho(Path::new("C:\\Projetos\\A")), hash_do_caminho(Path::new("c:/projetos/a/")));
        assert_ne!(hash_do_caminho(Path::new("C:\\Projetos\\A")), hash_do_caminho(Path::new("C:\\Projetos\\B")));
    }
}
