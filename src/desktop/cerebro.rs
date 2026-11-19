//! v0.0.12, o segundo cérebro no Início: busca por relevância (índice BM25 de `busca.rs`), notas relacionadas ao que
//! está sendo escrito no compositor e a captura do resultado de uma conversa para o AI Memory, com prévia editável e
//! a sua aprovação antes de gravar.

use super::agentico::{Overlay, divider, mint_button, outline_button, section_title};
use super::icones::Icon;
use super::*;
use crate::busca::{Found, Index, Origin};
use crate::threads::{Message, Role};
use super::segundo_plano::Bg;
use std::{collections::{HashMap, HashSet}, sync::Arc};

/// Depois de quanto tempo lendo uma nota o aviso diz que o disco está lento, e quando se desiste.
const SLOW_AFTER: f64 = 4.0;
const GIVE_UP_AFTER: f64 = 30.0;

/// O texto anexado de uma nota sugerida: o mesmo teto dos outros anexos.
const NOTE_CHARS: usize = 7_500;

pub(super) enum Msg {
    Index(Arc<Index>, f64),
    /// O que a busca por significado pode usar (Ollama local).
    Semantic(crate::semantica::Status),
    Saved(String, std::result::Result<String, String>),
}

#[derive(Default)]
pub(super) struct Capture {
    pub thread: String,
    project: String,
    title: String,
    kind: String,
    body: String,
    obsidian: bool,
    busy: Option<&'static str>,
    note: String,
    error: bool,
}

pub(super) struct Cerebro {
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    pub index: Option<Arc<Index>>,
    building: bool,
    built_at: Option<f64>,
    build_secs: f64,
    semantic: Option<crate::semantica::Status>,
    related: Vec<Found>,
    related_for: String,
    last_text: String,
    typed_at: f64,
    added: HashSet<String>,
    pub capture: Capture,
    /// Threads cuja sugestão de guardar foi recusada ("Agora não"), pelo número de mensagens na hora.
    dismissed: HashSet<(String, usize)>,
    /// O trabalho em segundo plano de toda a janela (leitura de arquivo, git, diálogos): ver `segundo_plano.rs`.
    pub bg: Bg,
    /// Notas em leitura (fonte -> instante do clique), para não ler duas vezes e avisar quando o disco demora.
    reading: HashMap<String, (f64, bool)>,
    /// A última busca por relevância da Memória: consulta, índice usado e resultado (não refaz a cada quadro).
    rel_cache: Option<(String, usize, Vec<Found>)>,
}

impl Default for Cerebro {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            index: None,
            building: false,
            built_at: None,
            build_secs: 0.0,
            semantic: None,
            related: Vec::new(),
            related_for: String::new(),
            last_text: String::new(),
            typed_at: 0.0,
            added: HashSet::new(),
            capture: Capture::default(),
            dismissed: HashSet::new(),
            bg: Bg::default(),
            reading: HashMap::new(),
            rel_cache: None,
        }
    }
}

fn source_of(found: &Found) -> String {
    match found.origin {
        Origin::Obsidian => format!("Rizoma / {}", found.rel),
        Origin::Memory => format!("AI Memory / {}", found.rel),
    }
}

/// O texto da conversa para o resumo: pedidos da pessoa e respostas finais do agente, em ordem.
pub(super) fn conversation_text(thread: &Thread) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut files = Vec::new();
    for m in &thread.messages {
        match m.role {
            Role::User => out.push_str(&format!("[Pessoa]\n{}\n\n", m.text.trim())),
            Role::Agent if !m.text.trim().is_empty() => {
                out.push_str(&format!("[Agente]\n{}\n\n", m.text.trim()));
                for f in &m.files {
                    if !files.contains(f) {
                        files.push(f.clone());
                    }
                }
            }
            _ => {}
        }
    }
    (out, files)
}

/// A verificação do turno em palavras, só com o que foi medido.
pub(super) fn verification_text(v: &crate::verify::Result) -> String {
    let mut parts = Vec::new();
    match v.tests_ok {
        Some(true) => parts.push("testes passaram"),
        Some(false) => parts.push("testes falharam"),
        None => {}
    }
    match v.diff_ok {
        Some(true) => parts.push("diff conferido"),
        Some(false) => parts.push("diff com problema"),
        None => {}
    }
    match v.words_ok {
        Some(true) => parts.push("limite de palavras respeitado"),
        Some(false) => parts.push("limite de palavras estourado"),
        None => {}
    }
    parts.join(", ")
}

/// A nota da memória (título, tipo, corpo) de uma conversa, por código.
pub(super) fn capture_note(thread: &Thread) -> (String, &'static str, String) {
    let (_, files) = conversation_text(thread);
    let request = super::extras::first_request(thread).unwrap_or_default();
    let last = thread.messages.iter().rev().find(|m| m.role == Role::Agent && !m.text.trim().is_empty());
    let answer = last.map(|m| m.text.as_str()).unwrap_or_default();
    let verification = thread.messages.iter().rev().find(|m| m.role == Role::Agent).and_then(|m| m.verification.as_ref()).map(verification_text);
    let (title, kind, body) = crate::textgen::memory_note(&request, answer, &files, verification.as_deref());
    let kind = match kind.as_str() {
        "decision" => "decision",
        "rule" => "rule",
        "gotcha" => "gotcha",
        _ => "fact",
    };
    (title, kind, body)
}

/// Sugerir guardar: a conversa terminou bem um turno que mudou arquivos ou passou na verificação, e a sugestão não
/// foi recusada nem já usada neste ponto da conversa.
pub(super) fn capture_due(thread: &Thread, dismissed: &HashSet<(String, usize)>) -> bool {
    let Some(last) = thread.messages.iter().rev().find(|m| m.role == Role::Agent) else { return false };
    let finished = thread.messages.last().is_some_and(|m| m.role == Role::Agent) && last.ok == Some(true);
    let produced = !last.files.is_empty() || last.verification.as_ref().is_some_and(|v| !v.failed() && (v.tests_ok == Some(true) || v.words_ok == Some(true)));
    finished && produced && !dismissed.contains(&(thread.id.clone(), thread.messages.len()))
        && !thread.messages.iter().any(|m| m.role == Role::Note && m.text.starts_with("Guardado na memória"))
}

impl Desktop {
    pub(super) fn poll_cerebro(&mut self, ctx: &egui::Context, now: f64) {
        self.poll_segundo_plano();
        self.watch_reading(ctx, now);
        while let Ok(msg) = self.cb.rx.try_recv() {
            match msg {
                Msg::Index(index, secs) => {
                    self.cb.index = Some(index);
                    self.cb.building = false;
                    self.cb.built_at = Some(now);
                    self.cb.build_secs = secs;
                    self.cb.related_for.clear();
                }
                Msg::Semantic(status) => self.cb.semantic = Some(status),
                Msg::Saved(thread, result) => {
                    self.cb.capture.busy = None;
                    match result {
                        Ok(place) => {
                            self.cb.capture.note = format!("Guardado em {place}.");
                            self.cb.capture.error = false;
                            if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread) {
                                t.messages.push(Message { role: Role::Note, text: format!("Guardado na memória: {place}"), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
                            }
                            self.save_threads();
                            self.close_overlay(ctx);
                        }
                        Err(error) => {
                            self.cb.capture.note = error;
                            self.cb.capture.error = true;
                        }
                    }
                }
            }
            ctx.request_repaint();
        }
        // O índice monta ao abrir e se atualiza a cada 10 minutos, em segundo plano.
        let stale = self.cb.built_at.is_none_or(|at| now - at > 600.0);
        if stale && !self.cb.building && std::env::var_os("RIZOMA_SEM_INDICE").is_none()
            && let Some(local) = self.local.clone()
        {
            self.cb.building = true;
            let (tx, wake) = (self.cb.tx.clone(), ctx.clone());
            let (tx_status, wake_status) = (tx.clone(), ctx.clone());
            thread::spawn(move || {
                let _ = tx_status.send(Msg::Semantic(crate::semantica::detect()));
                wake_status.request_repaint();
            });
            thread::spawn(move || {
                let started = std::time::Instant::now();
                let index = crate::busca::refresh(&local.data_path(""), local.python(), local.vault(), &local.data_path("ai-memory").join("wiki"));
                let _ = tx.send(Msg::Index(Arc::new(index), started.elapsed().as_secs_f64()));
                wake.request_repaint();
            });
        }
    }

    /// Lê o arquivo da nota. Pode demorar (nota do Google Drive fora do cache): nunca chamar na thread da janela.
    pub(super) fn read_note(found: &Found) -> Option<Context> {
        let raw = std::fs::read(&found.path).ok()?;
        let text: String = String::from_utf8_lossy(&raw).chars().take(NOTE_CHARS).collect();
        Some(Context { title: found.title.clone(), source: source_of(found), text })
    }

    /// Anexa a nota ao próximo pedido lendo o arquivo em segundo plano. A janela segue livre; se o disco demora,
    /// um aviso diz isso e, passado o limite, a leitura é abandonada (`poll_cerebro`).
    fn attach_note(&mut self, ctx: &egui::Context, found: Found, ok_notice: &'static str) {
        self.attach_note_with(ctx, found, ok_notice, |found| Self::read_note(found));
    }

    /// Como `attach_note`, com a leitura trocável (os testes simulam um disco lento).
    pub(super) fn attach_note_with(&mut self, ctx: &egui::Context, found: Found, ok_notice: &'static str, read: impl FnOnce(&Found) -> Option<Context> + Send + 'static) {
        let key = source_of(&found);
        if self.cb.reading.contains_key(&key) {
            self.notice("Essa nota ainda está sendo lida.", false);
            return;
        }
        let now = ctx.input(|i| i.time);
        self.cb.reading.insert(key.clone(), (now, false));
        self.notice("Lendo a nota…", false);
        self.background(ctx, move || read(&found), move |d, context| {
            // Sem a chave, a leitura já foi dada como perdida por demora: o resultado atrasado é descartado.
            if d.cb.reading.remove(&key).is_none() {
                return;
            }
            match context {
                Some(context) => {
                    d.cb.added.insert(context.source.clone());
                    d.push_context(context);
                    d.notice(if ok_notice.is_empty() { "Nota anexada ao pedido." } else { ok_notice }, false);
                }
                None => d.notice("Não consegui ler essa nota.", true),
            }
        });
    }

    /// Avisa quando a leitura de uma nota demora e a abandona depois do limite.
    fn watch_reading(&mut self, ctx: &egui::Context, now: f64) {
        if self.cb.reading.is_empty() {
            return;
        }
        let mut lost = Vec::new();
        let mut slow = false;
        for (key, (since, warned)) in self.cb.reading.iter_mut() {
            let waited = now - *since;
            if waited > GIVE_UP_AFTER {
                lost.push(key.clone());
            } else if waited > SLOW_AFTER && !*warned {
                *warned = true;
                slow = true;
            }
        }
        for key in &lost {
            self.cb.reading.remove(key);
        }
        if !lost.is_empty() {
            self.notice("O disco não respondeu a tempo (Google Drive fora do cache?). Tente de novo depois.", true);
        } else if slow {
            self.notice("A nota está demorando para abrir: o disco ou o Google Drive está lento. A janela segue livre.", false);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }

    /// Notas relacionadas ao que está no compositor: aparecem 0,7 s depois de parar de digitar; clique anexa.
    pub(super) fn related_ui(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        if self.composer != self.cb.last_text {
            self.cb.last_text = self.composer.clone();
            self.cb.typed_at = now;
        }
        let text = self.composer.trim().to_owned();
        if text.is_empty() || text.starts_with('/') {
            self.cb.related.clear();
            self.cb.related_for.clear();
            return;
        }
        if text != self.cb.related_for && now - self.cb.typed_at > 0.7 {
            self.cb.related = self.cb.index.as_ref().map(|i| i.related(&text, 3)).unwrap_or_default();
            self.cb.related_for = text;
        } else if text != self.cb.related_for {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        let shown: Vec<Found> = self.cb.related.iter().filter(|f| !self.cb.added.contains(&source_of(f)) && !self.contexts.iter().any(|c| c.source == source_of(f))).cloned().collect();
        if shown.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("Relacionadas:").size(12.0).color(MUTED));
            for found in shown {
                let tag = if found.origin == Origin::Memory { "AI Memory" } else { "Obsidian" };
                let label = format!("+ {}", found.title.chars().take(48).collect::<String>());
                if ui.add(egui::Button::new(RichText::new(label).size(12.5)).corner_radius(10)).on_hover_text(format!("{tag} · {}\nClique para anexar ao pedido.", found.rel)).clicked() {
                    self.attach_note(ui.ctx(), found.clone(), "");
                }
            }
        });
    }

    /// Na Memória: as notas mais relevantes para a busca, pelo índice local.
    pub(super) fn relevance_card(&mut self, ui: &mut Ui) {
        let query = self.query.trim().to_owned();
        if self.hits.is_none() || query.is_empty() {
            return;
        }
        let Some(index) = self.cb.index.clone() else {
            ui.label(RichText::new("Montando o índice de relevância…").size(12.5).color(MUTED));
            return;
        };
        // A busca por BM25 roda uma vez por consulta e índice, não a cada quadro.
        let stamp = Arc::as_ptr(&index) as usize;
        if !self.cb.rel_cache.as_ref().is_some_and(|(q, at, _)| *q == query && *at == stamp) {
            self.cb.rel_cache = Some((query.clone(), stamp, index.search(&query, 12)));
        }
        let found = self.cb.rel_cache.as_ref().map(|(_, _, list)| list.clone()).unwrap_or_default();
        card(ui, |ui| {
            ui.label(bold(format!("Por relevância · {} notas no índice", index.len()), 16.0, INK));
            let status = self.cb.semantic.as_ref().map(|s| s.label()).unwrap_or("Procurando o Ollama para a busca por significado…");
            ui.label(RichText::new(format!("Ranqueadas pelas palavras da busca (BM25), sem exigir todas, acentos ignorados. {status}")).size(12.0).color(MUTED));
            if found.is_empty() {
                ui.label(RichText::new("Nenhuma nota com essas palavras.").color(MUTED));
            }
            for f in found {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(if f.origin == Origin::Memory { "AI Memory" } else { "Obsidian" }).size(11.5).color(TEAL));
                    if ui.link(bold(&f.title, 14.0, INK)).clicked() {
                        match f.origin {
                            Origin::Obsidian => {
                                let hit = crate::local::Hit { title: f.title.clone(), path: f.rel.clone(), kind: String::new(), start: None, end: None, text: String::new() };
                                self.read(ui.ctx(), Source::Vault, hit);
                            }
                            Origin::Memory => {
                                self.attach_note(ui.ctx(), f.clone(), "Memória levada para o Início como contexto.");
                            }
                        }
                    }
                    ui.label(RichText::new(format!("{} · {} termos", f.rel, f.matched)).size(11.5).color(MUTED));
                    if ui.small_button("Levar para o Início").clicked() {
                        self.attach_note(ui.ctx(), f.clone(), "Levado para o Início como contexto do próximo pedido.");
                    }
                });
            }
        });
        ui.add_space(6.0);
    }

    // ------------------------------------------------------------------------------------------------------------
    // Captura para a memória
    // ------------------------------------------------------------------------------------------------------------

    /// A faixa de sugestão acima do compositor quando a conversa produziu algo que vale guardar.
    pub(super) fn capture_hint(&mut self, ui: &mut Ui, index: usize) {
        if self.runs.contains_key(&self.threads[index].id) || !capture_due(&self.threads[index], &self.cb.dismissed) {
            return;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Guardar o resultado desta conversa na memória do projeto?").size(12.5).color(MUTED));
            if ui.small_button("Resumir e guardar").clicked() {
                self.open_capture(ui.ctx(), index);
            }
            if ui.small_button("Agora não").clicked() {
                self.cb.dismissed.insert((self.threads[index].id.clone(), self.threads[index].messages.len()));
            }
        });
        ui.add_space(4.0);
    }

    /// Abre a janela com o resumo já montado por código (`textgen::memory_note`): pedido, primeiras frases da resposta,
    /// arquivos e verificação. A pessoa revisa e edita antes de guardar.
    pub(super) fn open_capture(&mut self, ctx: &egui::Context, index: usize) {
        let thread = &self.threads[index];
        let (title, kind, body) = capture_note(thread);
        self.cb.capture = Capture {
            thread: thread.id.clone(),
            project: thread.project.clone(),
            title,
            kind: kind.into(),
            body,
            note: "Resumo montado a partir da conversa. Revise e clique em Guardar.".into(),
            ..Default::default()
        };
        self.open_overlay(ctx, Overlay::Captura);
    }

    /// O corpo da janela "Guardar na memória".
    pub(super) fn capture_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        section_title(ui, "Projeto do AI Memory");
        let mut project = self.cb.capture.project.clone();
        egui::ComboBox::from_id_salt("captura-projeto")
            .selected_text(self.projects.iter().find(|p| p.id == project).map(|p| p.title.clone()).unwrap_or_else(|| if project.is_empty() { "Escolha".into() } else { project.clone() }))
            .show_ui(ui, |ui| {
                for p in self.projects.clone() {
                    ui.selectable_value(&mut project, p.id.clone(), p.title);
                }
            });
        self.cb.capture.project = project;
        divider(ui);
        section_title(ui, "Nota");
        ui.horizontal(|ui| {
            for (kind, label) in [("decision", "Decisão"), ("fact", "Fato"), ("rule", "Regra"), ("gotcha", "Cuidado")] {
                if ui.selectable_label(self.cb.capture.kind == kind, label).clicked() {
                    self.cb.capture.kind = kind.into();
                }
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.cb.capture.title).hint_text("Título").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut self.cb.capture.body).hint_text("O que foi pedido, feito ou decidido, e o que falta").desired_rows(10).desired_width(f32::INFINITY));
        ui.checkbox(&mut self.cb.capture.obsidian, "Também criar uma nota no Obsidian (entrada do vault)");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let ready = !self.cb.capture.title.trim().is_empty() && !self.cb.capture.body.trim().is_empty() && !self.cb.capture.project.is_empty();
            if ready && self.cb.capture.busy.is_none() && mint_button(ui, Icon::Check, "Guardar").clicked() {
                self.save_capture(&ctx);
            }
            if self.cb.capture.busy.is_none() && outline_button(ui, Some(Icon::Bolt), "Resumir de novo", false).clicked()
                && let Some(index) = self.threads.iter().position(|t| t.id == self.cb.capture.thread)
            {
                self.open_capture(&ctx, index);
            }
        });
        ui.horizontal(|ui| {
            if let Some(what) = self.cb.capture.busy {
                ui.spinner();
                ui.label(RichText::new(what).size(13.0).color(MUTED));
            } else if !self.cb.capture.note.is_empty() {
                ui.label(RichText::new(&self.cb.capture.note).size(13.0).color(if self.cb.capture.error { CORAL } else { TEAL }));
            }
        });
    }

    fn save_capture(&mut self, ctx: &egui::Context) {
        let Some(local) = self.local.clone() else { return };
        let c = &self.cb.capture;
        let (thread, project, title, body, kind, obsidian) = (c.thread.clone(), c.project.clone(), c.title.trim().to_owned(), c.body.trim().to_owned(), c.kind.clone(), c.obsidian);
        let source = self.threads.iter().find(|t| t.id == thread).map(|t| format!("Rizoma / conversa “{}”", t.title)).unwrap_or_else(|| "Rizoma".into());
        self.cb.capture.busy = Some("Guardando…");
        let (tx, wake) = (self.cb.tx.clone(), ctx.clone());
        thread::spawn(move || {
            let result = local.memory_write(&project, &title, &body, &kind).map_err(|e| e.to_string()).and_then(|path| {
                let mut place = format!("AI Memory / {project}/{path}");
                if obsidian {
                    let note = local.capture(&title, &body, &source).map_err(|e| e.to_string())?;
                    place.push_str(&format!(" e Obsidian / {note}"));
                }
                Ok(place)
            });
            let _ = tx.send(Msg::Saved(thread, result));
            wake.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(json: serde_json::Value) -> Thread {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn sugere_guardar_so_depois_de_um_turno_que_produziu_algo() {
        let base = |files: serde_json::Value, ok: bool| thread(serde_json::json!({
            "id": "t", "title": "t", "target": {"kind":"cli","label":"Claude Code"},
            "messages": [{"role":"user","text":"faça"},{"role":"agent","text":"feito","ok":ok,"files":files}],
        }));
        let none = HashSet::new();
        assert!(capture_due(&base(serde_json::json!(["a.rs"]), true), &none));
        assert!(!capture_due(&base(serde_json::json!([]), true), &none), "conversa sem resultado não sugere");
        assert!(!capture_due(&base(serde_json::json!(["a.rs"]), false), &none), "turno com falha não sugere");
        let mut t = base(serde_json::json!(["a.rs"]), true);
        let dismissed: HashSet<(String, usize)> = [("t".to_string(), 2)].into();
        assert!(!capture_due(&t, &dismissed), "Agora não vale para este ponto da conversa");
        t.messages.push(Message { role: Role::Note, text: "Guardado na memória: x".into(), ..Default::default() });
        assert!(!capture_due(&t, &none), "já guardada");
    }

    #[test]
    fn texto_da_conversa_tem_pedidos_respostas_e_arquivos_sem_notas() {
        let t = thread(serde_json::json!({
            "id": "t", "title": "t", "target": {"kind":"cli","label":"Claude Code"},
            "messages": [{"role":"user","text":"arrume o menu"},{"role":"note","text":"interna"},{"role":"agent","text":"arrumei","files":["menu.css"]}],
        }));
        let (text, files) = conversation_text(&t);
        assert!(text.contains("[Pessoa]\narrume o menu") && text.contains("[Agente]\narrumei") && !text.contains("interna"));
        assert_eq!(files, vec!["menu.css"]);
    }

    #[test]
    fn resumo_da_memoria_sai_do_codigo_com_pedido_arquivos_e_verificacao() {
        let t = thread(serde_json::json!({
            "id": "t", "title": "t", "target": {"kind":"cli","label":"Claude Code"},
            "messages": [
                {"role":"user","text":"Bom dia! Arrume o menu mobile que não fecha."},
                {"role":"agent","text":"Corrigi o menu. A causa era o overflow no body.","files":["menu.css"],
                 "verification":{"diff_ok":true,"tests_ok":true,"detail":"ok"}}
            ],
        }));
        let (title, kind, body) = capture_note(&t);
        assert_eq!(title, "Arrume o menu mobile que não fecha");
        assert_eq!(kind, "gotcha");
        assert!(body.contains("**Pedido:**") && body.contains("**Arquivos alterados:** menu.css"));
        assert!(body.ends_with("**Verificação:** testes passaram, diff conferido"));
        let v = crate::verify::Result { diff_ok: None, tests_ok: Some(false), detail: String::new(), words_ok: None };
        assert_eq!(verification_text(&v), "testes falharam");
    }
}
