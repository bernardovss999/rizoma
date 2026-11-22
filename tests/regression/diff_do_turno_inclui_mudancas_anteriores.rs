use crate::t3::checkpoint::{capture, diff_since, ref_name};
use std::{fs, path::Path, process::Command};

fn git(dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new("git").current_dir(dir)
        .args(["-c", "user.name=Teste", "-c", "user.email=teste@example.com"])
        .args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

// O resumo do turno incluía alterações do usuário que já estavam na pasta antes do envio.
#[test]
fn diff_mostra_somente_o_que_mudou_desde_o_checkpoint() {
    let dir = std::env::temp_dir().join(format!("rizoma-diff-anterior-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    fs::write(dir.join("usuario.txt"), "base\n").unwrap();
    fs::write(dir.join("agente.txt"), "base\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Base"]);
    fs::write(dir.join("usuario.txt"), "alteração em andamento\n").unwrap();
    git(&dir, &["add", "usuario.txt"]);
    fs::write(dir.join("nota anterior.txt"), "ainda sem git add\n").unwrap();
    let staged_before = git(&dir, &["diff", "--cached"]);
    let point = capture(&dir, &ref_name("regressao", 1)).unwrap().unwrap();
    fs::write(dir.join("agente.txt"), "editado no turno\n").unwrap();
    fs::write(dir.join("novo.txt"), "novo no turno\n").unwrap();

    let changes = diff_since(&dir, &point).unwrap();
    let staged_after = git(&dir, &["diff", "--cached"]);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(staged_before, staged_after);
    assert!(changes.contains("+editado no turno"));
    assert!(changes.contains("+novo no turno"));
    assert!(!changes.contains("usuario.txt"));
    assert!(!changes.contains("nota anterior.txt"));
}
