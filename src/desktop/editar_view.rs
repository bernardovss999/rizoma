//! "Editar daqui" na janela (lógica em `src/t3/editar.rs`): "Editar" na bolha do pedido põe o texto no compositor com
//! uma faixa "Editando o pedido N"; ao enviar, a conversa volta para antes dele (e a pasta, pelo ponto de restauração,
//! em segundo plano) e o pedido novo segue pelo envio normal. Esc ou "Cancelar" desistem.

use super::*;
use crate::t3::editar;

impl Desktop {
    /// Começa a editar o pedido `at` da conversa aberta.
    pub(super) fn start_edit(&mut self, at: usize) {
        let Some(index) = self.current.clone().and_then(|id| self.thread_index(&id)) else { return };
        let thread = &self.threads[index];
        let running = thread.running() || self.runs.contains_key(&thread.id);
        if !editar::can_edit(thread, at, running) {
            self.notice("Espere o turno terminar para editar um pedido.", true);
            return;
        }
        self.composer = thread.messages[at].text.clone();
        self.t3.editing = Some((thread.id.clone(), at));
        self.t3.focus_composer = true;
    }

    /// A faixa acima do compositor enquanto edita.
    pub(super) fn edit_banner(&mut self, ui: &mut Ui) {
        let Some((id, at)) = self.t3.editing.clone() else { return };
        if self.current.as_deref() != Some(id.as_str()) {
            // Trocou de conversa no meio da edição: o texto do pedido antigo não fica como rascunho fantasma da conversa
            // de onde saiu (o compositor já mostra o rascunho da conversa nova, que não é tocado).
            self.t3.editing = None;
            self.compositor_esquecer_rascunho(&id);
            return;
        }
        let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("Editando o pedido {}", at + 1), 13.0, c_ink()));
            ui.label(RichText::new("Ao enviar, a conversa volta para antes dele e os arquivos dos turnos seguintes são desfeitos.").size(12.5).color(c_muted()));
            if small_btn(ui, "Cancelar").clicked() {
                cancel = true;
            }
        });
        if cancel {
            self.t3.editing = None;
            self.composer.clear();
        }
        ui.add_space(4.0);
    }

    /// Antes do envio: se está editando, volta a conversa (e a pasta) para antes do pedido. Devolve `false` quando o
    /// envio não deve seguir: a edição não pôde ser feita (turno rodando, pasta compartilhada), e nada foi truncado nem
    /// salvo. Tudo se valida ANTES de cortar a conversa.
    pub(super) fn apply_edit(&mut self, ctx: &egui::Context) -> bool {
        let Some((id, at)) = self.t3.editing.clone() else { return true };
        let Some(index) = self.thread_index(&id) else {
            self.t3.editing = None;
            return true;
        };
        if self.runs.contains_key(&id) {
            self.notice("Espere o turno terminar para editar um pedido.", true);
            return false;
        }
        if !editar::can_edit(&self.threads[index], at, self.threads[index].running()) {
            self.t3.editing = None;
            self.notice("Esse pedido não pode mais ser editado.", true);
            return false;
        }
        let tem_ponto_de_restauracao = self.threads[index].messages.get(at + 1..).is_some_and(|resto| resto.iter().any(|m| m.role == crate::threads::Role::Agent && !m.checkpoint.is_empty()));
        if tem_ponto_de_restauracao
            && let Err(msg) = self.threads[index].pode_restaurar_arquivos(&self.threads)
        {
            self.notice(msg, true);
            return false;
        }
        self.t3.editing = None;
        let Some(rewind) = editar::rewind(&mut self.threads[index], at, &crate::local::now_stamp()) else { return false };
        self.save_threads();
        if let Some(point) = rewind.checkpoint {
            let cwd = self.threads[index].cwd.clone();
            // O git da pasta (pode estar no Drive) fica fora da thread da janela.
            self.background(ctx, move || crate::t3::checkpoint::restore(std::path::Path::new(&cwd), &point), |d, result| match result {
                Ok(_) => d.notice("Pedido editado: a pasta voltou para antes dos turnos seguintes.", false),
                Err(error) => d.notice(format!("Pedido editado, mas não desfiz os arquivos: {error}"), true),
            });
        }
        true
    }
}
