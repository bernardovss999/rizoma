// T3 #41070 (`useHandleNewThread.test.ts`): a conversa nova abre na hora com o modo provisório; o defaultThreadEnvMode
// do t3.json chega depois e só vale se ninguém mudou o espaço de trabalho; o envio espera a leitura pendente.
use crate::contratos::rascunho_t3_json::{Pendente, modo_do_t3_json};

#[test]
fn abre_antes_da_leitura_e_depois_aplica_o_modo_do_arquivo() {
    let mut p = Pendente::default();
    let g = p.abrir("C:/proj", false);
    assert!(p.aguardando("C:/proj", false), "o envio espera a leitura");
    assert_eq!(p.concluir(g, "C:/proj", false, Some("worktree")), Some(true));
    assert!(!p.aguardando("C:/proj", true), "depois de ler, nada a esperar");
}

#[test]
fn escolha_feita_durante_a_leitura_fica() {
    let mut p = Pendente::default();
    let g = p.abrir("C:/proj", true);
    // A pessoa desligou "Usar worktree" enquanto o arquivo era lido.
    assert!(!p.aguardando("C:/proj", false), "com escolha feita, o envio não espera");
    assert_eq!(p.concluir(g, "C:/proj", false, Some("worktree")), None, "o arquivo não pisa na escolha");
}

#[test]
fn leitura_superada_ou_de_outra_pasta_nao_aplica() {
    let mut p = Pendente::default();
    let velha = p.abrir("C:/a", false);
    let nova = p.abrir("C:/b", false);
    assert_eq!(p.concluir(velha, "C:/b", false, Some("worktree")), None, "outro rascunho abriu");
    assert_eq!(p.concluir(nova, "C:/outra", false, Some("worktree")), None, "a pasta mudou");
    let g = p.abrir("C:/b", false);
    assert_eq!(p.concluir(g, "C:/b", false, Some("local")), None, "o arquivo pede o mesmo modo");
    let g = p.abrir("C:/b", false);
    p.cancelar();
    assert_eq!(p.concluir(g, "C:/b", false, Some("worktree")), None, "enviou ou abriu outra conversa");
}

#[test]
fn modo_lido_do_t3_json_real() {
    let raiz = std::env::temp_dir().join(format!("rizoma-t3json-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&raiz).unwrap();
    assert_eq!(modo_do_t3_json(&raiz), None, "sem arquivo");
    std::fs::write(raiz.join("t3.json"), r#"{"defaultThreadEnvMode":"worktree"}"#).unwrap();
    assert_eq!(modo_do_t3_json(&raiz).as_deref(), Some("worktree"));
    std::fs::write(raiz.join("t3.json"), r#"{"defaultThreadEnvMode":"nuvem"}"#).unwrap();
    assert_eq!(modo_do_t3_json(&raiz), None, "valor fora do esquema");
    let _ = std::fs::remove_dir_all(&raiz);
}
