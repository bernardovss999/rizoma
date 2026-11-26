//! Atalhos padrão do T3 (`keybindings.ts`) que a lista configurável não executava: terminal dividir/novo/fechar,
//! painel direito, prévia, foco do compositor, seletores de modelo e modo, buscar na conversa e abrir no editor.
//! As condições `when` (`terminalFocus`, `previewFocus`…) seguem `t3::keys::when_matches`.
use super::*;
use eframe::egui::{Key, Modifiers};
use crate::t3::keys::{self, DEFAULTS};
use std::collections::HashSet;
use std::path::Path;

/// Comandos que este módulo executa.
pub(super) const COMANDOS: &[&str] = &[
    "terminal.split",
    "terminal.splitVertical",
    "terminal.new",
    "terminal.close",
    "composer.focus",
    "composer.effort",
    "composer.mode",
    "composer.sendAlternate",
    "modelPicker.toggle",
    "usage.period.day",
    "usage.period.week",
    "usage.period.month",
    "usage.period.quarter",
    "modelPicker.previousProvider",
    "modelPicker.nextProvider",
    "chat.find",
    "rightPanel.toggle",
    "rightPanel.close",
    "preview.toggle",
    "preview.refresh",
    "preview.focusUrl",
    "preview.zoomIn",
    "preview.zoomOut",
    "preview.resetZoom",
    "editor.openFavorite",
    "projectSearch.toggle",
    "composer.stash",
    "composer.sendAndNewThread",
    "composer.sendBackground",
    "composer.workspace",
    "composer.branch",
    "composer.previousWorktree",
    "thread.steerQueuedMessage",
    "thread.editQueuedMessage",
    "thread.settle",
    "thread.undo",
    "threadPanel.toggle",
    "rightPanel.new",
    "pullRequest.copyNumber",
];

const ID_SELETOR_ABERTO: &str = "t3-seletor-de-modelo-aberto";

/// O seletor de modelo chama isto a cada quadro em que está aberto: avisa que está aberto e devolve o modelo
/// escolhido por `mod+1`…`mod+9` (índice na lista visível), como `modelPicker.jump.N` do T3.
pub(super) fn no_seletor_de_modelos(ctx: &egui::Context, quantos: usize) -> Option<usize> {
    let quadro = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(ID_SELETOR_ABERTO), quadro));
    let mut achado = None;
    ctx.input_mut(|i| {
        for (n, tecla) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() {
            if n < quantos && super::atalhos::consumir_exato(i, Modifiers::COMMAND, tecla) {
                achado = Some(n);
                break;
            }
        }
    });
    achado
}

/// O seletor de modelo está aberto neste quadro (ou no anterior).
pub(super) fn seletor_aberto(ctx: &egui::Context) -> bool {
    let agora = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(egui::Id::new(ID_SELETOR_ABERTO))).is_some_and(|q| agora <= q + 2)
}

/// O número de PR de um endereço (`…/pull/123`) ou de um `#123`.
pub(super) fn numero_do_pr(texto: &str) -> Option<u64> {
    let t = texto.trim().trim_end_matches('/');
    t.rsplit(['/', '#']).next()?.parse().ok()
}

const ID_TERMINAL_FOCADO: &str = "t3-terminal-focado";

/// A tela do terminal avisa se está com o foco (lido no quadro seguinte).
pub(super) fn marcar_terminal_focado(ctx: &egui::Context, focado: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(ID_TERMINAL_FOCADO), focado));
}

pub(super) fn terminal_focado(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(ID_TERMINAL_FOCADO))).unwrap_or(false)
}

/// Um pedido de abrir um menu do compositor (`modelo` ou `modo`); quem desenha o botão consome.
pub(super) fn pedir(ctx: &egui::Context, nome: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(("t3-pedido-menu", nome.to_owned())), true));
}

pub(super) fn pedido(ctx: &egui::Context, nome: &str) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new(("t3-pedido-menu", nome.to_owned())))).unwrap_or(false)
}

impl Desktop {
    /// Os contextos ligados agora, para as condições `when` dos atalhos.
    pub(super) fn contexto_de_atalhos(&self, ctx: &egui::Context) -> HashSet<&'static str> {
        let mut c: HashSet<&'static str> = HashSet::new();
        c.insert("isDesktop");
        let terminal = self.t3.term_open && terminal_focado(ctx);
        if terminal {
            c.insert("terminalFocus");
        }
        if self.t3.diff_open {
            c.insert("rightPanelOpen");
            let aba: Option<super::paineis::AbaDireita> = ctx.data(|d| d.get_temp(egui::Id::new("t3-aba-direita")));
            if aba == Some(super::paineis::AbaDireita::Previa) && !ctx.wants_keyboard_input() {
                c.insert("previewFocus");
            }
        }
        if self.current.as_deref().is_some_and(|id| self.runs.contains_key(id)) {
            c.insert("turnRunning");
        }
        if ctx.memory(|m| m.has_focus(egui::Id::new(super::agentico::COMPOSER_ID))) {
            c.insert("composerFocus");
        }
        if ctx.wants_keyboard_input() {
            c.insert("editableFocus");
        }
        // T3 #30644: sem texto nem anexo, e sem editar mensagem da fila nem responder pergunta.
        let editando = self.current.as_ref().is_some_and(|id| self.ag.queue_edits.contains_key(id) || self.ag.perguntas_ui.contains_key(id));
        if self.composer.trim().is_empty() && self.ag.images.is_empty() && !editando {
            c.insert("composerEmpty");
        }
        if self.current.is_none() {
            c.insert("draftThreadRoute");
        }
        if matches!(self.page, Page::Apps) && !ctx.wants_keyboard_input() {
            c.insert("usagePageOpen");
        }
        if seletor_aberto(ctx) {
            c.insert("modelPickerOpen");
        }
        c
    }

    /// Resolve e executa o atalho padrão apertado. Roda antes da lista configurável (consome a tecla).
    pub(super) fn atalhos_extra(&mut self, ctx: &egui::Context) {
        self.atalhos_filtrados(ctx, false);
    }

    /// Na página de uso só valem as teclas `usage.*` (a página não roda o resto).
    pub(super) fn atalhos_do_uso(&mut self, ctx: &egui::Context) {
        self.atalhos_filtrados(ctx, true);
    }

    fn atalhos_filtrados(&mut self, ctx: &egui::Context, so_uso: bool) {
        if self.t3.keys_capture.is_some() || self.t3.palette.is_some() {
            return;
        }
        let contexto = self.contexto_de_atalhos(ctx);
        let mut achado: Option<&'static str> = None;
        ctx.input_mut(|i| {
            for b in DEFAULTS.iter().rev() {
                if !COMANDOS.contains(&b.command) || (so_uso && !b.command.starts_with("usage.")) || !keys::when_matches(b.when, &contexto) {
                    continue;
                }
                let Some((mods, tecla)) = keys::parse_shortcut(b.key).and_then(|s| super::atalhos::egui_binding(&s)) else { continue };
                if super::atalhos::consumir_exato(i, mods, tecla) {
                    achado = Some(b.command);
                    break;
                }
            }
        });
        if let Some(comando) = achado {
            self.executar_atalho(ctx, comando);
            ctx.request_repaint();
        }
    }

    /// A pasta da conversa aberta (ou a pasta atual).
    fn pasta_do_atalho(&self) -> String {
        self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)).map(|t| t.cwd.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| self.cwd.clone())
    }

    /// `modelPicker.previousProvider/nextProvider`: passa para o CLI vizinho (na conversa nova; conversa existente mantém o dela).
    fn trocar_provedor(&mut self, proximo: bool) {
        if self.current.is_some() {
            return;
        }
        let clis: Vec<String> = self.harnesses.iter().filter(|h| matches!(h.delivery, crate::harness::Delivery::Cli { .. })).map(|h| h.label.clone()).collect();
        if clis.is_empty() {
            return;
        }
        let atual = match &self.target {
            Some(Target::Cli { label }) => clis.iter().position(|l| l == label).unwrap_or(0),
            _ => 0,
        };
        let n = clis.len();
        let novo = if proximo { (atual + 1) % n } else { (atual + n - 1) % n };
        self.target = Some(Target::Cli { label: clis[novo].clone() });
        self.t3.model.clear();
    }

    pub(super) fn executar_atalho(&mut self, ctx: &egui::Context, comando: &str) {
        let pasta = self.pasta_do_atalho();
        match comando {
            "terminal.split" | "terminal.splitVertical" => {
                self.t3.term_open = true;
                self.t3.abas.alternar_divisao(&pasta);
            }
            "terminal.new" => {
                self.t3.term_open = true;
                self.t3.abas.add(&pasta);
            }
            "terminal.close" => {
                let ativa = self.t3.abas.active;
                self.t3.abas.close(ativa);
                if self.t3.abas.tabs.is_empty() {
                    self.t3.term_open = false;
                }
            }
            "composer.focus" => self.t3.focus_composer = true,
            "composer.effort" | "modelPicker.toggle" => pedir(ctx, "modelo"),
            "composer.mode" => {
                let novo = if self.t3.mode == "plan" { "create" } else { "plan" };
                self.set_mode(novo);
            }
            "composer.sendAlternate" => {
                if let Some(index) = self.current.as_deref().and_then(|id| self.thread_index(id)) {
                    self.steer_turn(index);
                }
            }
            "modelPicker.previousProvider" | "modelPicker.nextProvider" => self.trocar_provedor(comando == "modelPicker.nextProvider"),
            "usage.period.day" => self.ex.period = 0,
            "usage.period.week" => self.ex.period = 1,
            "usage.period.month" => self.ex.period = 2,
            "usage.period.quarter" => self.ex.period = 3,
            "chat.find" => self.t3.busca.0 = true,
            "rightPanel.toggle" => self.t3.diff_open = !self.t3.diff_open,
            "rightPanel.close" => self.t3.diff_open = false,
            "preview.toggle" => {
                let id = egui::Id::new("t3-aba-direita");
                let na_previa = self.t3.diff_open && ctx.data(|d| d.get_temp::<super::paineis::AbaDireita>(id)) == Some(super::paineis::AbaDireita::Previa);
                if na_previa {
                    self.t3.diff_open = false;
                } else {
                    self.t3.diff_open = true;
                    ctx.data_mut(|d| d.insert_temp(id, super::paineis::AbaDireita::Previa));
                }
            }
            "preview.refresh" | "preview.focusUrl" | "preview.zoomIn" | "preview.zoomOut" | "preview.resetZoom" => {
                super::paineis::comando_da_previa(ctx, &pasta, comando.trim_start_matches("preview."));
            }
            "editor.openFavorite" => super::paineis::abrir_no_sistema(Path::new(&pasta)),
            "projectSearch.toggle" => self.t3.palette = Some(super::t3::Palette { query: "?".into(), index: 0, focus: true }),
            "composer.stash" => {
                if self.composer.trim().is_empty() {
                    self.stash_restore(0);
                } else {
                    self.stash_save();
                }
            }
            "composer.sendAndNewThread" | "composer.sendBackground" => {
                self.send(ctx);
                self.run_action(ctx, super::t3::Action::NewThread);
            }
            "composer.workspace" => self.t3.new_worktree = !self.t3.new_worktree,
            "composer.branch" | "composer.previousWorktree" => {
                self.t3.diff_open = true;
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), super::paineis::AbaDireita::Git));
            }
            "thread.steerQueuedMessage" => {
                if let Some(index) = self.current.as_deref().and_then(|id| self.thread_index(id))
                    && self.runs.contains_key(&self.threads[index].id)
                {
                    // Com uma edição aberta na fila, os atalhos de fila não mexem nela.
                    if self.conferir_edicao_da_fila(index).is_some() {
                        self.notice("Salve ou cancele a edição da fila antes de orientar.", true);
                        return;
                    }
                    let Some(item) = self.threads[index].take_next_queued() else { return };
                    self.composer = item.text;
                    self.steer_turn(index);
                    self.save_threads();
                }
            }
            "thread.editQueuedMessage" => {
                if let Some(index) = self.current.as_deref().and_then(|id| self.thread_index(id))
                    && self.conferir_edicao_da_fila(index).is_none()
                    && let Some(item) = self.threads[index].queue.pop()
                {
                    self.composer = item.text;
                    self.t3.focus_composer = true;
                    self.save_threads();
                }
            }
            "thread.settle" => {
                if let Some(id) = self.current.clone() {
                    self.apply_mark(ctx, &[id], "concluir");
                }
            }
            "thread.undo" => self.undo_last(ctx),
            "threadPanel.toggle" => self.t3.diff_open = !self.t3.diff_open,
            "rightPanel.new" => {
                let id = egui::Id::new("t3-aba-direita");
                let atual = ctx.data(|d| d.get_temp::<super::paineis::AbaDireita>(id)).unwrap_or_default();
                let todas = super::paineis::AbaDireita::TODAS;
                let pos = todas.iter().position(|a| *a == atual).unwrap_or(0);
                ctx.data_mut(|d| d.insert_temp(id, todas[(pos + 1) % todas.len()]));
            }
            "pullRequest.copyNumber" => {
                let numero = self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)).and_then(|t| numero_do_pr(&t.watch_pr));
                match numero {
                    Some(n) => {
                        ctx.copy_text(n.to_string());
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-ultimo-copiado"), n.to_string()));
                    }
                    None => self.notice("Esta conversa não tem pull request.", true),
                }
            }
            _ => {}
        }
    }
}
