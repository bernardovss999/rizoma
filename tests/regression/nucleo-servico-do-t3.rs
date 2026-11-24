//! O núcleo local não tinha as decisões do servidor do T3 v0.1.11: a fila entregava sempre o índice 0,
//! não havia teto de modo, transição de sessão, compactação ociosa nem política de comando.

use crate::servico::agenda;
use crate::servico::checkpoint;
use crate::servico::comando;
use crate::servico::continuacao;
use crate::servico::fila;
use crate::servico::ignorar;
use crate::servico::stream;

#[test]
fn fila_intercala_conclusao_e_mensagem_pela_hora() {
    let itens = [
        fila::ItemFila { indice: 0, automatico: false, pedido_em_ms: 30, ordem: 2 },
        fila::ItemFila { indice: 1, automatico: true, pedido_em_ms: 20, ordem: 1 },
        fila::ItemFila { indice: 2, automatico: true, pedido_em_ms: 40, ordem: 3 },
        fila::ItemFila { indice: 3, automatico: false, pedido_em_ms: 10, ordem: 0 },
    ];
    assert_eq!(fila::ordem_de_entrega(&itens), vec![3, 1, 0, 2]);
}

#[test]
fn politica_de_comando_dos_provedores_conhecidos() {
    assert!(comando::eh_saida_de_conta(" /Logout ", 0));
    assert!(!comando::eh_saida_de_conta("/logout", 1));
    assert!(comando::eh_manutencao_nativa("/compact", 0));
    let claude = comando::do_claude();
    assert_eq!(comando::decidir_desvio(claude, false).unwrap(), comando::Desvio::Ativo);
    assert!(comando::decidir_desvio(claude, true).is_err());
    assert_eq!(
        comando::decidir_bifurcacao(claude, true, true, true, "completed", true, true).unwrap(),
        comando::Bifurcacao::Nativa
    );
    let cursor = comando::do_cursor();
    assert_eq!(
        comando::decidir_bifurcacao(cursor, true, true, true, "completed", false, false).unwrap(),
        comando::Bifurcacao::ContextoPortatil
    );
    let acp = comando::do_acp();
    assert!(comando::exigir_desfazer(acp).is_ok());
    let mut sem_retrato = acp;
    sem_retrato.checkpoint.desfazer_devolve_retrato = false;
    assert_eq!(comando::exigir_desfazer(sem_retrato).unwrap_err().capacidade, "rollback_snapshot");
    let despacho = comando::intencao_da_mensagem(
        comando::Despacho::ComecarJa,
        Some(comando::IntencaoEntrega::Automatica),
        Some("run-1"),
        Some("running"),
        true,
        Some(claude.turnos),
        Some("/compact"),
        0,
    );
    assert_eq!(despacho, comando::Despacho::Enfileirar);
    assert!(comando::troca_espera_o_turno(comando::do_grok().turnos));
    assert!(!comando::troca_espera_o_turno(comando::do_codex().turnos));
    assert!(comando::conhecidas("pi").unwrap().turnos.desvia_ativo);
}

#[test]
fn ponto_ignore_tira_da_lista_e_reabre_o_que_o_git_esconde() {
    let dir = std::env::temp_dir().join(format!("rz-ignore-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join(".ignore"), "segredo.txt\n").unwrap();
    std::fs::write(dir.join("segredo.txt"), "x").unwrap();
    std::fs::write(dir.join("sub").join("nota.txt"), "y").unwrap();
    let lista = crate::t3::composer::index_files(&dir);
    assert!(lista.iter().any(|p| p.ends_with("nota.txt")), "{lista:?}");
    assert!(lista.iter().all(|p| !p.ends_with("segredo.txt")), "{lista:?}");
    let _ = std::fs::remove_dir_all(&dir);

    let repo = std::env::temp_dir().join(format!("rz-ignore-git-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let mut cmd = std::process::Command::new("git");
        cmd.args(args).current_dir(&repo).env("GIT_AUTHOR_NAME", "t").env("GIT_COMMITTER_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_EMAIL", "t@t");
        crate::local::hidden(&mut cmd).status().map(|s| s.success()).unwrap_or(false)
    };
    if git(&["init"]) && git(&["config", "user.email", "t@t"]) {
        std::fs::write(repo.join(".gitignore"), "segredo.txt\n").unwrap();
        std::fs::write(repo.join(".ignore"), "!segredo.txt\n").unwrap();
        std::fs::write(repo.join("segredo.txt"), "x").unwrap();
        std::fs::write(repo.join("nota.txt"), "y").unwrap();
        let _ = git(&["add", "nota.txt", ".gitignore", ".ignore"]);
        let _ = git(&["commit", "-m", "base"]);
        let lista = crate::t3::composer::index_files(&repo);
        assert!(lista.iter().any(|p| p == "segredo.txt" || p.ends_with("/segredo.txt")), "o .ignore reabre o que o git esconde: {lista:?}");
        assert!(lista.iter().any(|p| p == "nota.txt" || p.ends_with("/nota.txt")), "{lista:?}");
    }
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn orcamento_do_stream_recusa_depois_de_cheio() {
    let mut o = stream::Orcamento::novo(2, 10);
    o.reter(4).unwrap();
    o.reter(4).unwrap();
    assert!(o.reter(1).is_err());
    assert!(o.reter(1).is_err());
}

#[test]
fn agenda_pula_fim_de_semana() {
    assert_eq!(agenda::dia_da_semana(1970, 1, 1), 4);
    assert_eq!(agenda::dia_da_semana(2026, 7, 3), 5);
    assert_eq!(agenda::dia_da_semana(2026, 7, 6), 1);
    let sexta_10_pdt = agenda::unix_ms(2026, 7, 3, 17, 0);
    let fuso = -7 * 3600;
    let agenda = agenda::Agenda::HoraFixa { hora: 9, minuto: 0, dias: vec![1, 2, 3, 4, 5] };
    assert_eq!(agenda::proxima(&agenda, sexta_10_pdt, fuso), Some(agenda::unix_ms(2026, 7, 6, 16, 0)));
}

#[test]
fn continuacao_bloqueada_e_corrente() {
    assert!(continuacao::continuacao_bloqueada(&continuacao::Bloqueio {
        arquivada: false, apagada: false, resolvida: true, adiada: false, turno: None, pedidos: vec![], segredos: vec![], resolvida_pelo_provedor: false,
    }));
    assert!(continuacao::corrente_estourou(3));
    assert!(continuacao::PROMPT.contains("não continua rodando"));
}

#[test]
fn checkpoint_e_regras_do_ignore() {
    let decidir = |conteudo: &str, caminho: &str, pasta: bool| ignorar::analisar(conteudo).decidir(caminho, pasta);
    assert_eq!(decidir("*keep*\n!*keep*\n", "sub/keep-link.ts", false), Some(ignorar::Decisao::Incluido));
    assert_eq!(decidir("link", "a/b/link", false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("/link", "a/link", false), None);
    assert_eq!(decidir("a/**/b", "a/x/y/b", false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("a/**/b", "a/b", false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("foo/**/bar", "foo/xbar", false), None);
    assert_eq!(decidir("out/**", "out/x/y", false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("link-[0-9]", "link-7", false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("link-[!0-9]", "link-7", false), None);
    assert_eq!(decidir("link-?", "link-ø", false), None);
    assert_eq!(decidir("link-??", "link-ø", false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("\\!bang\n", "!bang", false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("dist/", "dist", false), None);
    assert_eq!(decidir("dist/", "dist", true), Some(ignorar::Decisao::Ignorado));
    let padrao = format!("{}b\n", "a*".repeat(20));
    assert_eq!(decidir(&padrao, &format!("{}c", "a".repeat(200)), false), None);
    assert_eq!(decidir(&padrao.repeat(50), &format!("{}c", "a".repeat(1_000)), false), None);
    assert_eq!(decidir(&padrao, &format!("{}b", "a".repeat(200)), false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir(&"[".repeat(4_000), &"[".repeat(4_000), false), Some(ignorar::Decisao::Ignorado));
    assert_eq!(decidir("[a][", "a[", false), Some(ignorar::Decisao::Ignorado));
    assert!(checkpoint::contem("/proj/wt", "/proj/wt/src"));
    assert!(!checkpoint::contem("/proj/wt", "/proj/outro"));
    let outras = [checkpoint::OutraConversa {
        id: "lado", apagada: false, pasta: Some("/proj/wt"), pastas_de_checkpoint: &[], sessoes_vivas: &[], chat_lateral_ocioso_sem_toque: false,
    }];
    assert!(!checkpoint::restauracao_isolada(Some("/proj/wt"), "/proj/wt", &outras));
    assert!(checkpoint::restauracao_isolada(Some("/proj/wt"), "/proj/wt", &[]));
    assert!(checkpoint::MENSAGEM_PASTA_COMPARTILHADA.contains("worktree isolada"));
}
