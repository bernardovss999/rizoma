//! Testes estruturais anti-regressão da própria suíte e invariantes do Rizoma.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn coletar_rs(dir: &Path, saida: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            coletar_rs(&path, saida);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            saida.push(path);
        }
    }
}

/// Garante que nenhum arquivo de teste em `tests/regression/` fique esquecido sem `mod` nem `#[path]`.
#[test]
fn nenhum_arquivo_de_regressao_fica_orfao() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut todos_rs = Vec::new();
    coletar_rs(&raiz.join("src"), &mut todos_rs);
    coletar_rs(&raiz.join("tests/regression"), &mut todos_rs);

    let conteudos: Vec<(PathBuf, String)> = todos_rs
        .into_iter()
        .filter_map(|p| fs::read_to_string(&p).ok().map(|c| (p, c)))
        .collect();

    let mut reg_rs = Vec::new();
    coletar_rs(&raiz.join("tests/regression"), &mut reg_rs);
    assert!(!reg_rs.is_empty(), "nenhum teste encontrado em tests/regression");

    let mut orfaos = Vec::new();
    for caminho in &reg_rs {
        let Some(nome) = caminho.file_name().and_then(|n| n.to_str()) else { continue };
        let stem = caminho.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let decl_mod = format!("mod {stem};");
        let ligado = conteudos.iter().any(|(outro, texto)| {
            outro != caminho && (texto.contains(nome) || texto.contains(&decl_mod))
        });
        if !ligado {
            orfaos.push(nome.to_owned());
        }
    }
    assert!(
        orfaos.is_empty(),
        "arquivos em tests/regression/ sem mod ou #[path] (o Cargo não executa!): {orfaos:?}"
    );
}

/// Todo `#[ignore]` precisa explicar o motivo (`#[ignore = "..."]`), para não silenciar testes sem rastreabilidade.
#[test]
fn todos_os_ignore_tem_motivo_explicito() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut todos_rs = Vec::new();
    coletar_rs(&raiz.join("src"), &mut todos_rs);
    coletar_rs(&raiz.join("tests/regression"), &mut todos_rs);

    let mut sem_motivo = Vec::new();
    for caminho in todos_rs {
        if caminho.file_name().and_then(|n| n.to_str()) == Some("integridade_da_suite.rs") {
            continue;
        }
        let Ok(texto) = fs::read_to_string(&caminho) else { continue };
        for (idx, linha) in texto.lines().enumerate() {
            let t = linha.trim();
            if t == "#[ignore]" || (t.starts_with("#[ignore") && !t.contains('=')) {
                sem_motivo.push(format!("{}:{}", caminho.display(), idx + 1));
            }
        }
    }
    assert!(
        sem_motivo.is_empty(),
        "testes com #[ignore] sem motivo explícito: {sem_motivo:?}"
    );
}

/// Garante que `Cargo.toml`, `Cargo.lock` e `README.md` concordam com a versão atual do pacote.
#[test]
fn versao_do_cargo_toml_cargo_lock_e_readme_sincronizadas() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let versao = env!("CARGO_PKG_VERSION");

    let cargo_toml = fs::read_to_string(raiz.join("Cargo.toml")).expect("lê Cargo.toml");
    assert!(
        cargo_toml.contains(&format!("version = \"{versao}\"")),
        "Cargo.toml sem version = \"{versao}\""
    );

    let cargo_lock = fs::read_to_string(raiz.join("Cargo.lock")).expect("lê Cargo.lock");
    let bloco_esperado = format!("name = \"rizoma\"\nversion = \"{versao}\"");
    let bloco_crlf = format!("name = \"rizoma\"\r\nversion = \"{versao}\"");
    assert!(
        cargo_lock.contains(&bloco_esperado) || cargo_lock.contains(&bloco_crlf),
        "Cargo.lock desatualizado para rizoma {versao}"
    );

    let readme = fs::read_to_string(raiz.join("README.md")).expect("lê README.md");
    assert!(
        readme.contains(&format!("### v{versao} — ")),
        "README.md sem entrada ### v{versao} — "
    );
}

/// Garante que toda página declarada em `ajustes::nucleo::PAGINAS` está acessível em `GRUPOS` e tem nome próprio.
#[test]
fn paginas_de_ajustes_estao_todas_nos_grupos() {
    use crate::desktop::ajustes::nucleo::{GRUPOS, PAGINAS, nome_pagina};

    let nos_grupos: HashSet<&str> = GRUPOS
        .iter()
        .flat_map(|(_, ids)| ids.iter().copied())
        .collect();

    for &pagina in PAGINAS {
        assert!(
            nos_grupos.contains(pagina),
            "página de ajustes `{pagina}` não está em GRUPOS (inacessível na UI)"
        );
        if pagina != "geral" {
            assert_ne!(
                nome_pagina(pagina),
                "Geral",
                "página `{pagina}` caiu no fallback de nome_pagina"
            );
        }
    }
}
