// Bug: `gitops::status` sem core.quotepath=false/-z mostrava "Relat\303\263rio de mar\303\247o.md" no painel Git.
use super::*;

fn repo(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-git-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]).unwrap();
    dir
}

#[test]
fn arquivo_com_acento_e_espaco_aparece_com_o_nome_real() {
    let dir = repo("acento");
    std::fs::write(dir.join("Relatório de março.md"), "x").unwrap();
    std::fs::write(dir.join("simples.txt"), "x").unwrap();
    let status = status(&dir).unwrap();
    let nomes: Vec<&str> = status.changed.iter().map(|(_, p)| p.as_str()).collect();
    assert!(nomes.contains(&"Relatório de março.md"), "{nomes:?}");
    assert!(nomes.contains(&"simples.txt"), "{nomes:?}");
    let _ = remove_tree(&dir, std::time::Duration::from_secs(10));
}

#[test]
fn renomeado_com_acento_traz_o_novo_nome() {
    let dir = repo("renome");
    std::fs::write(dir.join("antigo.md"), "conteudo suficiente para o git detectar o renome\n".repeat(5)).unwrap();
    git(&dir, &["add", "-A"]).unwrap();
    git(&dir, &["-c", "user.name=T", "-c", "user.email=t@invalid", "commit", "-qm", "base"]).unwrap();
    git(&dir, &["mv", "antigo.md", "ação nova.md"]).unwrap();
    let status = status(&dir).unwrap();
    assert!(status.changed.iter().any(|(_, p)| p == "ação nova.md"), "{:?}", status.changed);
    let _ = remove_tree(&dir, std::time::Duration::from_secs(10));
}
