// Bug: as leituras de Git em segundo plano regravavam o índice (index.lock) e o clique em Commit falhava com "File exists".
use std::path::Path;
use std::time::{Duration, SystemTime};

#[test]
fn leituras_em_segundo_plano_nao_tomam_a_trava_do_indice() {
    let repo = super::temp_repo();
    std::fs::write(repo.join("b.txt"), "dois\n").unwrap();
    super::git(&repo, &["add", "-A"]);
    super::git(&repo, &["commit", "-q", "-m", "b"]);
    std::fs::write(repo.join("b.txt"), "dois\nmudou\n").unwrap();

    let ctx = eframe::egui::Context::default();
    let leituras: [(&str, &dyn Fn(&Path)); 4] = [
        ("status do painel Git", &|r| assert_eq!(crate::gitops::status(r).unwrap().changed.len(), 1)),
        ("status do cabeçalho e da barra", &|r| assert_eq!(crate::t3::diff::git_status(r).unwrap().dirty_files, 1)),
        ("diff da pasta", &|r| assert!(crate::sessions::git_diff(r).unwrap().contains("+mudou"))),
        ("diff do ramo", &|r| assert!(super::super::diff_ramo::ler_pedido(&ctx, r, &Some(None)).unwrap().contains("+mudou"))),
    ];
    let indice = repo.join(".git").join("index");
    let mut regravaram = Vec::new();
    for (n, (nome, ler)) in leituras.iter().enumerate() {
        // Mesmo conteúdo, data nova: é o que faz o git querer regravar o índice (e, para isso, tomar o index.lock).
        let data = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000 + n as u64 * 3_600);
        std::fs::File::options().write(true).open(repo.join("a.txt")).unwrap().set_modified(data).unwrap();
        let antes = std::fs::read(&indice).unwrap();
        ler(&repo);
        if std::fs::read(&indice).unwrap() != antes {
            regravaram.push(*nome);
        }
    }
    let _ = crate::gitops::remove_tree(&repo, Duration::from_secs(5));
    assert!(regravaram.is_empty(), "regravaram o índice: {regravaram:?}");
}
