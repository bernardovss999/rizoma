// Bug (v0.2.0): trocar de pasta com a `gh` ainda lendo gravava os PRs do repositório anterior na lista do novo.
use super::{EstadoPr, aplicar_lista};

#[test]
fn pr_lista_antiga_cai_no_outro_repositorio() {
    let antigos = crate::t3::paineis::pr_lista::ler_lista_gh(r#"[{"number":5,"title":"Do repositório antigo","state":"OPEN"}]"#).unwrap();
    let mut e = EstadoPr { cwd: "C:/repo-novo".into(), carregando: true, ..Default::default() };
    aplicar_lista(&mut e, "C:/repo-antigo", "eu", Ok(antigos.clone()));
    assert!(e.lista.is_empty(), "a resposta atrasada de outra pasta é descartada: {:?}", e.lista);
    assert!(e.carregando, "a leitura da pasta nova continua em andamento");
    aplicar_lista(&mut e, "C:/repo-novo", "eu", Ok(antigos));
    assert_eq!(e.lista.len(), 1, "a resposta da própria pasta entra");
    assert!(!e.carregando);
}
