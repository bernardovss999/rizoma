//! O núcleo local não tinha as decisões do servidor do T3 v0.1.11: a fila entregava sempre o índice 0,
//! não havia teto de modo, transição de sessão, compactação ociosa nem política de comando.

use crate::contratos::comandos::{InteractionMode, RuntimeMode};
use crate::servico::{
    agenda, checkpoint, coalescer, comando, compactacao, continuacao, cursor_modo, dica, diff, erros, escopo, fila, fundo, ignorar, modelo, modos, nota, ociosa, stream, terminal, texto, titulo, transicao,
};
use crate::servico::modelo::{Opcao, Selecao, Valor};

fn sel(instancia: &str, nome: &str, opcoes: Vec<Opcao>) -> Selecao {
    Selecao { instancia: instancia.into(), modelo: nome.into(), opcoes }
}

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
fn teto_recusa_turno_e_deixa_baixar_o_modo() {
    let teto = RuntimeMode::AutoAcceptEdits;
    let eventos = vec![
        modos::EventoPlanejado::RunCriado { id: "t".into() },
        modos::EventoPlanejado::ModoAtualizado { id: "t".into(), modo: RuntimeMode::ApprovalRequired },
    ];
    let modos_atuais = vec![("t".into(), RuntimeMode::FullAccess)];
    let recusa = modos::recusa_do_teto(teto, &eventos, &modos_atuais).unwrap();
    assert_eq!(recusa.recusa, "turno");
    let baixar = vec![modos::EventoPlanejado::ModoAtualizado { id: "t".into(), modo: RuntimeMode::ApprovalRequired }];
    assert!(modos::recusa_do_teto(teto, &baixar, &modos_atuais).is_none());
    assert!(modos::acima_do_teto(RuntimeMode::Auto, Some(teto)));
    assert_eq!(
        modos::passou_do_limite(
            modos::ModosDespacho { execucao: RuntimeMode::FullAccess, interacao: InteractionMode::Plan },
            modos::ModosDespacho { execucao: RuntimeMode::FullAccess, interacao: InteractionMode::Default },
        ),
        Some("interacao")
    );
    assert_eq!(modos::modo_do_provedor(RuntimeMode::FullAccess, Some(&[RuntimeMode::ApprovalRequired])), RuntimeMode::ApprovalRequired);
    assert!(modos::mensagem_do_teto("Sett", teto).contains("Aceitar edições"));
}

#[test]
fn transicao_de_sessao_segue_o_adaptador() {
    let base = transicao::EstadoSessao {
        driver: "codex".into(),
        identidade: transicao::Identidade { driver: "codex".into(), chave: "casa".into() },
        selecao: sel("codex", "gpt", vec![]),
        modo: RuntimeMode::Auto,
        interacao: InteractionMode::Default,
        pasta: "/proj".into(),
    };
    let mut alvo = base.clone();
    assert!(matches!(transicao::decidir(None, &alvo, true, None), transicao::Transicao::CriarComHandoff));
    assert!(matches!(transicao::decidir(Some(&base), &alvo, false, None), transicao::Transicao::Recusar(_)));
    alvo.selecao.modelo = "gpt-novo".into();
    assert!(matches!(
        transicao::decidir(Some(&base), &alvo, true, Some(&transicao::PlanoSelecao::AplicarNoProximoTurno)),
        transicao::Transicao::TrocarModeloNaSessao
    ));
    assert!(matches!(transicao::decidir(Some(&base), &alvo, true, None), transicao::Transicao::Recusar(_)));
    alvo.selecao.modelo = base.selecao.modelo.clone();
    alvo.pasta = "/outra".into();
    assert!(matches!(transicao::decidir(Some(&base), &alvo, true, None), transicao::Transicao::ReiniciarERetomar));
    alvo = base.clone();
    alvo.interacao = InteractionMode::Plan;
    assert!(matches!(transicao::decidir(Some(&base), &alvo, true, None), transicao::Transicao::Reusar));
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
fn compactacao_ociosa_so_na_janela_quente() {
    let mut c = ociosa::ConversaOciosa {
        apagada: false,
        arquivada: false,
        resolvida: false,
        adiada_ate_ms: None,
        linhagem: "root",
        driver: "claudeAgent",
        sessao_ativa: true,
        ultima_concluida: true,
        pedido_compactar: false,
        pedido_pendente: false,
        fusao_pendente: false,
        trabalho_de_fundo: false,
        tokens: 200_000,
        cache_expira_em_ms: Some(1_000_000),
        run_id: "r".into(),
    };
    let janela = ociosa::janela(&c, 1_000_000 - 60_000).unwrap();
    assert_eq!(janela.comeca_em_ms, 1_000_000 - ociosa::ANTECEDENCIA_MS);
    c.tokens = 199_999;
    assert!(ociosa::janela(&c, 1).is_none());
    c.tokens = 200_000;
    c.pedido_compactar = true;
    assert!(ociosa::janela(&c, 1).is_none());
}

#[test]
fn orcamento_do_stream_e_janela_do_terminal() {
    let mut o = stream::Orcamento::novo(2, 10);
    o.reter(4).unwrap();
    o.reter(4).unwrap();
    assert!(o.reter(1).is_err());
    assert!(o.reter(1).is_err());
    assert!(terminal::janela_cheia(&[100, 100, 100, 100, 100, 100, 100, 100]));
    assert!(!terminal::limita_por_byte("subscribeThread"));
    assert!(terminal::limita_por_byte("terminal.attach"));
    assert_eq!(terminal::tamanho_da_saida("abc"), terminal::SOBRECARGA + 3);
}

#[test]
fn segundo_plano_para_com_host_quente_e_limita_alugueis() {
    let ajustes = fundo::Ajustes::default();
    let energia = fundo::Energia { obsoleto: false, suspenso: false, bloqueado: false, bateria: false, economia: false, termico: fundo::Termico::Critical };
    assert!(fundo::host_apertado(&energia, &ajustes));
    let mut lista = Vec::new();
    for i in 0..fundo::MAX_ALUGUEIS_POR_CONEXAO {
        lista.push(fundo::Aluguel {
            sessao: "s".into(), conexao: "c".into(), cliente: format!("k{i}"), visivel: true, focado: true, interagiu: false,
            economia: false, atualizado_em_ms: i as i64, expira_em_ms: 100, escopos: vec![fundo::Escopo::Conversa { id: "t".into() }],
        });
    }
    fundo::incluir_aluguel(&mut lista, fundo::Aluguel {
        sessao: "s".into(), conexao: "c".into(), cliente: "novo".into(), visivel: true, focado: true, interagiu: false,
        economia: false, atualizado_em_ms: 50, expira_em_ms: 100, escopos: vec![],
    }, 10);
    assert_eq!(lista.len(), fundo::MAX_ALUGUEIS_POR_CONEXAO);
    assert!(lista.iter().all(|a| a.cliente != "k0"));
}

#[test]
fn agenda_pula_fim_de_semana_e_compara_horario() {
    assert_eq!(agenda::dia_da_semana(1970, 1, 1), 4);
    assert_eq!(agenda::dia_da_semana(2026, 7, 3), 5);
    assert_eq!(agenda::dia_da_semana(2026, 7, 6), 1);
    let sexta_10_pdt = agenda::unix_ms(2026, 7, 3, 17, 0);
    let fuso = -7 * 3600;
    let agenda = agenda::Agenda::HoraFixa { hora: 9, minuto: 0, dias: vec![1, 2, 3, 4, 5] };
    assert_eq!(agenda::proxima(&agenda, sexta_10_pdt, fuso), Some(agenda::unix_ms(2026, 7, 6, 16, 0)));
    let cedo = agenda::Agenda::Intervalo { cada_ms: 1_000 };
    assert_eq!(agenda::proxima(&cedo, 0, 0), Some(agenda::INTERVALO_MINIMO_MS));
    assert!(agenda::proxima(&agenda::Agenda::Webhook, 0, 0).is_none());
    assert!(agenda::mesma(
        &agenda::Agenda::UmaVez { em_ms: agenda::analisar_instante("2026-11-01T03:00:00-05:00").unwrap() },
        &agenda::Agenda::UmaVez { em_ms: agenda::analisar_instante("2026-11-01T08:00:00.000Z").unwrap() },
    ));
    assert!(agenda::mesma(
        &agenda::Agenda::HoraFixa { hora: 9, minuto: 0, dias: vec![5, 1] },
        &agenda::Agenda::HoraFixa { hora: 9, minuto: 0, dias: vec![1, 5, 5] },
    ));
    assert!(agenda::hora_fixa_perdida(&agenda, 0, 11 * 60_000));
    let mut dica = dica::Dica::default();
    let v = dica.versao();
    dica.registrar(v, 5_000, 0);
    assert!(dica.ociosa(1_000));
    dica.invalidar();
    assert!(!dica.ociosa(1_000));
}

#[test]
fn modelo_troca_esforco_e_cursor_no_windows() {
    let mut a = sel("codex", "gpt", vec![Opcao { id: "fastMode".into(), valor: Valor::Bool(false) }]);
    let b = sel("codex", "gpt", vec![]);
    assert!(modelo::rascunho_igual_a_thread(&a, &b));
    a.opcoes[0].valor = Valor::Bool(true);
    assert_eq!(modelo::nivel_de_servico_codex(Some(&a)).as_deref(), Some("fast"));
    assert_eq!(modelo::tipo_de_comando("codex", &sel("claude", "opus", vec![])), "provider.switch");
    let destino = sel("codex", "gpt", vec![Opcao { id: "effort".into(), valor: Valor::Texto("high".into()) }]);
    let origem = sel("codex", "gpt", vec![Opcao { id: "effort".into(), valor: Valor::Texto("low".into()) }]);
    let runs = [modelo::RunModelo { ordem: 1, status: "completed", mensagem_id: "m", handoff_id: None, terminou_em_ms: Some(10), selecao: &origem }];
    let itens = [modelo::ItemUsuario { mensagem_id: "m", intencao: None, status: "done", texto: "oi" }];
    assert!(modelo::troca_desde(&runs, &itens, &destino, None).is_some());
    let oculta = [modelo::ItemUsuario { mensagem_id: "m", intencao: Some("queued_turn"), status: "pending", texto: "oi" }];
    assert!(modelo::troca_desde(&runs, &oculta, &destino, None).is_none());
    let win = cursor_modo::politica(RuntimeMode::ApprovalRequired, true, None, None);
    assert!(win.auto_revisao && !win.sandbox);
    let pleno = cursor_modo::politica(RuntimeMode::FullAccess, false, None, None);
    assert!(!pleno.auto_revisao && !pleno.sandbox);
}

#[test]
fn textos_de_servico_e_rotulos() {
    assert_eq!(titulo::placeholder("Pai", 1), "Pai thread 2");
    assert!(titulo::eh_placeholder("Pai thread 2"));
    assert!(!titulo::eh_placeholder("Pai thread"));
    let pergunta = compactacao::pergunta(90, 200_000);
    assert!(compactacao::eh_pergunta(&pergunta));
    assert_eq!(compactacao::idade_compactada(&[], &[(pergunta.clone(), vec![compactacao::COMPACTAR.into()])]).as_deref(), Some("1h 30m"));
    assert!(continuacao::continuacao_bloqueada(&continuacao::Bloqueio {
        arquivada: false, apagada: false, resolvida: true, adiada: false, turno: None, pedidos: vec![], segredos: vec![], resolvida_pelo_provedor: false,
    }));
    assert!(continuacao::corrente_estourou(3));
    assert!(continuacao::PROMPT.contains("não continua rodando"));
    assert_eq!(texto::commits_convencionais().tipo, "conventional_commits");
    assert!(!texto::convencoes_do_repositorio().commit.is_empty());
    let causa = serde_json::json!({
        "message": "Failed to dispatch orchestration V2 command",
        "cause": { "_tag": "CommandPolicyCapabilityUnsupportedError", "capability": "native_fork", "providerInstanceId": "cursor" }
    });
    assert!(erros::mensagem_para_a_pessoa(&causa).unwrap().contains("Cursor"));
    assert!(erros::mensagem_de_banco(5).unwrap().contains("ocupado"));
    let trabalho = nota::de_subagente(Some("busca"), "pedido", "id", Some("abc"), true);
    assert!(trabalho.rotulo.contains("SendMessage"));
    let c = coalescer::Coalescedor::novo(50);
    let mut c = c;
    c.acrescentar(0, "t", "i", "ol");
    c.acrescentar(10, "t", "i", "á");
    assert!(c.esvaziar_vencidos(10).is_empty());
    assert_eq!(c.esvaziar_vencidos(50)[0].texto, "olá");
}

#[test]
fn diff_checkpoint_escopo_e_ignore() {
    let arquivos = diff::do_numstat("1\t2\tb.rs\0-\t-\t\0antes\0a.rs\0");
    assert_eq!(arquivos[0].caminho, "a.rs");
    assert_eq!(arquivos[0].caminho_anterior.as_deref(), Some("antes"));
    assert_eq!(arquivos[1].linhas_a_mais, 1);
    let limites = escopo::limites_de_memoria(16 * 1024 * 1024 * 1024, false);
    assert!(limites.alto.is_none());
    assert_eq!(limites.maximo, 12 * 1024 * 1024 * 1024);
    assert_eq!(
        escopo::classificar(&escopo::EstadoEscopo { carregado: true, ativo: "active", resultado: "oom-kill", mortes_oom: 0, populado: Some(true) }),
        escopo::ClasseEscopo::MortoPorMemoria
    );
    assert!(escopo::nome_da_fatia("C:/dados").starts_with("app-rizoma-agents-"));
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
