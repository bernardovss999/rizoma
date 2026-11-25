// Bug (v0.2.0): "Trazer do GitHub" só olhava o remoto `origin`; com o GitHub noutro remoto (ex.: `github`) dava erro.
use super::ler_github_com;

#[test]
fn issues_remoto_github_fora_do_origin() {
    let dir = std::env::temp_dir().join(format!("rz-forja-remoto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for args in [&["init", "-q"][..], &["remote", "add", "origin", "C:/copias/local"], &["remote", "add", "github", "https://github.com/dono/projeto.git"]] {
        crate::gitops::git_output(&dir, args).unwrap();
    }
    let pedidos = std::cell::RefCell::new(Vec::<String>::new());
    let lidas = ler_github_com(&dir, &|args| {
        pedidos.borrow_mut().push(args.join(" "));
        Ok("[]".into())
    });
    assert!(lidas.is_ok(), "o repositório do remoto `github` tem de ser lido: {:?}", lidas.err());
    let pedidos = pedidos.borrow();
    assert!(!pedidos.is_empty() && pedidos.iter().all(|p| p.contains("--repo dono/projeto")), "a gh é chamada com o repositório certo: {pedidos:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
