//! Ações sobre uma conversa: passar para outro agente, bifurcar, marcar e pedir título.

use super::*;

impl Desktop {
    /// Passa a conversa para outro agente: a próxima mensagem leva a seleção do histórico (`handoff`). A sessão do
    /// provedor anterior não é retomada; modelo e esforço voltam ao padrão do novo destino.
    pub(in crate::desktop) fn handoff_to(&mut self, index: usize, target: crate::threads::Target) {
        let id = self.threads[index].id.clone();
        if self.runs.contains_key(&id) {
            self.notice("Espere o turno atual terminar para passar a conversa.", true);
            return;
        }
        if self.threads[index].target == target {
            return;
        }
        let from = self.threads[index].target.label().to_owned();
        let to = target.label().to_owned();
        let text = crate::handoff::build(&self.threads[index], &from, &to, crate::handoff::BUDGET);
        let thread = &mut self.threads[index];
        thread.target = target;
        thread.session = None;
        thread.model.clear();
        thread.effort.clear();
        thread.account.clear();
        if !text.is_empty() {
            thread.notice_next = if thread.notice_next.is_empty() { text } else { format!("{}\n\n{text}", thread.notice_next) };
        }
        thread.messages.push(Message {
            role: Role::Note,
            text: format!("Conversa passada de {from} para {to}. A próxima mensagem leva o pedido original e as mensagens recentes."),
            ok: Some(true),
            at: crate::local::now_stamp(),
            ..Default::default()
        });
        self.t3.model.clear();
        self.t3.effort.clear();
        self.save_threads();
        self.t3.focus_composer = true;
    }
    // ------------------------------------------------------------------------------------------------------------
    // Bifurcar, fixar e arquivar
    // ------------------------------------------------------------------------------------------------------------

    /// Bifurca a conversa `index` a partir da mensagem `at` e abre a nova (`Thread::fork_at`).
    pub(in crate::desktop) fn fork_thread(&mut self, index: usize, at: usize) {
        let id = format!("t{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id());
        let Some(fork) = self.threads[index].fork_at(at, id.clone(), &crate::local::now_stamp()) else {
            self.notice("Espere o turno terminar para bifurcar a conversa.", true);
            return;
        };
        self.threads.push(fork);
        self.current = Some(id);
        self.save_threads();
        self.t3.focus_composer = true;
        self.notice("Conversa bifurcada. A original continua como estava.", false);
    }

    /// Fixa, desafixa, arquiva ou desarquiva a conversa `id` (`fixar`, `desafixar`, `arquivar`, `desarquivar`).
    pub(in crate::desktop) fn mark_thread(&mut self, id: &str, what: &str) {
        let Some(thread) = self.threads.iter_mut().find(|t| t.id == id) else { return };
        match what {
            "fixar" => thread.pinned = true,
            "desafixar" => thread.pinned = false,
            "arquivar" => {
                thread.archived = true;
                thread.pinned = false;
            }
            "desarquivar" => thread.archived = false,
            _ => return,
        }
        if what == "arquivar" && self.current.as_deref() == Some(id) {
            self.current = None;
        }
        self.save_threads();
    }

    // ------------------------------------------------------------------------------------------------------------
    // Título por código
    // ------------------------------------------------------------------------------------------------------------

    /// Dá à thread o título tirado do primeiro pedido (`textgen::derive_title`), sem IA nem espera: é uma função pura.
    /// Não grava: o envio grava a conversa já com a mensagem (nunca vazia).
    pub(in crate::desktop) fn request_title(&mut self, _ctx: &egui::Context, index: usize, message: &str) {
        if self.threads[index].titled || message.trim().chars().count() < 12 {
            return;
        }
        if let Some(title) = textgen::derive_title(message)
            && accept_title(&self.threads[index], &title)
        {
            self.threads[index].title = title;
            self.threads[index].titled = true;
        }
    }
}
