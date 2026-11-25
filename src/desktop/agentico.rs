//! As funções agênticas do Início, no desenho do t3code: as janelas que abrem dentro do Início (Uso, Automação e
//! Anexo de contexto), a conta do Claude de cada thread, o uso ao vivo das assinaturas com a troca de modelo, os
//! menus `@` e `/` do compositor, a fila de mensagens, o raciocínio, a lista de tarefas, o medidor de contexto e o
//! desfazer de um turno pelo ponto de restauração.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code).
//! Origem de cada parte: `components/usage/UsageLimits.tsx` (grade rótulo · barra do que resta · renovação, com a
//! marca de ritmo), `chat/ThreadDetailsUsage.tsx` (medidor de contexto), `chat/ComposerCommandMenu.tsx` e
//! `useComposerMenuItems.ts` (menus `@` e `/`), `chat/ComposerQueuedMessages.tsx` (fila, com "enviar agora"),
//! `chat/TimelineWorkEntryRow.tsx` ("Pensando" / "Pensou"), `chat/TodoListCard.tsx` (plano do agente) e
//! `orchestration-v2/CheckpointService.ts` (desfazer o turno). A lógica sem interface fica em `crate::t3`.

use super::icones::{Icon, icon};
use super::inicio::plan_name;
use super::*;
use crate::contas::{self, Account};
use crate::t3::composer::{self, Trigger, TriggerKind};
use crate::t3::limits::{self, Window};
use crate::threads::{Message, Role};
use eframe::egui::{CornerRadius, Id, Key, LayerId, Modifiers, Order, Popup};
use std::collections::HashSet;
use std::sync::Arc;
mod conta_uso;
mod automacao;
mod anexo;
mod menus_compositor;
mod fila_mensagens;
mod trabalho_do_agente;
mod medidor_e_desfazer;
mod componentes;
pub(in crate::desktop) use componentes::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Overlay {
    Uso,
    Automacao,
    Anexo,
    Git,
    Captura,
    Projeto,
    Previa,
}

enum QueueAction {
    Edit(usize),
    SaveEdit,
    CancelEdit,
    Remove(usize),
    Send,
}

pub(super) enum UsageMsg {
    Status(String, contas::Status),
    Limits(String, std::result::Result<(Vec<Window>, String), String>),
    Files(String, Vec<String>),
}

#[derive(Clone, Debug)]
pub(super) struct MenuItem {
    label: String,
    detail: String,
    /// O texto que entra no compositor (`@caminho` ou `/comando `).
    insert: String,
    /// Comando sem argumento: roda na hora.
    run: Option<&'static str>,
    /// Menção de outra conversa: vira ficha, sem colar o título no texto.
    thread: Option<String>,
}

#[derive(Default)]
pub(super) struct Agentic {
    pub overlay: Option<Overlay>,
    overlay_at: f64,
    closing: Option<(Overlay, f64)>,
    pub accounts: Vec<Account>,
    /// A conta do Claude das threads novas.
    pub account: String,
    status: HashMap<String, contas::Status>,
    limits: HashMap<String, Vec<Window>>,
    limits_at: HashMap<String, f64>,
    limits_note: HashMap<String, String>,
    loading: HashSet<String>,
    channel: Option<(mpsc::Sender<UsageMsg>, mpsc::Receiver<UsageMsg>)>,
    pub(super) queue_edits: HashMap<String, (usize, String)>,
    queue_ready: HashSet<String>,
    files: HashMap<String, Arc<Vec<String>>>,
    files_loading: HashSet<String>,
    pub menu: Vec<MenuItem>,
    menu_index: usize,
    menu_trigger: Option<Trigger>,
    /// Esc fecha o menu até o texto mudar.
    menu_hidden_for: Option<String>,
    menu_at: f64,
    attach_tab: u8,
    attach_query: String,
    pub images: Vec<String>,
    /// Janelas do Windows que dá para capturar (`t3::captura_janela`), lidas em segundo plano ao pedir.
    janelas: Option<Vec<crate::t3::captura_janela::Janela>>,
    janela_ocupada: bool,
    /// Respostas em andamento às perguntas do agente, por conversa (`pergunta_view`).
    pub(super) ditado: super::ditado::Ditado,
    pub(super) perguntas_ui: HashMap<String, super::pergunta_view::Estado>,
    new_account: String,
    /// O formulário de conta nova está aberto.
    adding: bool,
    pub(in crate::desktop) seen: HashMap<String, f64>,
    seen_threads: HashSet<String>,
    revert_confirm: Option<String>,
    pub clip_rect: Option<Rect>,
    pub composer_rect: Option<Rect>,
    auto_bot: Option<String>,
    /// Janela a abrir no próximo quadro (capturas de tela).
    pub pending_open: Option<Overlay>,
    /// Texto a pôr no compositor, com o cursor no fim (capturas de tela).
    pub pending_text: Option<String>,
}

impl Agentic {
    #[cfg_attr(not(feature = "preview"), allow(dead_code))]
    /// Nenhuma leitura em andamento (as capturas esperam isso).
    pub fn idle(&self) -> bool {
        self.loading.is_empty() && self.files_loading.is_empty()
    }

    /// v0.2.1: as janelas de limite lidas de uma conta (`claude:<id>`), para a página Uso.
    pub(super) fn janelas_da_conta(&self, conta: &str) -> &[Window] {
        self.limits.get(conta).map(Vec::as_slice).unwrap_or(&[])
    }
    /// Quando a conta foi lida pela última vez (`ctx.input(|i| i.time)`).
    pub(super) fn conta_lida_em(&self, conta: &str) -> Option<f64> {
        self.limits_at.get(conta).copied()
    }
    /// A conta está sendo relida agora.
    pub(super) fn lendo_conta(&self, conta: &str) -> bool {
        self.loading.contains(conta)
    }

    /// O próximo reset de uso da conta, em segundos Unix. `None` sem janela futura.
    pub(super) fn reset_de_uso_ms(&self, conta: &str) -> Option<i64> {
        let agora = utc_now();
        self.limits.get(conta)?.iter().filter_map(|w| w.resets_at).filter(|t| *t > agora).min()
    }
}

pub(super) const COMPOSER_ID: &str = "t3-compositor";

fn utc_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Diferença entre o relógio local e o UTC, em segundos, arredondada ao minuto.
fn local_offset() -> i64 {
    let local = (super::t3::stamp_ms(&crate::local::now_stamp()) / 1000) as i64;
    ((local - utc_now()) as f64 / 60.0).round() as i64 * 60
}

/// Um carimbo local `aaaa-mm-dd hh:mm:ss` em segundos Unix.
fn stamp_epoch(stamp: &str) -> Option<i64> {
    let ms = super::t3::stamp_ms(stamp);
    (ms > 0).then(|| ms as i64 / 1000 - local_offset())
}

/// `18/11/2026 11:30` (o formato do uso do Codex) vira `2026-11-18 11:30:00`.
fn br_to_stamp(text: &str) -> Option<String> {
    let (date, time) = text.trim().split_once(' ')?;
    let mut parts = date.split('/');
    let (d, m, y) = (parts.next()?, parts.next()?, parts.next()?);
    Some(format!("{y}-{m:0>2}-{d:0>2} {time}:00"))
}

/// As janelas do Codex (lidas da conta) no formato comum.
fn codex_windows(codex: &fontes::Codex) -> Vec<Window> {
    let mut out = Vec::new();
    for (id, window) in [("primary", &codex.primary), ("secondary", &codex.secondary)] {
        if let Some(w) = window {
            let label = match w.minutes {
                Some(300) => "5 horas".to_string(),
                Some(10_080) => "Semana".to_string(),
                _ => capitalize(&fontes::window_name(w, "uso")),
            };
            out.push(Window { id: id.into(), label, used: w.pct, resets_at: br_to_stamp(&w.resets).and_then(|s| stamp_epoch(&s)), minutes: w.minutes });
        }
    }
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn is_claude(label: &str) -> bool {
    label == "Claude Code"
}

impl Desktop {
    // ------------------------------------------------------------------------------------------------------------
    // Estado, contas e uso
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Automação dentro do Início
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Anexo de contexto
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Linha do tempo: raciocínio, tarefas, contexto e desfazer
    // ------------------------------------------------------------------------------------------------------------

}

// ----------------------------------------------------------------------------------------------------------------
// Peças de desenho
// ----------------------------------------------------------------------------------------------------------------


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horario_do_codex_vira_carimbo() {
        assert_eq!(br_to_stamp("18/11/2026 11:30").as_deref(), Some("2026-11-18 11:30:00"));
        assert_eq!(br_to_stamp("1/2/2027 07:05").as_deref(), Some("2027-02-01 07:05:00"));
        assert_eq!(br_to_stamp(""), None);
    }

    #[test]
    fn janelas_do_codex_no_formato_comum() {
        let codex = fontes::Codex {
            plan: "plus".into(),
            primary: Some(fontes::Window { pct: 3.0, resets: "18/11/2026 11:30".into(), minutes: Some(300) }),
            secondary: Some(fontes::Window { pct: 20.0, resets: "25/11/2026 00:00".into(), minutes: Some(10_080) }),
            ..Default::default()
        };
        let w = codex_windows(&codex);
        assert_eq!(w.iter().map(|w| w.label.as_str()).collect::<Vec<_>>(), vec!["5 horas", "Semana"]);
        assert_eq!(limits::remaining(&w[1]), 80);
        assert!(w[0].resets_at.is_some());
        assert_eq!(w[1].resets_at.unwrap() - w[0].resets_at.unwrap(), (6 * 24 * 60 + 12 * 60 + 30) * 60, "a diferença entre as renovações é a do relógio");
    }

    #[test]
    fn proxima_execucao_em_palavras() {
        let now = "2026-11-18 08:30:00"; // quarta-feira
        assert_eq!(friendly_next("18/11/2026 12:30", now), "hoje, 12:30");
        assert_eq!(friendly_next("19/11/2026 10:00", now), "amanhã, 10:00");
        assert_eq!(friendly_next("20/11/2026 08:30", now), "sexta, 08:30");
        assert_eq!(friendly_next("23/11/2026 09:30", now), "segunda, 09:30");
        assert_eq!(friendly_next("30/11/2026 09:00", now), "30/11, 09:00");
        assert_eq!(friendly_next("", now), "—");
        assert_eq!(friendly_next("17/11/2026 09:00", now), "17/11/2026 09:00", "atrasada fica como veio");
    }

    #[test]
    fn caminho_curto_e_tempo_relativo() {
        assert_eq!(short_path("C:\\Users\\berrr\\Documents\\proj"), "…/Documents/proj");
        assert_eq!(short_path("C:/x"), "C:/x");
        assert_eq!(ago(12.0), "12 s");
        assert_eq!(ago(130.0), "2 min");
    }
}
