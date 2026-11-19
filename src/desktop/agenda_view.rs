//! v0.1.0, pedidos agendados da conversa (painel Automações). A conferência roda numa thread própria a cada 20 s;
//! a janela só recebe o que venceu e dispara pelo caminho normal (`dispatch_turn`).

use super::agentico::{divider, mint_button, section_title};
use super::icones::Icon;
use super::*;
use crate::agenda::{self, Agendado};

pub(super) enum Msg {
    Fire(String, String, String),
    Synced(std::result::Result<(), String>),
}

pub(super) struct AgendaUi {
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    started: bool,
    form: Agendado,
    time: String,
    note: String,
    /// A lista lida e a data do arquivo: o painel aberto não relê o arquivo a cada quadro.
    cache: Option<(Option<std::time::SystemTime>, Vec<Agendado>)>,
    pub loads: usize,
}

impl AgendaUi {
    /// A lista do arquivo; só relê (e reanalisa) quando a data do arquivo mudou.
    pub(super) fn list(&mut self, path: &std::path::Path) -> Vec<Agendado> {
        let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some((seen, list)) = &self.cache
            && *seen == stamp
        {
            return list.clone();
        }
        let list = agenda::load(path);
        self.loads += 1;
        self.cache = Some((stamp, list.clone()));
        list
    }
}

impl Default for AgendaUi {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, started: false, form: Agendado { hour: 7, minute: 0, enabled: true, ..Default::default() }, time: "07:00".into(), note: String::new(), cache: None, loads: 0 }
    }
}

/// "7", "07:30", "7h30" → (hora, minuto).
pub(super) fn parse_time(text: &str) -> Option<(u8, u8)> {
    let t = text.trim().to_lowercase().replace('h', ":");
    let (h, m) = match t.split_once(':') {
        Some((h, m)) => (h.trim(), if m.trim().is_empty() { "0" } else { m.trim() }),
        None => (t.as_str(), "0"),
    };
    let (h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

impl Desktop {
    fn agenda_dir(&self) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path(""))
    }

    /// Liga a conferência e o carimbo de vida (uma vez) e dispara o que venceu.
    pub(super) fn poll_agenda(&mut self, ctx: &egui::Context) {
        if !self.agenda.started
            && let Some(dir) = self.agenda_dir()
        {
            self.agenda.started = true;
            agenda::start_heartbeat(dir.clone());
            let (tx, wake) = (self.agenda.tx.clone(), ctx.clone());
            let offset = crate::ledger::local_offset_secs();
            let _ = thread::Builder::new().name("agenda".into()).spawn(move || {
                loop {
                    for (thread, prompt, id) in agenda::collect(&dir, crate::threads::now_ms() as i64, offset) {
                        if tx.send(Msg::Fire(thread, prompt, id)).is_err() {
                            return;
                        }
                        wake.request_repaint();
                    }
                    std::thread::sleep(std::time::Duration::from_secs(20));
                }
            });
        }
        while let Ok(msg) = self.agenda.rx.try_recv() {
            match msg {
                Msg::Fire(thread, prompt, _id) => match self.thread_index(&thread) {
                    Some(index) if !self.runs.contains_key(&thread) => {
                        self.note_thread(index, "Pedido agendado disparado pelo Rizoma.".into());
                        self.dispatch_turn(ctx, index, prompt, Vec::new(), Vec::new());
                    }
                    Some(index) => self.note_thread(index, "Pedido agendado pulado: a conversa estava ocupada com outro turno.".into()),
                    None => {}
                },
                Msg::Synced(Err(error)) => self.agenda.note = error,
                Msg::Synced(Ok(())) => {}
            }
        }
    }

    fn sync_task(&self, ctx: &egui::Context, item: Agendado, remove: bool) {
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

    /// No painel Automações: os pedidos agendados da conversa aberta e o formulário para criar um.
    pub(super) fn agenda_section(&mut self, ui: &mut Ui) {
        let Some(thread) = self.current.clone() else { return };
        let Some(path) = self.agenda_dir().map(|d| d.join(agenda::FILE)) else { return };
        let ctx = ui.ctx().clone();
        section_title(ui, "Pedidos agendados desta conversa");
        // Arquivo pequeno e local (AppData): lido só com o painel aberto.
        let mut list = self.agenda.list(&path);
        let mut changed = false;
        let mut remove: Option<usize> = None;
        for (i, item) in list.iter_mut().enumerate().filter(|(_, a)| a.thread == thread) {
            ui.horizontal_wrapped(|ui| {
                let mut on = item.enabled;
                if ui.checkbox(&mut on, "").changed() {
                    item.enabled = on;
                    changed = true;
                    self.sync_task(&ctx, item.clone(), false);
                }
                ui.label(RichText::new(item.describe()).size(12.5).color(TEAL));
                ui.label(RichText::new(item.prompt.chars().take(80).collect::<String>()).size(12.5));
                if ui.small_button("Remover").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            let item = list.remove(i);
            self.sync_task(&ctx, item, true);
            changed = true;
        }
        let form = &mut self.agenda.form;
        if form.prompt.is_empty() && !self.composer.trim().is_empty() {
            form.prompt = self.composer.trim().to_owned();
        }
        ui.add(egui::TextEdit::multiline(&mut form.prompt).hint_text("O pedido que vai rodar sozinho nesta conversa").desired_rows(2).desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Horário").size(12.5).color(c_muted()));
            ui.add(egui::TextEdit::singleline(&mut self.agenda.time).desired_width(56.0));
            let mut repeat = form.every_minutes > 0;
            if ui.checkbox(&mut repeat, "Repetir a cada").changed() {
                form.every_minutes = if repeat { 60 } else { 0 };
            }
            if form.every_minutes > 0 {
                ui.add(egui::DragValue::new(&mut form.every_minutes).range(5..=1439).suffix(" min"));
            } else {
                ui.checkbox(&mut form.weekdays_only, "Só dias úteis");
            }
            ui.checkbox(&mut form.closed_too, "Rodar também com o app fechado").on_hover_text("Registra uma tarefa no Agendador do Windows (pasta Rizoma) que abre o Rizoma minimizado na hora marcada.");
        });
        let parsed = parse_time(&self.agenda.time);
        if parsed.is_none() {
            ui.label(RichText::new("Horário inválido: use 07:30 ou 7h30.").size(12.0).color(CORAL));
        }
        if let Some((h, m)) = parsed
            && !self.agenda.form.prompt.trim().is_empty()
            && mint_button(ui, Icon::Check, "Agendar").clicked()
        {
            let mut item = self.agenda.form.clone();
            item.id = format!("a{}", crate::threads::now_ms());
            item.thread = thread.clone();
            item.prompt = item.prompt.trim().to_owned();
            (item.hour, item.minute) = (h, m);
            // Repetição: a primeira roda depois do intervalo, não na hora.
            item.last_ms = if item.every_minutes > 0 { crate::threads::now_ms() as i64 } else { 0 };
            if item.every_minutes == 0 && agenda::due(&item, crate::threads::now_ms() as i64, crate::ledger::local_offset_secs()) {
                // Criado depois do horário de hoje: começa amanhã.
                item.last_ms = crate::threads::now_ms() as i64;
            }
            if item.closed_too {
                self.sync_task(&ctx, item.clone(), false);
            }
            list.push(item);
            changed = true;
            self.agenda.form.prompt.clear();
            self.notice("Pedido agendado.", false);
        }
        if changed {
            self.agenda.cache = None;
            if let Err(error) = agenda::save(&path, &list) {
                self.agenda.note = format!("Não consegui gravar a agenda: {error}");
            }
        }
        if !self.agenda.note.is_empty() {
            ui.label(RichText::new(&self.agenda.note).size(12.0).color(CORAL));
        }
        divider(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::{AgendaUi, parse_time};

    /// Defeito: o painel de pedidos agendados relia e reanalisava o arquivo a cada quadro.
    #[test]
    fn agenda_so_rele_o_arquivo_quando_ele_muda() {
        let dir = std::env::temp_dir().join(format!("rizoma-agenda-cache-{}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agenda.json");
        std::fs::write(&path, "[]").unwrap();
        let mut ui = AgendaUi::default();
        for _ in 0..20 {
            ui.list(&path);
        }
        assert_eq!(ui.loads, 1, "releu o arquivo a cada chamada");
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&path, "[ ]").unwrap();
        ui.list(&path);
        assert_eq!(ui.loads, 2, "não percebeu a mudança do arquivo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn horario_aceita_formatos_comuns_e_recusa_invalidos() {
        assert_eq!(parse_time("07:30"), Some((7, 30)));
        assert_eq!(parse_time("7h30"), Some((7, 30)));
        assert_eq!(parse_time("7h"), Some((7, 0)));
        assert_eq!(parse_time(" 19 "), Some((19, 0)));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("7:60"), None);
        assert_eq!(parse_time("amanhã"), None);
    }
}
