//! A ligação do motor de rotinas (`crate::rotinas`) com a janela: a conferência (`Motor::tick`), o disparo de cada
//! pedido (`runTask`), fila de uma ocorrência por vez, thread nova a partir do projeto, ligação na primeira execução,
//! desfecho do turno (`recordRunOutcome`), cancelamento, data única gasta, memória, apagar junto com a thread
//! (`deleteForThread`) e seguir o projeto da thread (`moveThreadTasks`).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/server/src/scheduledTasks/ScheduledTaskService.ts`.

use super::*;
use crate::automacoes::rascunho;
use crate::rotinas::{Motor, Pedido};

impl Desktop {
    pub(in crate::desktop) fn agenda_dir(&self) -> Option<PathBuf> {
        self.agenda.dir_override.clone().or_else(|| self.local.as_ref().map(|l| l.data_path("")))
    }

    pub(in crate::desktop) fn agenda_path(&self) -> Option<PathBuf> {
        self.agenda_dir().map(|d| d.join(agenda::FILE))
    }

    /// O motor da pasta de rotinas em uso (aberto uma vez; a pasta só troca nos testes).
    pub(in crate::desktop) fn motor_de_rotinas(&mut self) -> Option<&mut Motor> {
        let dir = self.agenda_dir()?;
        if self.rotinas.as_ref().is_none_or(|m| m.pasta() != dir) {
            self.rotinas = Some(Motor::abrir(&dir));
            self.agenda.adopted = false;
        }
        self.rotinas.as_mut()
    }

    /// Grava uma alteração na automação `id` partindo do disco (nunca da lista em cache).
    pub(in crate::desktop) fn agenda_modify(&mut self, id: &str, change: impl FnOnce(&mut Agendado)) {
        let Some(path) = self.agenda_path() else { return };
        if let Err(error) = agenda::modify(&path, id, change) {
            self.agenda.note = format!("Não consegui gravar a agenda: {error}");
        }
        self.agenda.cache = None;
    }

    /// Grava uma execução no histórico: a que o motor criou (mesmo id) é preenchida; sem id, entra uma nova.
    fn record_run(&mut self, id: &str, run: Execucao) {
        if matches!(run.status, Status::Rodando | Status::NaFila) {
            self.agenda.active.push((id.to_owned(), run.at_ms, run.thread.clone()));
        }
        self.agenda_modify(id, |a| match a.runs.iter_mut().find(|r| !run.id.is_empty() && r.id == run.id) {
            Some(antiga) => *antiga = run,
            None => a.push_run(run),
        });
    }

    /// Liga o carimbo de vida (uma vez), confere o que venceu, roda os pedidos do motor, para o que foi cancelado e
    /// fecha as execuções que terminaram. Chamado a cada quadro: o motor só olha o disco uma vez por segundo.
    pub(in crate::desktop) fn poll_agenda(&mut self, ctx: &egui::Context) {
        if !self.agenda.started
            && self.local.is_some()
            && let Some(dir) = self.agenda_dir()
        {
            self.agenda.started = true;
            agenda::start_heartbeat(dir);
        }
        #[cfg(feature = "preview")]
        if !self.agenda.adopted {
            // Capturas da documentação: RIZOMA_PREVIEW_AUTOMACAO=form, editar ou historico:<id>.
            match std::env::var("RIZOMA_PREVIEW_AUTOMACAO").ok().as_deref() {
                Some("form") => self.agenda.form = Some(self.nova_tarefa()),
                Some("editar") => {
                    if let Some(item) = self.agenda_path().map(|p| agenda::load(&p)).and_then(|l| l.into_iter().next()) {
                        self.agenda.form = Some(Form::from_item(item, true));
                    }
                }
                Some(other) if other.starts_with("historico:") => self.agenda.history = Some(other["historico:".len()..].to_owned()),
                _ => {}
            }
        }
        // Sem pasta local (testes de interface) nada dispara sozinho.
        let conferir = self.local.is_some() || self.agenda.conferir_sem_local;
        self.motor_de_rotinas();
        self.adotar_execucoes();
        let (pedidos, parar) = match self.motor_de_rotinas() {
            Some(motor) => {
                if conferir {
                    motor.tick(now_ms());
                }
                (motor.pedidos(), motor.cancelamentos())
            }
            None => Default::default(),
        };
        for execucao in parar {
            self.parar_execucao(&execucao);
        }
        for pedido in pedidos {
            self.executar_pedido(ctx, pedido);
        }
        while let Ok(msg) = self.agenda.rx.try_recv() {
            match msg {
                Msg::Synced(Err(error)) => self.agenda.note = error,
                Msg::Synced(Ok(())) => {}
                Msg::Branches(cwd, result) => {
                    self.agenda.branches_pending.remove(&cwd);
                    self.agenda.branches.insert(cwd, result);
                }
            }
        }
        self.finish_runs();
        self.seguir_projeto_das_conversas();
        // "Abrir automação" de um pedido da fila (`QueuedRunsControl`).
        if let Some(tarefa) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("abrir-automacao"))) {
            self.abrir_tarefas_agendadas(ctx, Some(&tarefa));
        }
    }

    /// Ao abrir: o motor já marcou como perdido o que estava rodando. O que tem thread volta a ser acompanhado (o
    /// executor continua o turno com o app fechado), inclusive o pedido que ficou na fila da thread.
    fn adotar_execucoes(&mut self) {
        if self.agenda.adopted {
            return;
        }
        let Some(motor) = self.motor_de_rotinas() else { return };
        // Com outra janela viva, o que está em aberto é dela: nada a adotar nem a dar como interrompido.
        if !motor.abriu_sozinho() {
            self.agenda.adopted = true;
            return;
        }
        let perdidas: Vec<String> = motor.perdidas_na_abertura().into_iter().map(|e| e.id).collect();
        let Some(path) = self.agenda_path() else { return };
        self.agenda.adopted = true;
        if !path.exists() {
            return;
        }
        let known: Vec<String> = self.threads.iter().map(|t| t.id.clone()).collect();
        let mut adopt = Vec::new();
        let _ = agenda::update(&path, |list| {
            for a in list.iter_mut() {
                for run in a.runs.iter_mut() {
                    let perdida = perdidas.contains(&run.id);
                    if !perdida && run.status != Status::NaFila {
                        continue;
                    }
                    if known.contains(&run.thread) {
                        if perdida {
                            (run.status, run.end_ms) = (Status::Rodando, 0);
                            run.output.clear();
                        }
                        adopt.push((a.id.clone(), run.at_ms, run.thread.clone()));
                    } else if run.status == Status::NaFila && !run.thread.is_empty() {
                        run.status = Status::Interrompida;
                        run.end_ms = now_ms();
                        run.output = "O Rizoma fechou antes do fim do turno.".into();
                    }
                }
            }
        });
        self.agenda.active.extend(adopt);
        self.agenda.cache = None;
    }

    /// Um pedido do motor vira turno.
    fn executar_pedido(&mut self, ctx: &egui::Context, pedido: Pedido) {
        let item = self.agenda_path().and_then(|p| agenda::load(&p).into_iter().find(|a| a.id == pedido.rotina_id));
        if let Some(item) = item {
            self.disparar(ctx, Disparo { item, trigger: pedido.origem }, pedido.execucao_id);
        }
    }

    /// Para o turno (ou tira da fila) de uma execução cancelada, apagada ou fora do prazo.
    fn parar_execucao(&mut self, execucao: &crate::rotinas::Execucao) {
        self.agenda.active.retain(|(id, at, _)| !(*id == execucao.rotina_id && *at == execucao.inicio_ms));
        let Some(index) = execucao.thread_id.as_deref().and_then(|t| self.thread_index(t)) else { return };
        let antes = self.threads[index].queue.len();
        self.threads[index].queue.retain(|q| q.scheduled_task != execucao.rotina_id);
        let em_turno = self.threads[index].messages.iter().rev().find(|m| m.role == Role::User).is_some_and(|m| m.scheduled_task == execucao.rotina_id);
        if em_turno && (self.threads[index].running() || self.runs.contains_key(&self.threads[index].id)) {
            self.stop_run(index);
        } else if antes != self.threads[index].queue.len() {
            self.save_threads();
        }
    }

    /// O resultado da execução de uma tarefa na conversa: a resposta depois da mensagem marcada com a tarefa (ou,
    /// nas execuções antigas sem marca, a última resposta da conversa). `None` enquanto não terminou.
    fn resultado_da_tarefa(&self, index: usize, tarefa: &str) -> Option<(Status, String)> {
        let t = &self.threads[index];
        match t.messages.iter().rposition(|m| m.role == Role::User && m.scheduled_task == tarefa) {
            Some(i) => {
                let resposta = t.messages[i + 1..].iter().find(|m| m.role == Role::Agent)?;
                resposta.ok.map(|ok| (if ok { Status::Ok } else { Status::Falhou }, resposta.text.clone()))
            }
            None => turn_result(t),
        }
    }

    /// Fecha no histórico as execuções cujo turno terminou, com o estado e o trecho da resposta. Um turno que falha
    /// depois do envio aceito marca a tarefa como falha (`recordRunOutcome`); a data única concluída a partir do
    /// horário dela foi gasta e some (a conversa fica).
    pub(in crate::desktop) fn finish_runs(&mut self) {
        if self.agenda.active.is_empty() {
            return;
        }
        let now = now_ms();
        let mut done = Vec::new();
        for (i, (id, at, thread)) in self.agenda.active.iter().enumerate() {
            let result = match self.thread_index(thread) {
                None => Some((Status::Falhou, "A conversa foi removida.".to_owned())),
                // Ainda na fila da conversa: espera o turno atual.
                Some(index) if self.threads[index].queue.iter().any(|q| q.scheduled_task == *id) => None,
                Some(_) if self.runs.contains_key(thread) => None,
                Some(index) => match self.resultado_da_tarefa(index, id) {
                    Some(result) => Some(result),
                    // Sem turno vivo e sem resposta há 15 min: o turno não vai mais terminar.
                    None if now - at > 15 * 60_000 => Some((Status::Interrompida, "O turno parou sem resposta.".to_owned())),
                    None => None,
                },
            };
            if let Some((status, output)) = result {
                done.push((i, id.clone(), *at, status, output));
            }
        }
        for (i, id, at, status, output) in done.into_iter().rev() {
            self.agenda.active.remove(i);
            let name = self.agenda.cache.as_ref().and_then(|(_, l)| l.iter().find(|a| a.id == id)).map(|a| a.title()).unwrap_or_else(|| "Automação".into());
            self.notice(format!("Automação «{name}»: {}.", status.label()), status != Status::Ok);
            if status == Status::Ok
                && let Some(item) = self.agenda.cache.as_ref().and_then(|(_, l)| l.iter().find(|a| a.id == id)).cloned().or_else(|| self.agenda_path().and_then(|p| agenda::load(&p).into_iter().find(|a| a.id == id)))
                && item.memory
            {
                self.guardar_na_memoria(&item, &output);
            }
            let mut gasta = false;
            self.agenda_modify(&id, |a| {
                a.finish_run(at, now, status, &output);
                match status {
                    Status::Ok => gasta = a.spent_by(at),
                    Status::Interrompida => {
                        a.record_outcome_failure(at, "A execução foi interrompida.");
                    }
                    _ => {
                        a.record_outcome_failure(at, &agenda::failure_message(&output));
                    }
                }
            });
            if gasta {
                self.apagar_tarefa(&id);
            }
        }
    }

    /// Destino "memória": a resposta vira uma nota do projeto, fora da thread da janela.
    fn guardar_na_memoria(&mut self, item: &Agendado, resposta: &str) {
        let Some(local) = self.local.clone() else { return };
        let (tx, projeto) = (self.agenda.tx.clone(), item.project.clone());
        let titulo: String = format!("Rotina: {}", item.title()).replace(['\r', '\n'], " ").chars().take(120).collect();
        let mut corpo = resposta.trim().to_owned();
        while corpo.len() > 60_000 {
            corpo.pop();
        }
        thread::spawn(move || {
            if let Err(error) = local.memory_write(&projeto, &titulo, &corpo, "fact") {
                let _ = tx.send(Msg::Synced(Err(format!("Não consegui guardar na memória: {error}"))));
            }
        });
    }

    /// Apaga a tarefa (e a tarefa do Agendador do Windows). A conversa fica.
    pub(in crate::desktop) fn apagar_tarefa(&mut self, id: &str) -> Option<Agendado> {
        let path = self.agenda_path()?;
        let mut gone = None;
        let _ = agenda::update(&path, |list| {
            if let Some(i) = list.iter().position(|a| a.id == id) {
                gone = Some(list.remove(i));
            }
        });
        self.agenda.cache = None;
        if let Some(item) = &gone
            && item.closed_too
        {
            let id = item.id.clone();
            thread::spawn(move || agenda::remove_windows_task(&id));
        }
        gone
    }

    /// `deleteForThread`: apagar a conversa apaga as tarefas ligadas a ela (e só as que ainda apontam para ela).
    pub(in crate::desktop) fn automacoes_apagar_da_conversa(&mut self, conversa: &str) {
        let Some(path) = self.agenda_path() else { return };
        if !path.exists() {
            return;
        }
        let ids: Vec<String> = agenda::load(&path).into_iter().filter(|a| a.bound_thread() == Some(conversa)).map(|a| a.id).collect();
        for id in ids {
            self.apagar_tarefa(&id);
        }
    }

    /// `moveThreadTasks`: a tarefa ligada a uma conversa acompanha o projeto dela. Confere a cada 5 s.
    fn seguir_projeto_das_conversas(&mut self) {
        let now = now_ms();
        if now - self.agenda.project_sync_ms < 5_000 {
            return;
        }
        self.agenda.project_sync_ms = now;
        let Some(path) = self.agenda_path() else { return };
        if !path.exists() {
            return;
        }
        let list = self.agenda.list(&path);
        let mudar: Vec<(String, String)> = list
            .iter()
            .filter_map(|a| {
                let t = self.thread_index(a.bound_thread()?).map(|i| &self.threads[i])?;
                (t.project != a.project).then(|| (a.id.clone(), t.project.clone()))
            })
            .collect();
        for (id, project) in mudar {
            self.agenda_modify(&id, |a| a.project = project);
        }
    }

    /// Marca a última mensagem da pessoa na conversa como mandada pela tarefa (o `scheduledTaskId`).
    pub(in crate::desktop) fn marcar_mensagem_da_tarefa(&mut self, index: usize, tarefa: &str) {
        if tarefa.is_empty() || index >= self.threads.len() {
            return;
        }
        if let Some(m) = self.threads[index].messages.iter_mut().rev().find(|m| m.role == Role::User) {
            m.scheduled_task = tarefa.to_owned();
        }
        self.save_threads();
    }

    /// Antes de um pedido de tarefa sair da fila: no modo sessão nova, a conversa começa uma sessão nova do agente.
    pub(in crate::desktop) fn preparar_tarefa_da_fila(&mut self, index: usize, tarefa: &str) {
        if tarefa.is_empty() || index >= self.threads.len() {
            return;
        }
        let item = self.agenda_path().and_then(|p| agenda::load(&p).into_iter().find(|a| a.id == tarefa));
        if let Some(item) = item
            && item.modo() == agenda::ModoConversa::SessaoNova
        {
            self.threads[index].session = None;
            self.note_thread(index, format!("Sessão nova iniciada pela automação «{}».", item.title()));
        }
    }

    /// A fila da conversa está retida: tem pedidos e nenhum turno vivo para soltá-los ("Retomar fila").
    fn fila_retida(&self, conversa: &str) -> bool {
        let Some(i) = self.thread_index(conversa) else { return false };
        !self.threads[i].queue.is_empty() && !self.runs.contains_key(conversa) && !self.threads[i].running()
    }

    /// Dispara uma tarefa (`runTask`): na conversa ligada (fila se ela estiver ocupada, uma ocorrência por vez) ou
    /// numa conversa nova do projeto; no modo de uma conversa só, a primeira execução liga a conversa criada.
    pub(in crate::desktop) fn fire_automation(&mut self, ctx: &egui::Context, fire: Disparo) {
        let execucao = crate::rotinas::novo_id('x', now_ms());
        self.disparar(ctx, fire, execucao);
    }

    /// Como `fire_automation`, preenchendo a execução `execucao` do histórico.
    fn disparar(&mut self, ctx: &egui::Context, fire: Disparo, execucao: String) {
        let Disparo { item, trigger } = fire;
        let now = now_ms();
        if trigger != Gatilho::Manual && !self.padroes().extras.tarefas_ligadas {
            self.record_run(&item.id, Execucao { id: execucao.clone(), at_ms: now, end_ms: now, status: Status::Pulada, trigger, output: "As tarefas agendadas estão desligadas nos Ajustes.".into(), ..Default::default() });
            return;
        }
        if let Some(conversa) = item.bound_thread() {
            let Some(base) = self.thread_index(conversa) else {
                self.falha_no_envio(&item, &execucao, trigger, now, rascunho::ERRO_CONVERSA_SUMIU);
                return;
            };
            let id = self.threads[base].id.clone();
            // Uma conversa que segue ocupada juntaria uma cópia do pedido por horário: a ocorrência seguinte pula.
            let na_fila = self.threads[base].queue.iter().any(|q| q.scheduled_task == item.id);
            if trigger != Gatilho::Manual && !matches!(item.freq(), Freq::Data(_)) && na_fila {
                let retida = self.fila_retida(&id);
                self.record_run(&item.id, Execucao { id: execucao.clone(), at_ms: now, end_ms: now, status: Status::Pulada, trigger, thread: id, output: "A ocorrência anterior ainda está na fila da conversa.".into() });
                if retida {
                    let (antes_status, antes_erro) = (item.last_status, item.last_error.clone());
                    self.agenda_modify(&item.id, |a| {
                        if a.last_status == antes_status && a.last_error == antes_erro {
                            a.last_status = agenda::Estado::Failed;
                            a.last_error = agenda::HELD_ERROR.into();
                        }
                    });
                }
                return;
            }
            self.agenda_modify(&item.id, |a| a.mark_running(now));
            let ocupada = self.runs.contains_key(&id) || self.threads[base].running() || !self.threads[base].queue.is_empty();
            if ocupada {
                // O `queue` do T3: o pedido espera o turno atual e sai sozinho.
                self.threads[base].enqueue(crate::threads::Queued { text: item.prompt.clone(), scheduled_task: item.id.clone(), ..Default::default() });
                self.save_threads();
                self.record_run(&item.id, Execucao { id: execucao.clone(), at_ms: now, status: Status::NaFila, trigger, thread: id, ..Default::default() });
                if trigger == Gatilho::Manual {
                    self.notice("A conversa está ocupada: a automação entrou na fila e sai quando o turno atual terminar.", false);
                }
            } else {
                if item.fresh_session {
                    self.threads[base].session = None;
                    self.note_thread(base, format!("Sessão nova iniciada pela automação «{}».", item.title()));
                }
                self.record_run(&item.id, Execucao { id: execucao.clone(), at_ms: now, status: Status::Rodando, trigger, thread: id, ..Default::default() });
                // A conversa ligada roda com o modelo atual dela; o modelo salvo só vale para conversas novas.
                self.dispatch_turn(ctx, base, item.prompt.clone(), Vec::new(), Vec::new());
                self.marcar_mensagem_da_tarefa(base, &item.id);
            }
            self.agenda_modify(&item.id, |a| a.mark_completed(true, ""));
            return;
        }
        // Conversa nova: a da execução (modo conversa nova) ou a primeira, que fica ligada à tarefa.
        let id = format!("t{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id());
        let origem = match self.origem_da_conversa_nova(&item) {
            Ok(origem) => origem,
            Err(error) => {
                self.falha_no_envio(&item, &execucao, trigger, now, &error);
                return;
            }
        };
        self.agenda_modify(&item.id, |a| a.mark_running(now));
        self.record_run(&item.id, Execucao { id: execucao.clone(), at_ms: now, status: Status::Rodando, trigger, thread: id.clone(), ..Default::default() });
        let pasta = origem.cwd.clone();
        match item.espaco() {
            agenda::Espaco::Worktree => {
                let (wt_id, wake, base_ref, do_remoto) = (id.clone(), ctx.clone(), item.base_ref.clone(), item.from_origin);
                self.background(
                    ctx,
                    move || crate::automacoes::git::worktree_da_base(std::path::Path::new(&pasta), &wt_id, &base_ref, do_remoto).map(|p| p.to_string_lossy().into_owned()),
                    move |d, result| match result {
                        Ok(path) => d.start_automation_thread(&wake, origem, &item, id, Some(path), now),
                        Err(error) => {
                            let erro = format!("Não consegui criar a worktree: {error}");
                            d.agenda_modify(&item.id, |a| {
                                a.finish_run(now, now_ms(), Status::Falhou, &erro);
                                a.mark_completed(false, &erro);
                            });
                            d.agenda.active.retain(|(_, at, t)| !(*at == now && *t == id));
                        }
                    },
                );
            }
            agenda::Espaco::Checkout => {
                let checkout = item.checkout.clone();
                self.start_automation_thread(ctx, origem, &item, id, Some(checkout), now);
            }
            agenda::Espaco::Raiz => self.start_automation_thread(ctx, origem, &item, id, None, now),
        }
    }

    /// O envio foi recusado antes de virar turno: entra no histórico e a tarefa mostra o motivo.
    fn falha_no_envio(&mut self, item: &Agendado, execucao: &str, trigger: Gatilho, now: i64, erro: &str) {
        self.record_run(&item.id, Execucao { id: execucao.to_owned(), at_ms: now, end_ms: now, status: Status::Falhou, trigger, output: erro.to_owned(), ..Default::default() });
        self.agenda_modify(&item.id, |a| {
            a.mark_running(now);
            a.mark_completed(false, erro);
        });
        if trigger == Gatilho::Manual {
            self.notice(format!("Não consegui rodar a automação: {erro}"), true);
        }
    }

    /// De onde vem a conversa nova: a conversa base das tarefas antigas (agente, pasta e acesso dela, sem o
    /// histórico), senão o projeto (pasta e agente da configuração do projeto ou da conversa mais recente dele).
    fn origem_da_conversa_nova(&self, item: &Agendado) -> std::result::Result<Thread, String> {
        let stamp = crate::local::now_stamp();
        let limpar = |mut t: Thread| {
            t.messages.clear();
            t.session = None;
            t.queue.clear();
            t.notice_next.clear();
            t.watch_pr.clear();
            t.watch_fix = false;
            t.watch_seen.clear();
            t.pinned = false;
            t.archived = false;
            t.settled = false;
            t.marked_unread = false;
            t.forked_from.clear();
            t.group.clear();
            t.import_metadata = None;
            (t.adds, t.dels) = (0, 0);
            t.worktree_from.clear();
            t.titled = true;
            (t.created, t.updated) = (stamp.clone(), stamp.clone());
            t
        };
        if item.new_thread
            && !item.thread.is_empty()
            && let Some(i) = self.thread_index(&item.thread)
        {
            let mut base = limpar(self.threads[i].clone());
            if !item.folder.is_empty() {
                base.cwd = item.folder.clone();
            }
            return Ok(base);
        }
        if item.project.is_empty() {
            return Err("A tarefa não tem projeto. Edite e escolha um.".into());
        }
        let recente = self.threads.iter().filter(|t| t.project == item.project && !t.cwd.is_empty()).max_by(|a, b| a.updated.cmp(&b.updated));
        let cfg = self.project_config(&item.project);
        let cwd = if !item.folder.is_empty() {
            item.folder.clone()
        } else if !cfg.cwd.is_empty() {
            cfg.cwd.clone()
        } else {
            recente.map(|t| t.cwd.clone()).unwrap_or_default()
        };
        if cwd.is_empty() && item.espaco() != agenda::Espaco::Checkout {
            return Err("O projeto não tem pasta. Abra uma conversa nele ou configure a pasta do projeto.".into());
        }
        let target = if !item.cli.is_empty() {
            Target::Cli { label: item.cli.clone() }
        } else if !cfg.target.is_empty() {
            Target::Cli { label: cfg.target.clone() }
        } else if let Some(t) = recente {
            t.target.clone()
        } else if let Some(h) = self.harnesses.iter().find(|h| matches!(h.delivery, harness::Delivery::Cli { .. })) {
            Target::Cli { label: h.label.clone() }
        } else {
            return Err("Nenhum agente instalado para rodar a tarefa.".into());
        };
        let mut t: Thread = serde_json::from_value(serde_json::json!({ "id": "", "title": "", "project": item.project, "target": target, "cwd": cwd })).map_err(|e| e.to_string())?;
        t.access = recente.map(|r| r.access.clone()).unwrap_or_else(|| self.access.clone());
        t.edit = t.access != "read";
        t.mode = recente.map(|r| r.mode.clone()).unwrap_or_default();
        t.effort = cfg.effort.clone();
        t.account = cfg.account.clone();
        t.mcp = cfg.mcp.unwrap_or(true);
        t.verify_command = cfg.verify_command.clone();
        Ok(limpar(t))
    }

    /// A conversa nova de uma execução, com o pedido da tarefa já enviado. No modo de uma conversa só, ela fica
    /// ligada à tarefa (`bindThread`), se a tarefa ainda existir, sem conversa e no mesmo projeto.
    fn start_automation_thread(&mut self, ctx: &egui::Context, origem: Thread, item: &Agendado, id: String, pasta: Option<String>, now: i64) {
        let stamp = crate::local::now_stamp();
        let mut t = origem;
        let base_antiga = item.new_thread && !item.thread.is_empty() && self.thread_index(&item.thread).is_some();
        t.id = id.clone();
        // Como no T3, a conversa leva o título da tarefa; as tarefas antigas copiadas de uma base levam a hora.
        t.title = if base_antiga { format!("{} · {}", item.title(), agenda::when_label(now, now, crate::ledger::local_offset_secs())) } else { item.title() };
        if let Some(path) = pasta {
            if item.espaco() == agenda::Espaco::Worktree {
                t.worktree_from = std::mem::replace(&mut t.cwd, path);
            } else {
                t.cwd = path;
            }
        }
        if !item.cli.is_empty() && base_antiga && t.target.label() != item.cli {
            // Outro agente: a conversa nova fala com o CLI escolhido (sem a conta do Claude da base).
            t.target = Target::Cli { label: item.cli.clone() };
            t.account.clear();
            t.model.clear();
            t.effort.clear();
        }
        if !item.model.is_empty() {
            t.model = item.model.clone();
        }
        if !item.effort.is_empty() {
            t.effort = item.effort.clone();
        }
        // O resultado vai para a memória: a thread da execução não ocupa a lista.
        t.archived = item.memory;
        (t.created, t.updated) = (stamp.clone(), stamp);
        self.threads.push(t);
        let index = self.threads.len() - 1;
        self.save_threads();
        self.dispatch_turn(ctx, index, item.prompt.clone(), Vec::new(), Vec::new());
        self.marcar_mensagem_da_tarefa(index, &item.id);
        let (modo, projeto, criada) = (item.modo(), item.project.clone(), item.created_ms);
        self.agenda_modify(&item.id, |a| {
            a.mark_completed(true, "");
            if modo != agenda::ModoConversa::NovaConversa && a.thread.is_empty() && !a.new_thread && a.project == projeto && a.created_ms == criada {
                a.thread = id;
            }
        });
    }

    pub(in crate::desktop) fn sync_task(&self, ctx: &egui::Context, item: Agendado, remove: bool) {
        let (tx, wake) = (self.agenda.tx.clone(), ctx.clone());
        let exe = std::env::current_exe().unwrap_or_default();
        thread::spawn(move || {
            let result = if remove {
                agenda::remove_windows_task(&item.id);
                Ok(())
            } else {
                agenda::sync_windows_task(&item, &exe)
            };
            let _ = tx.send(Msg::Synced(result));
            wake.request_repaint();
        });
    }

    /// As branches do projeto para o seletor de branch base, lidas em segundo plano uma vez por pasta.
    pub(in crate::desktop) fn branches_do_projeto(&mut self, ctx: &egui::Context, cwd: &str) -> Option<std::result::Result<Vec<(String, bool)>, String>> {
        if cwd.is_empty() {
            return None;
        }
        if let Some(found) = self.agenda.branches.get(cwd) {
            return Some(found.clone());
        }
        if self.agenda.branches_pending.insert(cwd.to_owned()) {
            let (tx, wake, pasta) = (self.agenda.tx.clone(), ctx.clone(), cwd.to_owned());
            thread::spawn(move || {
                let result = crate::automacoes::git::branches(std::path::Path::new(&pasta));
                let _ = tx.send(Msg::Branches(pasta, result));
                wake.request_repaint();
            });
        }
        None
    }

    /// A pasta de um projeto (configuração do projeto, senão a conversa mais recente dele).
    pub(in crate::desktop) fn pasta_do_projeto(&self, projeto: &str) -> String {
        let cfg = self.project_config(projeto);
        if !cfg.cwd.is_empty() {
            return cfg.cwd;
        }
        self.threads.iter().filter(|t| t.project == projeto && !t.cwd.is_empty()).max_by(|a, b| a.updated.cmp(&b.updated)).map(|t| t.cwd.clone()).unwrap_or_default()
    }
}
