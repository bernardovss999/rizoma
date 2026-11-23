//! Atalhos padrão do T3 (`keybindings.ts`) que a lista configurável não executava: terminal dividir/novo/fechar,
//! painel direito, prévia, foco do compositor, seletores de modelo e modo, buscar na conversa e abrir no editor.
//! As condições `when` (`terminalFocus`, `previewFocus`…) seguem `t3::keys::when_matches`.
use super::*;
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
];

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
        c
    }

    /// Resolve e executa o atalho padrão apertado. Roda antes da lista configurável (consome a tecla).
    pub(super) fn atalhos_extra(&mut self, ctx: &egui::Context) {
        if self.t3.keys_capture.is_some() || self.t3.palette.is_some() {
            return;
        }
        let contexto = self.contexto_de_atalhos(ctx);
        let mut achado: Option<&'static str> = None;
        ctx.input_mut(|i| {
            for b in DEFAULTS.iter().rev() {
                if !COMANDOS.contains(&b.command) || !keys::when_matches(b.when, &contexto) {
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
            _ => {}
        }
    }
}
