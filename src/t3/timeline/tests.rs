//! Testes de `timeline`.

use super::*;

// orchestrationTiming.test.ts: formatDuration
#[test]
fn duracao_igual_ao_formatduration_do_t3code() {
    for (ms, esperado) in [
        (59_000, "59s"),
        (59_500, "1m 0s"),
        (60_000, "1m 0s"),
        (720_000, "12m 0s"),
        (736_000, "12m 16s"),
        (3_600_000, "1h"),
        (3_660_000, "1h 1m 0s"),
        (850, "850ms"),
        (0, "1ms"),
        (4_250, "4.3s"),
        (4_000, "4s"),
    ] {
        assert_eq!(duration_label(ms), esperado, "{ms}");
    }
}

#[test]
fn cronometro_de_trabalho_com_minutos_e_horas_em_dois_digitos() {
    assert_eq!(elapsed_label(0), "0s");
    assert_eq!(elapsed_label(42), "42s");
    assert_eq!(elapsed_label(65), "1m 05s");
    assert_eq!(elapsed_label(3_720), "1h 02m");
}

#[test]
fn tempo_relativo_curto_em_portugues() {
    let agora = 10 * DAY_MS;
    assert_eq!(relative_time(agora, agora - 59_000), "agora");
    assert_eq!(relative_time(agora, agora + 5_000), "agora");
    assert_eq!(relative_time(agora, agora - 5 * MINUTE_MS), "5min");
    assert_eq!(relative_time(agora, agora - 2 * HOUR_MS - 10), "2h");
    assert_eq!(relative_time(agora, agora - 3 * DAY_MS), "3d");
}

#[test]
fn proxima_mudanca_do_tempo_relativo() {
    let entao = 1_000_000;
    assert_eq!(relative_refresh_ms(entao + 10_000, entao), 50_000);
    assert_eq!(relative_refresh_ms(entao + 90 * MINUTE_MS, entao), 30 * MINUTE_MS);
    assert_eq!(relative_refresh_ms(entao + 3 * DAY_MS, entao), DAY_MS);
}

#[test]
fn programa_do_comando_pula_cd_atribuicao_e_caminho() {
    assert_eq!(command_program("cd repo && git status --short").as_deref(), Some("git"));
    assert_eq!(command_program("\"C:\\Program Files\\Git\\cmd\\git.exe\" diff").as_deref(), Some("git"));
    assert_eq!(command_program("& 'C:\\tools\\node.exe' build.js").as_deref(), Some("node"));
    assert_eq!(command_program("$nota = Join-Path (Get-Location) 'nota.txt'").as_deref(), Some("Join-Path"));
    assert_eq!(command_program("Get-Content README.md | Select-Object -First 5").as_deref(), Some("Get-Content"));
    assert_eq!(command_program("FOO=1 BAR=2 npm test").as_deref(), Some("npm"));
    assert_eq!(command_program("[System.IO.File]::WriteAllText('a', 'b')"), None);
    assert_eq!(command_program(""), None);
}

#[test]
fn titulo_curto_de_cada_ferramenta_dos_quatro_provedores() {
    let casos = [
        ("Bash", "cd x && cargo test", false, StepKind::Command, "Rodou cargo"),
        ("Comando", "npm run build", true, StepKind::Command, "Rodando npm"),
        ("shell", "[IO.File]::Exists('a')", false, StepKind::Command, "Rodou comando"),
        ("Read", "C:\\proj\\src\\main.rs", false, StepKind::Read, "Leu main.rs"),
        ("read_file", "nota.txt", true, StepKind::Read, "Lendo nota.txt"),
        ("Write", "C:\\proj\\nota.txt", false, StepKind::Edit, "Criou nota.txt"),
        ("write_file", "nota.txt", false, StepKind::Edit, "Criou nota.txt"),
        ("Edit", "src/a.rs", false, StepKind::Edit, "Editou a.rs"),
        ("apply_patch", "src/a.rs", false, StepKind::Edit, "Editou a.rs"),
        ("Grep", "fn main", false, StepKind::Search, "Buscou fn main"),
        ("glob", "**/*.rs", false, StepKind::Search, "Buscou **/*.rs"),
        ("WebSearch", "preço do dólar", false, StepKind::Web, "Pesquisou na web: preço do dólar"),
        ("Busca na web", "", false, StepKind::Web, "Pesquisou na web"),
        ("WebFetch", "https://exemplo.com/a?b=1", false, StepKind::Web, "Abriu exemplo.com"),
        ("Task", "revisar", false, StepKind::Delegate, "Delegou a um subagente"),
        ("TodoWrite", "", false, StepKind::Plan, "Atualizou as tarefas"),
        ("tool_search", "{}", false, StepKind::Other, "Procurou ferramentas"),
        ("Negado: Write", "nota.txt", false, StepKind::Denied, "Negado: Write"),
        ("rizoma-local/memory_get", "", false, StepKind::Other, "Memory get"),
    ];
    for (nome, detalhe, ativo, tipo, titulo) in casos {
        assert_eq!(step_title(nome, detalhe, ativo), (tipo, titulo.to_string()), "{nome}");
    }
}

fn ev(at: u64, e: Event) -> (u64, Event) {
    (at, e)
}

#[test]
fn turno_so_com_resposta_nao_tem_grupo_de_trabalho() {
    let turno = build_turn(
        1_000,
        &[
            ev(1_100, Event::Started { session_id: "s1".into() }),
            ev(1_200, Event::Text("o".into())),
            ev(1_300, Event::Text("k".into())),
            ev(1_400, Event::Usage { input_tokens: 10, output_tokens: 2, cost_usd: Some(0.01), details: None }),
            ev(1_500, Event::Done { ok: true, summary: "ok".into() }),
        ],
    );
    assert_eq!(turno.answer, "ok");
    assert_eq!(turno.work, None);
    assert_eq!(turno.work_label(9_999), None);
    assert_eq!(turno.session_id.as_deref(), Some("s1"));
    assert_eq!(turno.usage, Usage { input_tokens: 10, output_tokens: 2, cost_usd: Some(0.01) });
    assert_eq!(turno.outcome, Outcome::Done { ok: true, summary: "ok".into() });
}

// a sequência real do Codex criando nota.txt (comentário, comando, arquivo, resposta)
#[test]
fn trabalho_antes_da_resposta_vira_grupo_recolhivel_com_comentarios() {
    let turno = build_turn(
        0,
        &[
            ev(500, Event::Started { session_id: "t".into() }),
            ev(4_000, Event::Text("Vou criar `nota.txt`.".into())),
            ev(5_000, Event::Tool { name: "Comando".into(), detail: "$nota = Join-Path (Get-Location) 'nota.txt'".into(), output: String::new(), truncated: false }),
            ev(6_000, Event::FileChange { path: "C:\\proj\\nota.txt".into() }),
            ev(7_000, Event::Tool { name: "Read".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false }),
            ev(40_000, Event::Text("\n\nfeito".into())),
            ev(42_000, Event::Done { ok: true, summary: "feito".into() }),
        ],
    );
    assert_eq!(turno.answer, "feito");
    let work = turno.work.as_ref().unwrap();
    let titulos: Vec<(StepKind, &str)> = work.steps.iter().map(|s| (s.kind, s.title.as_str())).collect();
    assert_eq!(
        titulos,
        vec![(StepKind::Note, "Vou criar `nota.txt`."), (StepKind::Command, "Rodou Join-Path"), (StepKind::Read, "Leu nota.txt")]
    );
    assert_eq!(work.steps[1].files, vec!["C:\\proj\\nota.txt".to_string()]);
    assert_eq!(turno.files, vec!["C:\\proj\\nota.txt".to_string()]);
    assert_eq!(turno.work_label(99_000).as_deref(), Some("Trabalhou por 42s · 2 passos"));
}

#[test]
fn rotulo_do_grupo_enquanto_trabalha_cancelado_e_com_falha() {
    let base = vec![ev(1_000, Event::Tool { name: "Bash".into(), detail: "cargo build".into(), output: String::new(), truncated: false })];
    let rodando = build_turn(0, &base);
    assert_eq!(rodando.work_label(12_400).as_deref(), Some("Trabalhando há 12s · 1 passo"));
    assert_eq!(rodando.live_step().map(|s| s.title.as_str()), Some("Rodou cargo"));

    let mut cancelado = base.clone();
    cancelado.push(ev(9_000, Event::Done { ok: false, summary: CANCELLED.into() }));
    let cancelado = build_turn(0, &cancelado);
    assert_eq!(cancelado.outcome, Outcome::Cancelled);
    assert_eq!(cancelado.work_label(99_000).as_deref(), Some("Você parou depois de 9s"));
    assert_eq!(cancelado.live_step(), None);

    let mut falhou = base;
    falhou.push(ev(3_000, Event::Error("limite".into())));
    falhou.push(ev(3_000, Event::Done { ok: false, summary: "limite".into() }));
    let falhou = build_turn(0, &falhou);
    assert_eq!(falhou.errors, vec!["limite".to_string()]);
    assert_eq!(falhou.work_label(99_000).as_deref(), Some("Falhou depois de 3s · 1 passo"));
}

#[test]
fn arquivo_alterado_sem_passo_de_edicao_vira_passo_proprio() {
    let turno = build_turn(
        0,
        &[
            ev(1, Event::Text("Editando.".into())),
            ev(2, Event::FileChange { path: "src/a.rs".into() }),
            ev(3, Event::FileChange { path: "src/a.rs".into() }),
        ],
    );
    let work = turno.work.unwrap();
    assert_eq!(work.steps.len(), 2);
    assert_eq!(work.steps[1].title, "Alterou a.rs");
    assert_eq!(turno.files, vec!["src/a.rs".to_string()]);
}

fn entrada(running: bool, last_ok: Option<bool>, completed: Option<u64>, visited: Option<u64>) -> StatusInput {
    StatusInput { running, needs_input: false, last_ok, last_error: None, completed_ms: completed, visited_ms: visited }
}

#[test]
fn estado_da_thread_segue_a_prioridade_do_t3code() {
    let mut pedindo = entrada(true, None, None, None);
    pedindo.needs_input = true;
    assert_eq!(thread_status(&pedindo), ThreadStatus::NeedsAttention);
    assert_eq!(thread_status(&entrada(true, Some(true), None, None)), ThreadStatus::Working);
    assert_eq!(thread_status(&entrada(false, Some(true), Some(20), Some(10))), ThreadStatus::Done);
    assert_eq!(thread_status(&entrada(false, Some(true), Some(20), Some(30))), ThreadStatus::Idle, "já vista");
    assert_eq!(thread_status(&entrada(false, Some(true), Some(20), None)), ThreadStatus::Idle, "sem visita não é não lida");
    assert_eq!(thread_status(&entrada(false, Some(false), Some(20), Some(10))), ThreadStatus::Error);
    assert_eq!(thread_status(&entrada(false, Some(false), Some(20), Some(30))), ThreadStatus::Idle, "falha já vista assenta");
    let mut limite = entrada(false, Some(false), Some(20), Some(30));
    limite.last_error = Some("You've hit your usage limit.".into());
    assert_eq!(thread_status(&limite), ThreadStatus::Limited);
    assert_eq!(ThreadStatus::NeedsAttention.label(), "Precisa de você");
    assert!(ThreadStatus::Working.pulses());
}

#[test]
fn ponto_da_pasta_mostra_o_estado_mais_urgente() {
    use ThreadStatus::*;
    assert_eq!(folder_dot(&[Working, Done, Limited]), Some(FolderDot::Attention));
    assert_eq!(folder_dot(&[Working, Error, Done]), Some(FolderDot::Failed));
    assert_eq!(folder_dot(&[Working, Done]), Some(FolderDot::Unread));
    assert_eq!(folder_dot(&[Idle, Working]), Some(FolderDot::Working));
    assert_eq!(folder_dot(&[Idle]), None);
}

#[test]
fn thread_anterior_e_seguinte_sem_dar_a_volta() {
    let ids = ["a", "b", "c"];
    assert_eq!(adjacent(&ids, None, true), Some("a"));
    assert_eq!(adjacent(&ids, None, false), Some("c"));
    assert_eq!(adjacent(&ids, Some(&"b"), true), Some("c"));
    assert_eq!(adjacent(&ids, Some(&"b"), false), Some("a"));
    assert_eq!(adjacent(&ids, Some(&"c"), true), None);
    assert_eq!(adjacent(&ids, Some(&"a"), false), None);
    assert_eq!(adjacent(&ids, Some(&"x"), true), None);
    assert_eq!(adjacent::<&str>(&[], None, true), None);
}

#[test]
fn threads_agrupadas_por_projeto_pela_atividade_mais_recente() {
    let threads = [("Rizoma", 10), ("Sett", 50), ("Rizoma", 70), ("alfa", 5), ("Beta", 5)];
    let grupos = group_by_project(&threads, |t| t.0, |t| t.1);
    let resumo: Vec<(&str, Vec<usize>)> = grupos.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    assert_eq!(resumo, vec![("Rizoma", vec![2, 0]), ("Sett", vec![1]), ("alfa", vec![3]), ("Beta", vec![4])]);
}

#[test]
fn limite_de_uso_reconhecido_nas_mensagens_dos_provedores() {
    assert!(is_usage_limit("You've hit your usage limit."));
    assert!(is_usage_limit("Billing or credits exhausted: HTTP 403"));
    assert!(!is_usage_limit("Agent not found"));
}
