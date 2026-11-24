// T3 #27391 (`shell.test.ts`, "preserves PATH and PATHEXT order and discovers executables after a miss"): a busca do
// executável respeita a ordem do PATH, acha o programa instalado depois de uma busca que falhou (sem guardar a falha)
// e ignora pasta inexistente. No Rizoma a busca roda fora da janela (dados_vivos.rs, padroes_view.rs `reload_harnesses`).
use crate::harness::{Delivery, Roots, catalog};
use std::path::PathBuf;

fn claude(roots: &Roots) -> Option<PathBuf> {
    catalog(roots, false).into_iter().find(|h| h.label == "Claude Code").and_then(|h| match h.delivery {
        Delivery::Cli { exe, .. } => Some(exe),
        _ => None,
    })
}

#[test]
fn ordem_do_path_e_programa_achado_depois_de_uma_falha() {
    let raiz = std::env::temp_dir().join(format!("rizoma-path-{}-{}", std::process::id(), crate::threads::now_ms()));
    let (primeira, depois, sumida) = (raiz.join("primeira"), raiz.join("depois"), raiz.join("nao-existe"));
    std::fs::create_dir_all(&primeira).unwrap();
    std::fs::create_dir_all(&depois).unwrap();
    let vazia = raiz.join("vazia");
    let roots = Roots { local: vazia.clone(), roaming: vazia.clone(), home: vazia, path: vec![sumida, primeira.clone(), depois.clone()] };
    assert_eq!(claude(&roots), None, "nada instalado ainda");
    std::fs::write(depois.join("claude.exe"), "").unwrap();
    assert_eq!(claude(&roots), Some(depois.join("claude.exe")), "a falha anterior não fica guardada");
    std::fs::write(primeira.join("claude.exe"), "").unwrap();
    assert_eq!(claude(&roots), Some(primeira.join("claude.exe")), "a pasta que vem antes no PATH ganha");
    // Uma pasta com o nome do programa não é executável.
    std::fs::remove_file(primeira.join("claude.exe")).unwrap();
    std::fs::create_dir_all(primeira.join("claude.exe")).unwrap();
    assert_eq!(claude(&roots), Some(depois.join("claude.exe")));
    let _ = std::fs::remove_dir_all(&raiz);
}
