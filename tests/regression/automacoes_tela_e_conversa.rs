// Tarefas agendadas pela entrada real (egui_kittest), portando os testes de navegador do T3:
// `ScheduledTasksSettings.browser.test.tsx`, `ThreadAutomationsPanel.permissions.browser.test.tsx`,
// `ThreadDetailsCard.browser.test.tsx`, `MessagesTimeline.browser.test.tsx` e `QueuedRunsControl.browser.test.tsx`,
// mais o serviço (`deleteForThread`, `bindThread`, `recordRunOutcome`, data única gasta).
use super::*;
use crate::threads::{Message, Queued};
use egui_kittest::{Harness, kittest::{NodeT, Queryable}};

fn conversa(id: &str, title: &str) -> Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": title, "project": "rizoma",
        "target": {"kind": "cli", "label": "CLI de teste inexistente"}, "cwd": "", "access": "read",
        "messages": [{"role": "user", "text": "pedido", "ok": true}, {"role": "agent", "text": "feito", "ok": true}],
    }))
    .unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-auto-t3-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn app(dir: &std::path::Path, page: Page, setup: impl FnOnce(&mut Desktop)) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    {
        let app = h.state_mut();
        app.agenda.dir_override = Some(dir.to_path_buf());
        app.page = page;
        setup(app);
    }
        // v0.2.1: a lista de tarefas agendadas (editor, ligar, apagar) mora em Configurações › Tarefas agendadas; a aba
        // Bots e automações virou lista + detalhe de rotinas (`rotinas_pagina.rs`). Estes testes seguem a lista até lá.
    if page == Page::Auto {
        let ctx = h.ctx.clone();
        h.state_mut().abrir_tarefas_agendadas(&ctx, None);
    }
    h.run_steps(6);
    h
}

fn tarefa(id: &str, nome: &str, conversa: &str) -> Agendado {
    Agendado { id: id.into(), name: nome.into(), thread: conversa.into(), project: "rizoma".into(), prompt: "revise".into(), hour: 7, enabled: true, last_ms: now_ms(), created_ms: 1, ..Default::default() }
}

fn salvar(dir: &std::path::Path, lista: &[Agendado]) {
    agenda::save(&dir.join(agenda::FILE), lista).unwrap();
}

fn ler(dir: &std::path::Path) -> Vec<Agendado> {
    agenda::load(&dir.join(agenda::FILE))
}

// "only deletes a scheduled task after confirmation, including after cancelling".
#[test]
fn apagar_so_depois_de_confirmar_inclusive_depois_de_cancelar() {
    let dir = temp_dir("apagar");
    salvar(&dir, &[tarefa("a1", "Review issues", "t1")]);
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    h.get_by_label("Ações de Review issues").click();
    h.run_steps(2);
    h.get_by_label("Apagar").click();
    h.run_steps(3);
    h.get_by_label("Apagar «Review issues»?");
    h.get_by_label("Cancelar").click();
    h.run_steps(3);
    assert_eq!(ler(&dir).len(), 1, "cancelar não apaga");
    h.get_by_label("Ações de Review issues").click();
    h.run_steps(2);
    h.get_by_label("Apagar").click();
    h.run_steps(3);
    h.get_by_label("Confirmar").click();
    h.run_steps(3);
    assert!(ler(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// "keeps a new task's draft when the user clicks outside the editor" (Esc fecha).
#[test]
fn editor_guarda_o_rascunho_com_clique_fora_e_fecha_com_esc() {
    let dir = temp_dir("rascunho");
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    h.get_by_label("Nova tarefa").click();
    h.run_steps(3);
    h.get_by_label("Nova rotina"); // v0.2.7: o título da janela agora diz "rotina"; o botão da lista segue "Nova tarefa"
    assert_eq!(h.get_all_by_label("Nova tarefa").count(), 1, "o botão da lista");
    h.state_mut().agenda.form.as_mut().unwrap().item.name = "Meu rascunho".into();
    let fora = egui::pos2(3.0, 3.0);
    h.input_mut().events.push(egui::Event::PointerMoved(fora));
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton { pos: fora, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(1);
    }
    h.run_steps(2);
    assert_eq!(h.state().agenda.form.as_ref().map(|f| f.item.name.as_str()), Some("Meu rascunho"), "o clique fora não perde o rascunho");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().agenda.form.is_none(), "Esc fecha");
    let _ = std::fs::remove_dir_all(&dir);
}

// A tarefa nova do T3: conversa nova a cada execução, no projeto, numa worktree nova do remoto, dias úteis às 09:00.
#[test]
fn nova_tarefa_cria_conversa_nova_no_projeto() {
    let dir = temp_dir("nova");
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    h.get_by_label("Nova tarefa").click();
    h.run_steps(3);
    {
        let form = h.state_mut().agenda.form.as_mut().unwrap();
        form.item.name = "Verificar o Sentry".into();
        form.item.prompt = "Olhe os erros novos".into();
    }
    h.run_steps(8); // a janela do editor acha a altura nos primeiros quadros
    h.get_by_label("Criar rotina").click();
    h.run_steps(3);
    assert!(h.state().agenda.form.is_none(), "{:?}", h.state().agenda.form.as_ref().map(|f| f.error.clone()));
    let salvo = &ler(&dir)[0];
    assert_eq!((salvo.thread.as_str(), salvo.project.as_str(), salvo.modo(), salvo.espaco(), salvo.from_origin), ("", "rizoma", agenda::ModoConversa::NovaConversa, agenda::Espaco::Worktree, true));
    assert_eq!((salvo.freq(), salvo.hour, salvo.minute), (Freq::Semanal(vec![1, 2, 3, 4, 5]), 9, 0));
    assert!(salvo.created_ms > 0 && salvo.last_status == agenda::Estado::Never);
    let _ = std::fs::remove_dir_all(&dir);
}

// "Add a title, prompt, project, and model.": sem projeto, não salva e o editor fica aberto com o aviso (que abre as
// opções avançadas, onde o projeto se escolhe). v0.2.7: o título deixou de ser obrigatório (sai do começo do pedido).
#[test]
fn salvar_sem_projeto_mostra_o_aviso_do_t3() {
    let dir = temp_dir("incompleta");
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    h.get_by_label("Nova tarefa").click();
    h.run_steps(3);
    h.state_mut().agenda.form.as_mut().unwrap().item.prompt = "faça".into();
    h.state_mut().agenda.form.as_mut().unwrap().item.project = "inexistente".into();
    h.run_steps(8);
    h.get_by_label("Criar rotina").click();
    h.run_steps(3);
    assert!(h.state().agenda.form.is_some());
    h.get_by_label_contains("Adicione um título, um prompt, um projeto e um modelo.");
    assert!(ler(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// "offers no model choice for a task bound to a thread, whose runs use the thread's model".
#[test]
fn tarefa_ligada_nao_oferece_escolha_de_modelo() {
    let dir = temp_dir("modelo");
    salvar(&dir, &[tarefa("a1", "Review issues", "t1")]);
    let mut h = app(&dir, Page::Auto, |a| {
        let mut t = conversa("t1", "Conversa");
        t.model = "gpt-5.5".into();
        a.threads.push(t);
    });
    h.get_by_label("Ações de Review issues").click();
    h.run_steps(2);
    h.get_by_label("Editar").click();
    h.run_steps(3);
    h.get_by_label("Editar rotina");
    h.get_by_label("Opções avançadas").click(); // v0.2.7: o modelo mora nas opções avançadas, recolhidas
    h.run_steps(3);
    let nome_do_modelo = crate::ecosystem::pretty("gpt-5.5");
    let travado = h.get_by_label_contains(&nome_do_modelo);
    assert!(travado.accesskit_node().is_disabled(), "o modelo da conversa aparece travado");
    assert_eq!(h.query_all_by_label("Padrão do projeto").count(), 0, "sem seletor de agente");
    let _ = std::fs::remove_dir_all(&dir);
}

// Editar uma tarefa apagada enquanto o editor estava aberto: o editor avisa e não salva (`requireExisting`).
#[test]
fn editor_de_tarefa_apagada_avisa_e_nao_salva() {
    let dir = temp_dir("sumiu");
    salvar(&dir, &[tarefa("a1", "Review issues", "t1")]);
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    h.state_mut().agenda.form = Some(Form::from_item(ler(&dir)[0].clone(), true));
    h.run_steps(2);
    std::thread::sleep(std::time::Duration::from_millis(30));
    salvar(&dir, &[]);
    h.state_mut().agenda.cache = None;
    h.run_steps(3);
    h.get_by_label("Esta tarefa agendada não existe mais.");
    assert!(h.get_by_label("Salvar rotina").accesskit_node().is_disabled());
    let _ = std::fs::remove_dir_all(&dir);
}

// "runs scheduled work only with task permission" e "rejects a retained toggle": aqui, pelos rótulos do painel.
#[test]
fn painel_da_conversa_roda_e_pausa_e_some_sem_tarefas() {
    let dir = temp_dir("painel");
    let mut h = app(&dir, Page::Home, |a| {
        a.threads.push(conversa("t1", "Conversa"));
        a.current = Some("t1".into());
    });
    assert_eq!(h.query_all_by_label("Automações da conversa").count(), 0, "sem tarefas ligadas, a seção some");
    let mut b = tarefa("a1", "Daily review", "t1");
    b.set_interval_ms(60_000);
    salvar(&dir, &[b]);
    h.state_mut().agenda.cache = None;
    h.run_steps(3);
    h.get_by_label("Automações da conversa").click();
    h.run_steps(3);
    h.get_by_label_contains("A cada 1 min");
    h.get_by_label("Executar Daily review agora").click();
    h.run_steps(3);
    let salvo = &ler(&dir)[0];
    assert_eq!(salvo.last_run().map(|r| r.trigger), Some(Gatilho::Manual), "rodou pelo painel");
    assert!(h.state().threads[0].messages.iter().any(|m| m.scheduled_task == "a1"), "a mensagem leva a tarefa");
    // O menu da seção continua aberto depois de "Executar"; reabre se tiver fechado.
    if h.query_by_label("Pausar Daily review").is_none() {
        h.get_by_label("Automações da conversa").click();
    }
    h.run_steps(3);
    h.get_by_label("Pausar Daily review").click();
    h.run_steps(3);
    assert!(!ler(&dir)[0].enabled);
    let _ = std::fs::remove_dir_all(&dir);
}

// "keeps full density when many automations make the content tall": a lista rola por dentro (13,5 rem).
#[test]
fn muitas_automacoes_rolam_dentro_da_secao() {
    let dir = temp_dir("muitas");
    let lista: Vec<Agendado> = (1..=8).map(|i| tarefa(&format!("a{i}"), &format!("Tarefa {i}"), "t1")).collect();
    salvar(&dir, &lista);
    let mut h = app(&dir, Page::Home, |a| {
        a.threads.push(conversa("t1", "Conversa"));
        a.current = Some("t1".into());
    });
    h.get_by_label("Automações da conversa").click();
    h.run_steps(3);
    let topo = h.get_by_label("Gerenciar tarefas agendadas").rect().bottom();
    let primeira = h.get_by_label("Editar Tarefa 1").rect();
    let ultima = h.get_by_label("Editar Tarefa 8").rect();
    assert!(ultima.top() - primeira.top() > conversa::ALTURA_LISTA - 40.0, "o conteúdo passa da altura da lista");
    assert!(primeira.top() - topo < 40.0, "a lista começa logo abaixo do título");
    let _ = std::fs::remove_dir_all(&dir);
}

// "folds an automation prompt into a bubble titled by its task" e o "Open automation" que abre a tarefa.
#[test]
fn mensagem_de_automacao_dobrada_com_o_titulo_da_tarefa() {
    let dir = temp_dir("dobrada");
    salvar(&dir, &[tarefa("a1", "Nightly triage", "t1")]);
    let mut h = app(&dir, Page::Home, |a| {
        let mut t = conversa("t1", "Conversa");
        t.messages.push(Message { role: Role::User, text: "Triage the inbox\n\nLabel every new issue and close duplicates.".into(), scheduled_task: "a1".into(), ok: Some(true), ..Default::default() });
        t.messages.push(Message { role: Role::Agent, text: "ok".into(), ok: Some(true), ..Default::default() });
        a.threads.push(t);
        a.current = Some("t1".into());
    });
    assert_eq!(h.query_all_by_label_contains("Label every new issue").count(), 0, "dobrada");
    assert_eq!(h.query_all_by_label("Automação pedido").count(), 0, "mensagem digitada não dobra");
    h.get_by_label("Automação Nightly triage").click();
    h.run_steps(3);
    h.get_by_label_contains("Label every new issue");
    h.get_by_label("Abrir automação").click();
    h.run_steps(3);
    assert!(h.state().page == Page::Settings);
    assert_eq!(h.state().agenda.form.as_ref().map(|f| (f.editing, f.item.id.as_str())), Some((true, "a1")));
    let _ = std::fs::remove_dir_all(&dir);
}

// Sem a tarefa (apagada), o resumo é a primeira linha do prompt.
#[test]
fn mensagem_de_automacao_sem_tarefa_usa_a_primeira_linha() {
    let dir = temp_dir("semtarefa");
    let mut h = app(&dir, Page::Home, |a| {
        let mut t = conversa("t1", "Conversa");
        t.messages.push(Message { role: Role::User, text: "Triage the inbox\n\nmais".into(), scheduled_task: "sumiu".into(), ok: Some(true), ..Default::default() });
        a.threads.push(t);
        a.current = Some("t1".into());
    });
    h.get_by_label("Automação Triage the inbox");
    let _ = std::fs::remove_dir_all(&dir);
}

// "shows who sent a queued message and folds automation prompts".
#[test]
fn pedido_da_fila_aparece_como_automacao() {
    let mut ui = AgendaUi::default();
    ui.cache = Some((None, vec![tarefa("a1", "PR dispatcher", "t1")]));
    let item = Queued { text: "Despache os PRs\nlongo".into(), scheduled_task: "a1".into(), ..Default::default() };
    assert_eq!(rotulo_da_fila(&ui, &item), "Automação · PR dispatcher");
    let digitado = Queued { text: "Meu pedido\nmais".into(), ..Default::default() };
    assert_eq!(rotulo_da_fila(&ui, &digitado), "Meu pedido");
}

// `deleteForThread`: apagar a conversa apaga só as tarefas ainda ligadas a ela.
#[test]
fn apagar_a_conversa_apaga_as_tarefas_ligadas() {
    let dir = temp_dir("apagaconversa");
    let ligada = tarefa("a1", "Ligada", "t1");
    let mut base_antiga = tarefa("a2", "Conversa nova", "t1");
    base_antiga.new_thread = true;
    let outra = tarefa("a3", "Outra", "t2");
    salvar(&dir, &[ligada, base_antiga, outra]);
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    h.state_mut().automacoes_apagar_da_conversa("t1");
    assert_eq!(ler(&dir).iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["a2", "a3"]);
    let _ = std::fs::remove_dir_all(&dir);
}

// `bindThread`: no modo de uma conversa só, a primeira execução liga a conversa que criou; conversa nova nunca liga.
#[test]
fn primeira_execucao_liga_a_conversa_so_fora_do_modo_conversa_nova() {
    let dir = temp_dir("liga");
    let pasta = temp_dir("liga-pasta");
    let mut continuar = tarefa("a1", "Continuar", "");
    continuar.set_modo(agenda::ModoConversa::Continuar);
    let mut nova = tarefa("a2", "Nova", "");
    nova.set_modo(agenda::ModoConversa::NovaConversa);
    salvar(&dir, &[continuar.clone(), nova.clone()]);
    let mut h = app(&dir, Page::Auto, |a| {
        let mut t = conversa("t1", "Conversa");
        t.cwd = pasta.to_string_lossy().into_owned();
        a.threads.push(t);
    });
    let ctx = h.ctx.clone();
    h.state_mut().fire_automation(&ctx, Disparo { item: continuar, trigger: Gatilho::Manual });
    h.state_mut().fire_automation(&ctx, Disparo { item: nova, trigger: Gatilho::Manual });
    h.run_steps(2);
    let salvos = ler(&dir);
    let criada = &h.state().threads[1];
    assert_eq!((criada.title.as_str(), criada.cwd.as_str(), criada.project.as_str()), ("Continuar", pasta.to_string_lossy().as_ref(), "rizoma"), "a conversa leva o título da tarefa");
    assert_eq!(salvos[0].thread, criada.id, "ligou a primeira conversa");
    assert_eq!(salvos[1].thread, "", "conversa nova não liga");
    assert_eq!(h.state().threads.len(), 3);
    assert!(h.state().threads[2].messages.iter().any(|m| m.role == Role::User && m.scheduled_task == "a2"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&pasta);
}

// `recordRunOutcome` e a data única gasta: o turno aceito que conclui some com a data única; o que falha marca a tarefa.
#[test]
fn desfecho_do_turno_marca_falha_e_gasta_a_data_unica() {
    let dir = temp_dir("desfecho");
    let at = now_ms() - 5_000;
    let mut unica = tarefa("a1", "Uma vez", "t1");
    unica.once_ms = at - 1_000;
    unica.mark_running(at);
    unica.mark_completed(true, "");
    unica.push_run(Execucao { at_ms: at, status: Status::Rodando, thread: "t1".into(), ..Default::default() });
    let mut falha = tarefa("a2", "Falha", "t2");
    falha.mark_running(at);
    falha.mark_completed(true, "");
    falha.push_run(Execucao { at_ms: at, status: Status::Rodando, thread: "t2".into(), ..Default::default() });
    salvar(&dir, &[unica, falha]);
    let mut h = app(&dir, Page::Auto, |a| {
        let mut t1 = conversa("t1", "Um");
        t1.messages.push(Message { role: Role::User, text: "rode".into(), scheduled_task: "a1".into(), ok: Some(true), ..Default::default() });
        t1.messages.push(Message { role: Role::Agent, text: "pronto".into(), ok: Some(true), ..Default::default() });
        let mut t2 = conversa("t2", "Dois");
        t2.messages.push(Message { role: Role::User, text: "rode".into(), scheduled_task: "a2".into(), ok: Some(true), ..Default::default() });
        t2.messages.push(Message { role: Role::Agent, text: "Weekly usage limit reached\ndetalhes".into(), ok: Some(false), ..Default::default() });
        a.threads.push(t1);
        a.threads.push(t2);
    });
    h.run_steps(2);
    let salvos = ler(&dir);
    assert_eq!(salvos.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["a2"], "a data única concluída sumiu");
    assert_eq!((salvos[0].last_status, salvos[0].last_error.as_str()), (agenda::Estado::Failed, "Weekly usage limit reached"));
    assert_eq!(h.state().threads.len(), 2, "a conversa da data única fica");
    let _ = std::fs::remove_dir_all(&dir);
}

// Ajustes > Tarefas agendadas mostra a lista com "Nova tarefa" (a rota `/settings/scheduled-tasks`).
#[test]
fn pagina_de_ajustes_mostra_a_lista() {
    let dir = temp_dir("ajustes");
    salvar(&dir, &[tarefa("a1", "Review issues", "t1")]);
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    let ctx = h.ctx.clone();
    h.state_mut().abrir_tarefas_agendadas(&ctx, None);
    h.run_steps(4);
    assert!(h.state().page == Page::Settings);
    h.get_by_label("Nova tarefa");
    h.get_by_label("Ativar Review issues");
    h.get_by_label("Rodar tarefas agendadas");
    let _ = std::fs::remove_dir_all(&dir);
}

// A seta para cima lembra só o que a pessoa digitou: a mensagem da automação, mais nova, fica de fora.
#[test]
fn seta_para_cima_pula_a_mensagem_da_automacao() {
    let dir = temp_dir("seta");
    let mut h = app(&dir, Page::Home, |a| {
        let mut t = conversa("t1", "Conversa");
        t.messages.push(Message { role: Role::User, text: "pedido da automação".into(), scheduled_task: "a1".into(), ok: Some(true), ..Default::default() });
        t.messages.push(Message { role: Role::Agent, text: "ok".into(), ok: Some(true), ..Default::default() });
        a.threads.push(t);
        a.current = Some("t1".into());
        a.t3.focus_composer = true;
    });
    h.run_steps(2);
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    assert_eq!(h.state().composer, "pedido");
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(2);
    assert_eq!(h.state().composer, "", "depois da mais nova, o compositor esvazia");
    let _ = std::fs::remove_dir_all(&dir);
}

// `moveThreadTasks`: a tarefa ligada segue o projeto da conversa.
#[test]
fn tarefa_ligada_segue_o_projeto_da_conversa() {
    let dir = temp_dir("projeto");
    salvar(&dir, &[tarefa("a1", "Ligada", "t1")]);
    let mut h = app(&dir, Page::Auto, |a| a.threads.push(conversa("t1", "Conversa")));
    h.state_mut().threads[0].project = "outro".into();
    h.state_mut().agenda.project_sync_ms = 0;
    h.run_steps(2);
    assert_eq!(ler(&dir)[0].project, "outro");
    let _ = std::fs::remove_dir_all(&dir);
}

// `HELD_OCCURRENCE_ERROR`: com a ocorrência anterior retida na fila parada, a seguinte pula e a tarefa mostra o motivo.
#[test]
fn ocorrencia_retida_na_fila_parada_mostra_o_motivo() {
    let dir = temp_dir("retida");
    let a = tarefa("a1", "Revisão", "t1");
    salvar(&dir, std::slice::from_ref(&a));
    let mut h = app(&dir, Page::Auto, |app| {
        let mut t = conversa("t1", "Parada");
        t.enqueue(Queued { text: "revise".into(), scheduled_task: "a1".into(), ..Default::default() });
        app.threads.push(t);
    });
    let ctx = h.ctx.clone();
    h.state_mut().fire_automation(&ctx, Disparo { item: ler(&dir)[0].clone(), trigger: Gatilho::Agenda });
    h.run_steps(1);
    let salvo = &ler(&dir)[0];
    assert_eq!(salvo.last_run().unwrap().status, Status::Pulada);
    assert_eq!((salvo.last_status, salvo.last_error.as_str()), (agenda::Estado::Failed, agenda::HELD_ERROR));
    let _ = std::fs::remove_dir_all(&dir);
}

// Sessão nova a cada execução e o modelo atual da conversa (o salvo só vale para conversas novas).
#[test]
fn sessao_nova_marca_a_linha_do_tempo_e_usa_o_modelo_da_conversa() {
    let dir = temp_dir("sessao");
    let mut a = tarefa("a1", "Rotina", "t1");
    a.set_modo(agenda::ModoConversa::SessaoNova);
    a.model = "modelo-salvo".into();
    salvar(&dir, std::slice::from_ref(&a));
    let mut h = app(&dir, Page::Auto, |app| {
        let mut t = conversa("t1", "Conversa");
        t.session = Some("sessao-velha".into());
        t.model = "modelo-da-conversa".into();
        app.threads.push(t);
    });
    let ctx = h.ctx.clone();
    h.state_mut().fire_automation(&ctx, Disparo { item: a, trigger: Gatilho::Manual });
    h.run_steps(1);
    let t = &h.state().threads[0];
    assert_ne!(t.session.as_deref(), Some("sessao-velha"), "começou uma sessão nova");
    assert!(t.messages.iter().any(|m| m.role == Role::Note && m.text == "Sessão nova iniciada pela automação «Rotina»."));
    assert_eq!(t.model, "modelo-da-conversa");
    let _ = std::fs::remove_dir_all(&dir);
}

// "releases interrupted runs on startup": a tarefa presa em "rodando" vira falha ao abrir, contando a execução.
#[test]
fn tarefa_presa_em_rodando_vira_falha_ao_abrir() {
    let dir = temp_dir("presa");
    let mut a = tarefa("a1", "Presa", "t1");
    a.mark_running(now_ms() - 60_000);
    salvar(&dir, &[a]);
    let _h = app(&dir, Page::Auto, |app| app.threads.push(conversa("t1", "Conversa")));
    let salvo = &ler(&dir)[0];
    assert_eq!((salvo.last_status, salvo.last_error.as_str(), salvo.run_count), (agenda::Estado::Failed, agenda::INTERRUPTED_ERROR, 1));
    let _ = std::fs::remove_dir_all(&dir);
}

// "Schedule task is already running.": a tarefa ainda começando não roda de novo.
#[test]
fn executar_agora_recusa_tarefa_ja_rodando() {
    let dir = temp_dir("jarodando");
    let mut a = tarefa("a1", "Começando", "t1");
    a.last_status = agenda::Estado::Running;
    salvar(&dir, std::slice::from_ref(&a));
    let mut h = app(&dir, Page::Auto, |app| app.threads.push(conversa("t1", "Conversa")));
    let ctx = h.ctx.clone();
    h.state_mut().executar_tarefa_agora(&ctx, a);
    h.run_steps(1);
    assert!(ler(&dir)[0].runs.is_empty());
    assert_eq!(h.state().threads[0].messages.len(), 2, "nada foi enviado");
    let _ = std::fs::remove_dir_all(&dir);
}

// "preserves a due run when a save only pads the scheduled hour": editar só o título mantém a próxima execução.
#[test]
fn editar_so_o_titulo_mantem_a_proxima_execucao() {
    let dir = temp_dir("titulo");
    let mut a = tarefa("a1", "Antes", "t1");
    a.last_ms = 12_345;
    salvar(&dir, std::slice::from_ref(&a));
    let mut h = app(&dir, Page::Auto, |app| app.threads.push(conversa("t1", "Conversa")));
    let mut form = Form::from_item(ler(&dir)[0].clone(), true);
    form.item.name = "Depois".into();
    h.state_mut().agenda.form = Some(form);
    h.run_steps(8);
    h.get_by_label("Salvar rotina").click();
    h.run_steps(3);
    let salvo = &ler(&dir)[0];
    assert_eq!((salvo.name.as_str(), salvo.last_ms), ("Depois", 12_345), "a agenda não mudou: a contagem fica");
    // Mudar o horário recomeça a contagem a partir de agora.
    let mut form = Form::from_item(salvo.clone(), true);
    form.time = "08:15".into();
    h.state_mut().agenda.form = Some(form);
    h.run_steps(8);
    h.get_by_label("Salvar rotina").click();
    h.run_steps(3);
    let salvo = &ler(&dir)[0];
    assert!(salvo.last_ms > 12_345 && (salvo.hour, salvo.minute) == (8, 15));
    let _ = std::fs::remove_dir_all(&dir);
}

// `setEnabled` com uma data única passada: recusa e avisa ("Could not update scheduled task").
#[test]
fn ligar_data_unica_passada_recusa_e_avisa() {
    let dir = temp_dir("ligarpassada");
    let mut a = tarefa("a1", "Uma vez", "t1");
    a.once_ms = now_ms() - 3_600_000;
    a.enabled = false;
    salvar(&dir, &[a]);
    let mut h = app(&dir, Page::Auto, |app| app.threads.push(conversa("t1", "Conversa")));
    h.get_by_label("Ativar Uma vez").click();
    h.run_steps(3);
    assert!(!ler(&dir)[0].enabled);
    h.get_by_label_contains("O horário já passou");
    let _ = std::fs::remove_dir_all(&dir);
}

// A linha mostra a conversa ligada pelo título; "Editar" do painel da conversa abre o editor.
#[test]
fn linha_mostra_a_conversa_e_o_painel_abre_o_editor() {
    let dir = temp_dir("link");
    salvar(&dir, &[tarefa("a1", "Revisão", "t1")]);
    let mut h = app(&dir, Page::Auto, |app| app.threads.push(conversa("t1", "Conversa do site")));
    h.get_by_label("Conversa do site");
    h.state_mut().page = Page::Home;
    h.state_mut().current = Some("t1".into());
    h.run_steps(4);
    h.get_by_label("Automações da conversa").click();
    h.run_steps(3);
    h.get_by_label("Editar Revisão").click();
    h.run_steps(3);
    assert_eq!(h.state().agenda.form.as_ref().map(|f| f.item.id.as_str()), Some("a1"));
    h.get_by_label("Editar rotina");
    let _ = std::fs::remove_dir_all(&dir);
}

// "Could not load scheduled tasks" e "Task unavailable".
#[test]
fn arquivo_ilegivel_e_tarefa_indisponivel_avisam() {
    let dir = temp_dir("ilegivel");
    std::fs::write(dir.join(agenda::FILE), "isto não é json").unwrap();
    let mut h = app(&dir, Page::Auto, |app| app.threads.push(conversa("t1", "Conversa")));
    h.get_by_label("Não consegui carregar as tarefas agendadas");
    salvar(&dir, &[]);
    let ctx = h.ctx.clone();
    h.state_mut().abrir_tarefas_agendadas(&ctx, Some("sumiu"));
    h.run_steps(3);
    assert!(h.state().agenda.form.is_none(), "{:?}", h.state().agenda.form.as_ref().map(|f| f.error.clone()));
    h.get_by_label_contains("Tarefa indisponível");
    let _ = std::fs::remove_dir_all(&dir);
}

// `threadDetailsItems`: o item "Automações" é visível por padrão e some quando a pessoa o desliga.
#[test]
fn item_automacoes_dos_detalhes_pode_ser_escondido() {
    let dir = temp_dir("item");
    salvar(&dir, &[tarefa("a1", "Revisão", "t1")]);
    let mut h = app(&dir, Page::Home, |a| {
        a.threads.push(conversa("t1", "Conversa"));
        a.current = Some("t1".into());
    });
    h.get_by_label("Automações da conversa");
    let mut p = h.state_mut().padroes();
    assert!(p.extras.detalhes_automacoes, "visível por padrão");
    p.extras.detalhes_automacoes = false;
    h.state_mut().t3.padroes = Some(p);
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("Automações da conversa").count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
