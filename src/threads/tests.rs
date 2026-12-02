//! Testes de `threads`.

use super::*;

// Pedido do Bernardo (v0.1.4): as conversas gravadas com o `"mcp": false` do padrão antigo carregam os MCP.
#[test]
fn conversa_antiga_sem_escolha_passa_a_carregar_os_mcp() {
    let mut nova = thread("t1", "rizoma", "2026-11-20 07:00:00");
    nova.mcp = false;
    let mut json = serde_json::to_value(&nova).unwrap();
    assert_eq!(json["mcp_usuario"], false, "a escolha nova é gravada");
    let lida: Thread = serde_json::from_value(json.clone()).unwrap();
    assert!(!lida.mcp, "quem desligou depois da v0.1.4 continua desligado");
    let obj = json.as_object_mut().unwrap();
    obj.remove("mcp_usuario");
    obj.insert("mcp".into(), serde_json::Value::Bool(false));
    let antiga: Thread = serde_json::from_value(json).unwrap();
    assert!(antiga.mcp, "o false da versão antiga era o padrão, não uma escolha");
}

// Worktree compartilhada não restaura arquivos (CheckpointRestoreSafety do T3).
#[test]
fn worktree_compartilhada_nao_restaura_arquivos() {
    let mut dona = thread("a", "p", "2026-11-22 10:00:00");
    dona.cwd = "/proj/wt".into();
    dona.worktree_from = "/proj".into();
    let mut vizinha = thread("b", "p", "2026-11-22 10:00:00");
    vizinha.cwd = "/proj/wt/src".into();
    let sozinha = [dona.clone()];
    assert!(dona.pode_restaurar_arquivos(&sozinha).is_ok());
    let juntas = [dona.clone(), vizinha];
    assert!(dona.pode_restaurar_arquivos(&juntas).is_err());
    dona.worktree_from.clear();
    assert!(dona.pode_restaurar_arquivos(&juntas).is_ok());
}

fn thread(id: &str, project: &str, updated: &str) -> Thread {
    Thread {
        id: id.into(),
        title: id.into(),
        project: project.into(),
        target: Target::Cli { label: "Claude Code".into() },
        cwd: String::new(),
        edit: false,
        access: String::new(),
        mode: String::new(),
        session: None,
        created: updated.into(),
        updated: updated.into(),
        messages: Vec::new(),
        adds: 0,
        dels: 0,
        effort: String::new(),
        plan: false,
        model: String::new(),
        account: String::new(),
        notice_next: String::new(),
        queue: Vec::new(),
        verify_command: Vec::new(),
        worktree_from: String::new(),
        mcp: false,
        titled: false,
        watch_pr: String::new(),
        watch_fix: false,
        watch_seen: Vec::new(),
        pinned: false,
        archived: false,
        settled: false,
        snoozed_until: 0,
        marked_unread: false,
        forked_from: String::new(),
        group: String::new(),
        participants: Vec::new(),
        sessions: Default::default(),
        import_metadata: None,
    }
}

#[test]
fn thread_antiga_sem_acesso_continua_valendo() {
    let raw = r#"{"id":"t","title":"t","target":{"kind":"cli","label":"Claude Code"},"edit":true,"plan":true}"#;
    let thread: Thread = serde_json::from_str(raw).unwrap();
    assert_eq!(thread.access_kind(), "edit");
    assert_eq!(thread.work_mode(), "plan");
    let raw = r#"{"id":"t","title":"t","target":{"kind":"agent","id":"a","name":"Revisor","cli":"Codex CLI"},"access":"full","mode":"create"}"#;
    let thread: Thread = serde_json::from_str(raw).unwrap();
    assert_eq!(thread.access_kind(), "full");
    assert_eq!(thread.work_mode(), "create");
    assert_eq!(thread.target.label(), "Revisor");
}

#[test]
fn autocorrecao_so_uma_vez_e_so_quando_a_verificacao_reprovou() {
    let reprovado = crate::verify::Result { diff_ok: Some(true), tests_ok: Some(false), detail: "AssertionError: aceitou '+1,00'".into(), words_ok: None };
    let mut t = thread("t", "p", "2026-11-18 10:00:00");
    t.messages.push(Message { role: Role::Agent, ok: Some(false), verification: Some(reprovado.clone()), ..Default::default() });
    assert_eq!(autofix_due(&t).as_deref(), Some("AssertionError: aceitou '+1,00'"));
    t.messages.last_mut().unwrap().auto_fix = true;
    assert_eq!(autofix_due(&t), None, "a correção que também reprovou não pede outra");
    t.messages.last_mut().unwrap().auto_fix = false;
    t.messages.last_mut().unwrap().verification = None;
    assert_eq!(autofix_due(&t), None, "falha sem verificação (erro, cancelamento) não vira correção");
    t.messages.last_mut().unwrap().verification = Some(reprovado);
    t.target = Target::Bot { id: "b".into(), name: "Bot".into() };
    assert_eq!(autofix_due(&t), None, "threads antigas de bot não têm verificação");
    let prompt = crate::sessions::autofix_prompt(&"x".repeat(9000));
    assert!(prompt.contains("reprovou") && prompt.chars().count() < 4500, "motivo cortado");
}

#[test]
fn titulo_vem_da_primeira_linha_com_texto() {
    assert_eq!(title_from("\n\n  # Revise o README  \nresto"), "Revise o README");
    assert_eq!(title_from(""), "Nova thread");
    let long = "a".repeat(80);
    assert_eq!(title_from(&long).chars().count(), 60);
    assert!(title_from(&long).ends_with('…'));
}

#[test]
fn prompt_leva_a_nota_com_fonte_e_projeto() {
    assert_eq!(prompt("  oi  ", None, "rizoma"), "oi");
    let context = Context {
        title: "Decisões".into(),
        source: "Rizoma / 03-projetos/rizoma/decisoes.md, linhas 1–9".into(),
        text: "O piloto testa a retomada.".into(),
    };
    let text = prompt("Proponha o próximo passo.", Some(&context), "rizoma");
    assert!(text.starts_with("Proponha o próximo passo.\n\nContexto: Decisões\n"));
    assert!(text.contains("Fonte: Rizoma / 03-projetos/rizoma/decisoes.md"));
    assert!(text.contains("Projeto no AI Memory: rizoma"));
    assert!(text.ends_with("O piloto testa a retomada."));
    let big = Context { text: "é".repeat(8000), ..context };
    assert!(prompt("x", Some(&big), "p").contains("[Trecho limitado"));
}

#[test]
fn varios_contextos_e_mencoes_vao_no_envelope() {
    let a = Context { title: "Decisões".into(), source: "Rizoma / decisoes.md".into(), text: "Usar Rust.".into() };
    let b = Context { title: "README".into(), source: "C:/proj/README.md".into(), text: "x".repeat(9000) };
    let text = prompt_with("Revise.", &[a.clone(), b], &["src/main.rs".into()], "rizoma");
    assert!(text.starts_with("Revise.

Arquivos mencionados"));
    assert!(text.contains("- src/main.rs"));
    assert!(text.contains("<nota titulo=\"Decisões\" fonte=\"Rizoma / decisoes.md\">
Usar Rust.
</nota>"));
    assert!(text.contains("[Trecho limitado"), "a nota grande é cortada");
    assert!(text.ends_with("</contexto>"));
    assert_eq!(prompt_with("Só.", &[a.clone()], &[], "p"), prompt("Só.", Some(&a), "p"), "um contexto só continua no formato antigo");
    assert_eq!(prompt_with(" oi ", &[], &[], "p"), "oi");
}

#[test]
fn thread_antiga_sem_os_campos_novos_continua_abrindo() {
    let raw = r#"{"id":"t","title":"t","target":{"kind":"cli","label":"Claude Code"},"messages":[{"role":"agent","text":"ok","ok":true}]}"#;
    let thread: Thread = serde_json::from_str(raw).unwrap();
    assert_eq!(thread.account, "");
    assert_eq!(thread.messages[0].context_used, 0);
    assert!(thread.messages[0].todos.is_empty() && thread.messages[0].checkpoint.is_empty());
}

// Regressão v0.0.7: a mensagem na fila de uma thread fechada saía com o modelo e o acesso da thread aberta.
#[test]
fn fila_de_outra_thread_usa_as_configuracoes_dela() {
    let mut fechada = thread("a", "p", "x");
    fechada.access = "read".into();
    fechada.mode = "plan".into();
    fechada.model = "gpt-6.1-sol".into();
    let tela = TurnSettings { access: "full".into(), mode: "create".into(), effort: "max".into(), model: "claude-sonnet-5-5".into() };
    let s = turn_settings(false, tela.clone(), &fechada);
    assert_eq!(s, TurnSettings { access: "read".into(), mode: "plan".into(), effort: String::new(), model: "gpt-6.1-sol".into() });
    assert_eq!(turn_settings(true, tela.clone(), &fechada), tela, "a thread aberta usa o que está na tela");
    let mut t = thread("b", "p", "x");
    tela.apply(&mut t);
    assert!(t.edit && !t.plan && t.access_kind() == "full" && t.work_mode() == "create" && t.model == "claude-sonnet-5-5");
}

#[test]
fn agrupa_por_projeto_do_mais_recente() {
    let threads = vec![
        thread("a", "rizoma", "2026-11-17 10:00:00"),
        thread("b", "sett", "2026-11-18 09:00:00"),
        thread("c", "rizoma", "2026-11-18 08:00:00"),
    ];
    let groups = by_project(&threads);
    assert_eq!(groups, vec![("sett".into(), vec![1]), ("rizoma".into(), vec![2, 0])]);
}

#[test]
fn fixadas_sobem_no_projeto_e_arquivadas_saem_da_lista() {
    let mut threads = vec![thread("a", "p", "2026-11-18 09:00:00"), thread("b", "p", "2026-11-18 10:00:00"), thread("c", "p", "2026-11-18 11:00:00"), thread("d", "q", "2026-11-18 12:00:00")];
    threads[0].pinned = true;
    threads[2].archived = true;
    let groups = by_project(&threads);
    assert_eq!(groups, vec![("q".into(), vec![3]), ("p".into(), vec![0, 1])], "fixada primeiro; arquivada fora; o projeto mais recente continua primeiro");
    assert_eq!(archived_list(&threads), vec![2]);
    let raw = serde_json::to_string(&threads[1]).unwrap();
    assert!(!raw.contains("pinned") && !raw.contains("archived") && !raw.contains("forked_from"), "campos novos não pesam no arquivo");
    let velha: Thread = serde_json::from_str(r#"{"id":"t","title":"t","target":{"kind":"cli","label":"Claude Code"}}"#).unwrap();
    assert!(!velha.pinned && !velha.archived && velha.forked_from.is_empty());
}

#[test]
fn bifurcar_leva_o_historico_ate_a_mensagem_sem_a_sessao_do_original() {
    let mut t = thread("orig", "p", "2026-11-18 09:00:00");
    t.session = Some("sessao-1".into());
    t.pinned = true;
    t.watch_pr = "https://github.com/x/y/pull/1".into();
    t.queue.push(Queued { text: "depois".into(), ..Default::default() });
    for (role, text) in [(Role::User, "Faça o menu"), (Role::Agent, "Menu feito"), (Role::User, "Agora o rodapé"), (Role::Agent, "Rodapé feito")] {
        t.messages.push(Message { role, text: text.into(), ok: Some(true), ..Default::default() });
    }
    let fork = t.fork_at(1, "novo".into(), "2026-11-19 09:30:00").unwrap();
    assert_eq!(fork.id, "novo");
    assert_eq!(fork.forked_from, "orig");
    assert_eq!(fork.title, "orig (bifurcada)");
    assert_eq!(fork.messages.len(), 3, "duas mensagens e a nota");
    assert_eq!(fork.messages[1].text, "Menu feito");
    assert_eq!(fork.messages[2].role, Role::Note);
    assert!(fork.session.is_none() && fork.queue.is_empty() && fork.watch_pr.is_empty() && !fork.pinned);
    assert!(fork.notice_next.contains("Faça o menu") && fork.notice_next.contains("Menu feito") && !fork.notice_next.contains("rodapé"));
    assert_eq!(t.messages.len(), 4, "o original não muda");
    assert_eq!(t.session.as_deref(), Some("sessao-1"));
    assert_eq!(fork.fork_at(0, "n2".into(), "x").unwrap().title, "orig (bifurcada)", "não empilha o sufixo");
    assert!(t.fork_at(9, "x".into(), "x").is_none());
    t.messages.push(Message { role: Role::Agent, ok: None, ..Default::default() });
    assert!(t.fork_at(4, "x".into(), "x").is_none(), "turno em andamento não bifurca");
}

#[test]
fn estado_da_thread_pela_ultima_mensagem() {
    let mut t = thread("a", "p", "x");
    assert!(!t.running());
    t.messages.push(Message { role: Role::User, text: "oi".into(), ok: Some(true), ..Default::default() });
    t.messages.push(Message { role: Role::Agent, ok: None, ..Default::default() });
    assert!(t.running());
    t.messages.last_mut().unwrap().ok = Some(false);
    assert!(!t.running() && t.failed());
}

#[test]
fn threads_sao_gravadas_e_lidas_de_volta() {
    let dir = std::env::temp_dir().join(format!("rizoma-threads-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("harness-threads.json");
    assert!(load(&file).is_empty(), "sem arquivo, lista vazia");
    let mut t = thread("a", "rizoma", "2026-11-18 09:00:00");
    t.target = Target::Bot { id: "agent-1".into(), name: "Sett".into() };
    t.session = Some("sessao-1".into());
    t.messages.push(Message { role: Role::Agent, text: "pronto".into(), diff: "+linha".into(), ok: Some(true), ..Default::default() });
    save(&file, &[t.clone()]).unwrap();
    assert_eq!(load(&file), vec![t]);
    assert!(!file.with_extension("tmp").exists());
    fs::write(&file, "{quebrado").unwrap();
    assert!(load(&file).is_empty(), "arquivo corrompido não derruba o app");
    let _ = fs::remove_dir_all(&dir);
}
