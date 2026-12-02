//! O envio de um pedido: fila, direcionamento, despacho para o CLI ou bot e lançamento do turno.

use super::*;

impl Desktop {
    /// Envia o compositor: para a thread aberta ou para uma thread nova. `/comando` roda aqui; com a thread
    /// trabalhando, a mensagem vai para a fila (como o `queue` do t3code) e sai quando o turno terminar.
    pub(in crate::desktop) fn send(&mut self, ctx: &egui::Context) {
        let request = self.composer.trim().to_owned();
        if request.is_empty() && self.contexts.is_empty() && self.ag.images.is_empty() && self.comp.arquivos.is_empty() {
            return;
        }
        if request.chars().count() > crate::t3::rascunho::MAX_MESSAGE_CHARS {
            self.notice(format!("O pedido passa de {} caracteres. Encurte ou divida em mensagens.", crate::t3::rascunho::MAX_MESSAGE_CHARS), true);
            return;
        }
        if let Some((name, arg)) = crate::t3::composer::parse_command(&request)
            && self.run_command(ctx, &name, &arg)
        {
            self.composer.clear();
            return;
        }
        self.compositor_fundir();
        let request = if request.is_empty() { "Leia o contexto anexado.".to_owned() } else { request };
        let index = match self.current.clone().and_then(|id| self.thread_index(&id)) {
            Some(index) => index,
            None => {
                let Some(target) = self.target.clone() else {
                    self.notice("Escolha para quem vai o pedido.", true);
                    return;
                };
                // T3 #41070 (`readPendingWorkspaceDefault`): o envio espera o modo do `t3.json` ainda em leitura.
                if self.cb.bg.t3_json.aguardando(&self.cwd, self.t3.new_worktree) {
                    self.cb.bg.t3_json.enviar_ao_concluir = true;
                    self.notice("Lendo o t3.json do projeto…", false);
                    return;
                }
                let stamp = crate::local::now_stamp();
                let usa_worktree = self.t3.new_worktree && self.oferece_worktree() && !matches!(target, Target::Bot { .. });
                // Só a worktree criada para a pasta aberta agora vale; a de outro projeto espera lá.
                let origem = self.cwd.clone();
                let ready = if usa_worktree { self.cb.bg.wt_ready.take_if(|pronta| pronta.origem == origem) } else { None };
                let id = match &ready {
                    Some(pronta) => pronta.id.clone(),
                    None => format!("t{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id()),
                };
                let mode = self.work_mode();
                let mut cwd = self.cwd_da_thread_nova(&request, &id);
                let mut worktree_from = String::new();
                if usa_worktree {
                    match ready {
                        Some(pronta) => {
                            worktree_from = cwd;
                            cwd = pronta.pasta;
                            self.t3.new_worktree = false;
                        }
                        None => {
                            // O git da pasta (pode estar no Drive) roda em segundo plano; ao terminar, o envio recomeça.
                            if self.cb.bg.wt_busy {
                                self.notice("Criando a worktree… aguarde.", false);
                                return;
                            }
                            self.cb.bg.wt_busy = true;
                            self.notice("Criando a worktree…", false);
                            let wake = ctx.clone();
                            self.background(ctx, move || crate::worktree::create(std::path::Path::new(&cwd), &id).map(|p| super::segundo_plano::WorktreePronta { id, pasta: p.to_string_lossy().into_owned(), origem }), move |d, result| {
                                d.cb.bg.wt_busy = false;
                                match result {
                                    Ok(pronta) => {
                                        let mesma_tela = d.current.is_none() && d.cwd == pronta.origem;
                                        d.cb.bg.wt_ready = Some(pronta);
                                        if mesma_tela {
                                            d.send(&wake);
                                        } else {
                                            d.notice("A worktree ficou pronta. Volte àquele projeto e envie.", false);
                                        }
                                    }
                                    Err(error) => d.notice(error, true),
                                }
                            });
                            return;
                        }
                    }
                }
                let participantes = std::mem::take(&mut self.t3.varias_novas);
                if !participantes.is_empty() {
                    self.t3.varias.clear(); // a escolha vale só para este pedido
                }
                self.threads.push(Thread {
                    id: id.clone(),
                    title: threads::title_from(&request),
                    project: self.projeto_da_thread_nova(),
                    target,
                    cwd,
                    worktree_from,
                    verify_command: std::mem::take(&mut self.t3.new_verify_command),
                    edit: self.access != "read",
                    access: self.access.clone(),
                    mode: mode.clone(),
                    session: None,
                    created: stamp.clone(),
                    updated: stamp,
                    messages: Vec::new(),
                    adds: 0,
                    dels: 0,
                    effort: self.t3.effort.clone(),
                    plan: mode == "plan",
                    model: self.t3.model.clone(),
                    account: String::new(),
                    notice_next: String::new(),
                    queue: Vec::new(),
                    mcp: self.t3.mcp,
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
                    participants: participantes,
                    sessions: Default::default(),
                    import_metadata: None,
                });
                self.current = Some(id);
                let index = self.threads.len() - 1;
                self.request_title(ctx, index, &request);
                index
            }
        };
        let contexts = std::mem::take(&mut self.contexts);
        let images = std::mem::take(&mut self.ag.images);
        self.composer.clear();
        let running = self.threads[index].running() || self.runs.contains_key(&self.threads[index].id);
        if !running && self.threads[index].queue.is_empty() {
            self.escolher_ia_da_mensagem(index, &request);
        }
        if running || !self.threads[index].queue.is_empty() {
            self.threads[index].enqueue(threads::Queued { text: request, contexts, images, ..Default::default() });
            self.save_threads();
            let message = if running { "Na fila: sai quando o turno atual terminar." } else { "Na fila. Use Retomar fila para enviar." };
            self.notice(message, false);
            return;
        }
        self.dispatch_turn(ctx, index, request, contexts, images);
    }

    /// Se o que está no compositor pode direcionar o turno da thread `index` agora: só texto, com o provedor aceitando
    /// e sem outra orientação esperando resposta. O resto vai para a fila.
    pub(in crate::desktop) fn pode_orientar(&self, index: usize) -> bool {
        let thread = &self.threads[index];
        self.runs.get(&thread.id).and_then(|run| run.session.as_ref()).is_some_and(|s| s.can_steer())
            && !self.composer.trim().is_empty()
            && self.contexts.is_empty()
            && self.ag.images.is_empty()
            && self.comp.arquivos.is_empty()
            && !crate::t3::paridade_b::comando_barra::e_comando_de_barra(&self.composer, false) // T3 #40316
            && thread.messages.last().is_some_and(|m| m.pending_orientation.is_none())
    }

    pub(in crate::desktop) fn steer_turn(&mut self, index: usize) {
        if self.runs.get(&self.threads[index].id).is_none_or(|run| run.session.is_none()) {
            return;
        }
        match self.orientar_turno(index, self.composer.trim().to_owned()) {
            Ok(()) => {
                self.composer.clear();
                self.save_threads();
                self.t3.focus_composer = true;
            }
            Err(error) => self.notice(error, true),
        }
    }

    /// Manda `text` como orientação do turno em andamento e a deixa pendente até o provedor confirmar.
    pub(in crate::desktop) fn orientar_turno(&mut self, index: usize, text: String) -> std::result::Result<(), String> {
        let session = self.runs.get(&self.threads[index].id).and_then(|run| run.session.as_ref()).ok_or("Este turno não aceita orientação agora.")?;
        session.steer(&text)?;
        if let Some(message) = self.threads[index].messages.last_mut() {
            message.pending_orientation = Some(text);
        }
        Ok(())
    }

    /// Manda um pedido para a thread `index`: grava a mensagem, tira o ponto de restauração (com edição e git) e
    /// começa a sessão do CLI.
    pub(in crate::desktop) fn dispatch_turn(&mut self, ctx: &egui::Context, index: usize, request: String, contexts: Vec<Context>, images: Vec<String>) {
        self.dispatch_turn_de(ctx, index, request, contexts, images, false);
    }

    /// `passagem`: o Rizoma entrega a resposta de uma IA à próxima no chat de várias IAs. `request` já é o texto final
    /// para o provedor e não entra na conversa como fala da pessoa.
    pub(in crate::desktop) fn dispatch_turn_de(&mut self, ctx: &egui::Context, index: usize, request: String, contexts: Vec<Context>, images: Vec<String>, passagem: bool) {
        let multi = self.threads[index].participants.len() >= 2;
        let mut prompt = if passagem {
            request.clone()
        } else {
            let mentions = crate::t3::composer::mentions(&request);
            let pedido = crate::t3::selecao::expandir_para_provedor(&request);
            threads::prompt_with(&pedido, &contexts, &mentions, &self.threads[index].project)
        };
        if multi && !passagem {
            // Um pedido da pessoa abre uma cadeia nova (limite de passagens renovado).
            self.t3.cadeias.insert(self.threads[index].id.clone(), crate::t3::varias_ias::Cadeia::nova(prompt.clone(), images.clone()));
            if self.threads[index].session.is_none() {
                let eu = self.threads[index].target.label().to_owned();
                prompt = format!("{}\n\n{prompt}", crate::t3::varias_ias::cabecalho(&self.threads[index].participants, &eu));
            }
        }
        let notice = std::mem::take(&mut self.threads[index].notice_next);
        if !notice.is_empty() {
            prompt = format!("{notice}\n\n{prompt}");
        }
        let stamp = crate::local::now_stamp();
        let mut shown = request.clone();
        for context in &contexts {
            shown.push_str(&format!("\n\n[Contexto: {} — {}]", context.title, context.source));
        }
        for image in &images {
            shown.push_str(&format!("\n\n[Imagem: {image}]"));
        }
        let is_current = self.current.as_deref() == Some(self.threads[index].id.as_str());
        let screen = threads::TurnSettings { access: self.access.clone(), mode: self.work_mode(), effort: self.t3.effort.clone(), model: self.t3.model.clone() };
        let mut settings = threads::turn_settings(is_current, screen, &self.threads[index]);
        if multi {
            settings.model = self.threads[index].model.clone(); // o modelo é de cada IA, não o da tela
        }
        // Troca de modelo no meio da thread: um divisor na linha do tempo, como o `modelSwitch` do t3code.
        let previous = self.threads[index].messages.iter().rev().find(|m| m.role == Role::Agent && !m.model.is_empty()).map(|m| m.model.clone());
        if !settings.model.is_empty()
            && !multi
            && let Some(previous) = previous
            && !previous.eq_ignore_ascii_case(&settings.model)
            && crate::t3::models::versioned_label(&previous, "") != crate::t3::models::versioned_label(&settings.model, "")
        {
            let label = crate::t3::models::versioned_label(&settings.model, "");
            self.threads[index].messages.push(Message { role: Role::Note, text: format!("Modelo trocado para {label}"), at: stamp.clone(), ok: Some(true), ..Default::default() });
        }
        if matches!(&self.threads[index].target, Target::Cli { label } | Target::Agent { cli: label, .. } if label == "Claude Code") && self.threads[index].account.is_empty() {
            self.threads[index].account = self.ag.account.clone();
        }
        settings.apply(&mut self.threads[index]);
        // Faixa de palavras pedida (ou a do pedido original, num turno de autocorreção): conferida sem chamar modelo.
        let words = if passagem { None } else { threads::requested_words(&self.threads[index], &request) };
        if !passagem {
            self.threads[index].messages.push(Message { role: Role::User, text: shown, at: stamp.clone(), ok: Some(true), ..Default::default() });
        }
        let idle_ms = self.threads[index].messages.iter().rev().find(|message| message.finished_ms > 0)
            .map(|message| threads::now_ms().saturating_sub(message.finished_ms));
        let author = if multi { self.threads[index].target.label().to_owned() } else { String::new() };
        self.threads[index].messages.push(Message { role: Role::Agent, at: stamp.clone(), ok: None, idle_ms, author, ..Default::default() });
        self.threads[index].updated = stamp;
        // A mensagem entra no disco antes do git: se ele travar na pasta (Drive), a conversa não fica vazia.
        self.save_threads();
        let id = self.threads[index].id.clone();
        let turno = self.cb.bg.novo_turno(&id);
        // Ponto de restauração antes de um turno que pode editar (o checkpoint do t3code). O git da pasta (que pode estar
        // no Drive) roda em segundo plano, um por turno. O turno espera por ele no máximo `espera_do_ponto`; depois
        // começa sem ponto e avisa (o git termina sozinho e deixa o índice pronto para o próximo turno).
        let editing = !matches!(self.threads[index].target, Target::Bot { .. }) && self.threads[index].access_kind() != "read" && self.threads[index].work_mode() != "plan";
        if editing {
            let reference = crate::t3::checkpoint::ref_name(&id, self.threads[index].messages.len());
            let cwd = PathBuf::from(&self.threads[index].cwd);
            let wake = ctx.clone();
            let espera = self.cb.bg.espera_do_ponto;
            let capturar = move || no_maximo(espera, move || crate::t3::checkpoint::capture(&cwd, &reference)).unwrap_or_else(|| Err(passou_do_prazo(espera)));
            self.background(ctx, capturar, move |d, point| {
                if !d.cb.bg.abrindo_ainda(&id, turno) {
                    return; // parado enquanto o git rodava
                }
                let Some(index) = d.thread_index(&id) else { return };
                if let Some(message) = d.threads[index].messages.last_mut() {
                    match point {
                        Ok(Some(point)) => message.checkpoint = point,
                        Err(error) => message.aviso = format!("Não guardei o ponto de restauração: {error}"),
                        Ok(None) => {}
                    }
                }
                d.launch_turn(&wake, index, prompt, images, words, editing);
            });
            return;
        }
        self.launch_turn(ctx, index, prompt, images, words, editing);
    }

    /// A segunda metade de `dispatch_turn`: monta o pedido e inicia a sessão do CLI.
    pub(in crate::desktop) fn launch_turn(&mut self, ctx: &egui::Context, index: usize, prompt: String, images: Vec<String>, words: Option<(usize, usize)>, editing: bool) {
        self.gravar_ramo_se_houver(index);
        let now = ctx.input(|i| i.time);
        let thread = &self.threads[index];
        let launch = match &thread.target {
            Target::Bot { id, .. } => Ok(("".into(), id.clone(), prompt, String::new(), String::new(), String::new(), true)),
            Target::Cli { label } => Ok((label.clone(), String::new(), prompt, thread.model.clone(), thread.effort.clone(), String::new(), false)),
            Target::Agent { id, .. } => match self.agents.iter().find(|agent| &agent.id == id) {
                Some(agent) => Ok((
                    agent.cli.clone(),
                    String::new(),
                    prompt,
                    if thread.model.is_empty() { agent.model.clone() } else { thread.model.clone() },
                    if thread.effort.is_empty() { agent.effort.clone() } else { thread.effort.clone() },
                    agent.instructions.clone(),
                    false,
                )),
                None => Err("Este agente do Rizoma não está mais salvo.".into()),
            },
        };
        let result: Result<Run> = match launch {
            Err(error) => Err(error),
            Ok((.., true)) => Err("Esta thread falava com um bot externo, que saiu do Rizoma. Escolha Claude Code, Codex ou outro agente para continuar.".into()),
            Ok((label, _, prompt, model, effort, instructions, false)) => {
                match self.cli_request(thread, &label, prompt, model, effort, instructions) {
                    Some(mut request) => {
                        let wake = ctx.clone();
                        request.telemetry = true;
                        if editing || !thread.verify_command.is_empty() || words.is_some() {
                            request.verification = Some(crate::verify::Checks {
                                checkpoint: thread.messages.last().map(|m| m.checkpoint.clone()).filter(|s| !s.is_empty()),
                                command: thread.verify_command.clone(),
                                words,
                            });
                        }
                        request.images = images.iter().map(PathBuf::from).collect();
                        // O turno roda num executor fora do app: fechar a janela não para o trabalho
                        // (`RIZOMA_SEM_EXECUTOR=1` volta a rodar dentro do app).
                        let run_dir = self.local.as_ref().filter(|_| std::env::var_os("RIZOMA_SEM_EXECUTOR").is_none())
                            .map(|l| l.data_path("turnos").join(crate::runner::nome_da_pasta(&thread.id, thread.messages.len(), crate::threads::now_ms())));
                        // Gravar o pedido e abrir o processo (com a pasta no Drive) ficam fora da thread da janela.
                        let (id, title) = (thread.id.clone(), thread.title.clone());
                        let turno = self.cb.bg.abrindo.get(&id).copied().unwrap_or_default();
                        self.background(ctx, move || {
                            let abrir = move || {
                                let w = wake.clone();
                                let started = match run_dir.as_ref().map(|dir| (dir, crate::runner::start(dir, &request, &title, move || w.request_repaint()))) {
                                    Some((dir, Ok(session))) => Ok((session, Some(dir.to_string_lossy().into_owned()))),
                                    _ => sessions::spawn(request, move || wake.request_repaint()).map(|session| (session, None)),
                                };
                                started.map_err(|error| error.to_string())
                            };
                            // Abrir o processo com cwd no Drive pode não voltar. A conversa não pode ficar vazia.
                            abrir_com_prazo(std::time::Duration::from_secs(45), abrir, |(session, _)| session.cancel())
                        }, move |d, started| d.turno_abriu(&id, turno, started, now));
                        self.save_threads();
                        return;
                    }
                    None => Err(format!("{label} não está instalado neste computador.").into()),
                }
            }
        };
        self.cb.bg.abrindo.remove(&self.threads[index].id);
        match result {
            Ok(run) => {
                self.runs.insert(self.threads[index].id.clone(), run);
            }
            Err(error) => {
                if let Some(message) = self.threads[index].messages.last_mut() {
                    message.ok = Some(false);
                    message.run_errors += 1;
                    message.text = format!("Não consegui começar: {error}");
                }
            }
        }
        self.save_threads();
    }

    /// O processo do turno abriu (ou falhou): encaixa a sessão na conversa.
    pub(in crate::desktop) fn turno_abriu(&mut self, id: &str, turno: u64, started: Abertura, now: f64) {
        let index = self.thread_index(id).filter(|_| self.cb.bg.abrindo_ainda(id, turno));
        let Some(index) = index else {
            // Parado, substituído ou apagado enquanto o CLI abria: ele não pode ficar trabalhando sem ninguém.
            if let Ok((session, _)) = started {
                session.cancel();
            }
            return;
        };
        self.cb.bg.abrindo.remove(id);
        match started {
            Ok((session, dir)) => {
                let (_, idle) = mpsc::channel();
                self.runs.insert(id.to_owned(), Run { events: idle, session: Some(session), started: now, restart_queue: false, pause_queue: false, verifying: false });
                if let Some(dir) = dir
                    && let Some(message) = self.threads[index].messages.last_mut()
                {
                    message.run_dir = dir;
                }
            }
            Err(error) => {
                if let Some(message) = self.threads[index].messages.last_mut() {
                    message.ok = Some(false);
                    message.run_errors += 1;
                    message.text = format!("Não consegui começar: {error}");
                }
            }
        }
        self.save_threads();
    }
}

/// Espera `trabalho` no máximo `prazo`. Depois disso volta `None` e o trabalho termina sozinho na thread dele.
pub(in crate::desktop) fn no_maximo<T: Send + 'static>(prazo: std::time::Duration, trabalho: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(trabalho());
    });
    rx.recv_timeout(prazo).ok()
}

/// O aviso do turno que começou sem esperar o ponto de restauração.
fn passou_do_prazo(espera: std::time::Duration) -> String {
    let quanto = if espera.as_secs() >= 1 { format!("{} s", espera.as_secs()) } else { format!("{} ms", espera.as_millis()) };
    format!("o git da pasta passou de {quanto} e o turno começou sem esperar. Pasta grande ou no Google Drive: o próximo ponto sai mais rápido.")
}

/// A sessão aberta e a pasta do executor, ou o motivo de não ter aberto.
pub(in crate::desktop) type Abertura = std::result::Result<(sessions::Session, Option<String>), String>;

/// Roda `abrir` numa thread própria e espera no máximo `prazo`. O que só abrir depois disso vai para `descartar`.
pub(in crate::desktop) fn abrir_com_prazo<T: Send + 'static>(
    prazo: std::time::Duration,
    abrir: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
    descartar: impl FnOnce(T) + Send + 'static,
) -> std::result::Result<T, String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(abrir());
    });
    match rx.recv_timeout(prazo) {
        Ok(result) => result,
        Err(_) => {
            std::thread::spawn(move || {
                if let Ok(Ok(tarde)) = rx.recv() {
                    descartar(tarde);
                }
            });
            Err(format!("a pasta não respondeu em {} s.", prazo.as_secs()))
        }
    }
}
