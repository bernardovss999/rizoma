// Bug: git/gh rodavam com wait_with_output sem prazo; um prompt de credencial ou rede parada travava o app para sempre.
use super::*;
use std::time::{Duration, Instant};

#[test]
fn comando_que_nao_termina_e_encerrado_no_prazo() {
    let (programa, args): (&str, &[&str]) = if cfg!(windows) { ("ping", &["-n", "30", "127.0.0.1"]) } else { ("sleep", &["30"]) };
    let inicio = Instant::now();
    let erro = executar(programa, &std::env::temp_dir(), args, None, Duration::from_millis(400)).unwrap_err();
    assert!(inicio.elapsed() < Duration::from_secs(10), "esperou {:?}", inicio.elapsed());
    assert!(erro.contains("demorou"), "{erro}");
}

#[test]
fn comando_rapido_continua_devolvendo_a_saida() {
    let saida = executar("git", &std::env::temp_dir(), &["--version"], None, Duration::from_secs(30)).unwrap();
    assert!(saida.starts_with("git version"), "{saida}");
}

#[test]
fn git_do_rizoma_roda_com_quotepath_desligado() {
    let dir = std::env::temp_dir().join(format!("rizoma-git-qp-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    git_output(&dir, &["init", "-q"]).unwrap();
    let texto = git_output(&dir, &["config", "--get", "core.quotepath"]).unwrap();
    assert_eq!(texto.trim(), "false", "todo git do Rizoma devia rodar com core.quotepath=false");
    let _ = remove_tree(&dir, Duration::from_secs(10));
}
