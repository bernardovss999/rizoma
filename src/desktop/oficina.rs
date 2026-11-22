//! v0.0.12, a oficina do Início: configuração por projeto, prévia do site em celular, tablet e desktop, e o GitHub
//! depois do PR (acompanhar a CI acordando o agente quando falha, issues e guia de revisão).

use super::agentico::{Overlay, divider, mint_button, outline_button, section_title};
use super::icones::Icon;
use super::*;
mod acompanhar;
mod previa_do_site;
mod github;
use crate::gitops::{Check, Issue};
use crate::projetos::{Config, Configs};
use crate::threads::{Message, Role};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// A CI é conferida a cada 2 minutos, como no t3code.
const CHECK_EVERY: f64 = 120.0;

pub(super) enum Msg {
    Preview(String, std::result::Result<Vec<(String, PathBuf)>, String>),
    InteractivePreviewError(String, String),
    PreviewUrl(String, String),
    /// Resultado da checagem de pasta: caminho e se existe.
    Dir(String, bool),
    Checks(String, std::result::Result<(String, Vec<Check>), String>),
    FixLog(String, Vec<Check>, String),
    Issues(std::result::Result<Vec<Issue>, String>),
    Issue(std::result::Result<Issue, String>),
    Guide(std::result::Result<Vec<Stop>, String>),
    /// v0.1.0: revisão do PR (revisões e comentários) e o resultado de aprovar ou integrar.
    Review(std::result::Result<crate::gitops::PrReview, String>),
    ReviewAction(std::result::Result<String, String>),
}

pub(super) use crate::textgen::Stop;

#[derive(Default)]
struct Preview {
    thread: String,
    url: String,
    shots: Vec<(String, PathBuf)>,
    textures: Vec<egui::TextureHandle>,
    busy: bool,
    note: String,
}

pub(super) struct Oficina {
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    pub configs: Option<Configs>,
    editing: Option<(String, Config, String)>,
    preview: Preview,
    checking: HashSet<String>,
    next_check: HashMap<String, f64>,
    issues: Option<Vec<Issue>>,
    issues_busy: bool,
    guide: Vec<Stop>,
    guide_busy: bool,
    note: String,
    review: Option<crate::gitops::PrReview>,
    review_busy: bool,
    /// Integrar pede um segundo clique: guarda até quando o botão de confirmar vale.
    merge_armed_until: f64,
    /// Pastas já conferidas (no Drive, `is_dir` pode levar segundos: só em segundo plano). Ver `dir_exists`.
    dir_ok: HashMap<String, bool>,
    dir_want: Option<String>,
    dir_probing: bool,
    /// Para pedir um quadro quando `dir_exists` deixa uma conferência pendente.
    wake: Option<egui::Context>,
}

impl Default for Oficina {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            configs: None,
            editing: None,
            preview: Preview::default(),
            checking: HashSet::new(),
            next_check: HashMap::new(),
            issues: None,
            issues_busy: false,
            guide: Vec::new(),
            guide_busy: false,
            note: String::new(),
            review: None,
            review_busy: false,
            merge_armed_until: 0.0,
            dir_ok: HashMap::new(),
            dir_want: None,
            dir_probing: false,
            wake: None,
        }
    }
}

/// O que fazer com o resultado de uma conferência da CI.
#[derive(Debug, PartialEq)]
pub(super) enum CiOutcome {
    /// O PR fechou ou foi integrado: para de acompanhar.
    Stop(String),
    /// Falhas novas (nomes), para avisar e, se pedido, corrigir.
    Failed(Vec<Check>),
    /// Tudo passou (uma vez por PR).
    Passed,
    Nothing,
}

pub(super) fn ci_outcome(state: &str, checks: &[Check], seen: &[String]) -> CiOutcome {
    if matches!(state, "MERGED" | "CLOSED") {
        return CiOutcome::Stop(if state == "MERGED" { "integrado".into() } else { "fechado".into() });
    }
    let fresh: Vec<Check> = checks.iter().filter(|c| c.bucket == "fail" && !seen.contains(&c.name)).cloned().collect();
    if !fresh.is_empty() {
        return CiOutcome::Failed(fresh);
    }
    let finished = !checks.is_empty() && checks.iter().all(|c| matches!(c.bucket.as_str(), "pass" | "skipping"));
    if finished && !seen.iter().any(|s| s == "__passou__") {
        return CiOutcome::Passed;
    }
    CiOutcome::Nothing
}

fn load_texture(ctx: &egui::Context, name: &str, path: &Path) -> Option<egui::TextureHandle> {
    let img = image::open(path).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(format!("previa-{name}"), color, egui::TextureOptions::LINEAR))
}

impl Desktop {
    fn configs_path(&self) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path("projetos-config.json"))
    }

    /// Se a pasta existe, sem tocar o disco na thread da janela: `None` enquanto a conferência (em segundo plano) não
    /// voltou. O resultado fica guardado; `poll_oficina` dispara a conferência pedida aqui.
    pub(super) fn dir_exists(&mut self, path: &str) -> Option<bool> {
        if let Some(known) = self.of.dir_ok.get(path) {
            return Some(*known);
        }
        self.of.dir_want = Some(path.to_owned());
        if let Some(ctx) = &self.of.wake {
            ctx.request_repaint();
        }
        None
    }

    pub(super) fn project_config(&self, id: &str) -> Config {
        self.of.configs.as_ref().and_then(|c| c.get(id)).cloned().unwrap_or_default()
    }

    /// As configurações do projeto escolhido passam para a tela da conversa nova.
    pub(super) fn apply_project_defaults(&mut self) {
        if self.current.is_some() {
            return;
        }
        // Primeiro os padrões de todo o Rizoma; a configuração do projeto, se houver, vence.
        self.apply_padroes();
        let cfg = self.project_config(&self.project);
        if !cfg.cwd.is_empty() && self.dir_exists(&cfg.cwd) == Some(true) {
            self.cwd = cfg.cwd.clone();
        }
        if !cfg.target.is_empty() && self.harnesses.iter().any(|h| h.label == cfg.target) {
            self.target = Some(Target::Cli { label: cfg.target.clone() });
        }
        if !cfg.model.is_empty() {
            self.t3.model = cfg.model.clone();
        }
        if !cfg.effort.is_empty() {
            self.t3.effort = cfg.effort.clone();
        }
        if !cfg.account.is_empty() {
            self.ag.account = cfg.account.clone();
        }
        if let Some(mcp) = cfg.mcp {
            self.t3.mcp = mcp;
        }
        if !cfg.verify_command.is_empty() {
            self.t3.new_verify_command = cfg.verify_command.clone();
        }
    }

    pub(super) fn note_thread(&mut self, index: usize, text: String) {
        self.threads[index].messages.push(Message { role: Role::Note, text, ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
        self.save_threads();
    }

    // ------------------------------------------------------------------------------------------------------------
    // Configuração por projeto
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn open_project_settings(&mut self, ctx: &egui::Context, id: &str) {
        let cfg = self.project_config(id);
        let draft = if cfg.verify_command.is_empty() { String::new() } else { serde_json::to_string(&cfg.verify_command).unwrap_or_default() };
        self.of.editing = Some((id.to_owned(), cfg, draft));
        self.of.note.clear();
        self.open_overlay(ctx, Overlay::Projeto);
    }

    pub(super) fn project_body(&mut self, ui: &mut Ui) {
        let Some((id, mut cfg, mut draft)) = self.of.editing.take() else {
            ui.label("Escolha um projeto.");
            return;
        };
        let title = self.projects.iter().find(|p| p.id == id).map(|p| p.title.clone()).unwrap_or_else(|| id.clone());
        // Capítulo VIII da história, a oficina: a gravura em faixa no topo do projeto.
        crate::desktop::gravuras::faixa(ui, crate::desktop::gravuras::Placa::Oficina);
        ui.label(RichText::new(format!("Vale para as conversas novas de “{title}”. As instruções valem em todo turno das conversas do projeto.")).size(12.5).color(c_muted()));
        divider(ui);
        section_title(ui, "Instruções fixas para o agente");
        ui.add(egui::TextEdit::multiline(&mut cfg.instructions).hint_text("Ex.: Use Tailwind e HTML semântico. Textos em pt-BR. Não mexa em /legado.").desired_rows(5).desired_width(f32::INFINITY));
        section_title(ui, "Verificação padrão (array JSON)");
        ui.add(egui::TextEdit::singleline(&mut draft).hint_text("[\"npm\",\"test\"]").desired_width(f32::INFINITY));
        let parsed = crate::verify::parse_command(&draft);
        if let Err(error) = &parsed {
            ui.label(RichText::new(error).size(12.0).color(c_perigo()));
        }
        divider(ui);
        egui::Grid::new("projeto-grade").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            ui.label("Destino");
            let clis: Vec<String> = self.harnesses.iter().filter(|h| super::inicio::provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
            egui::ComboBox::from_id_salt("projeto-destino").selected_text(if cfg.target.is_empty() { "Sem padrão".to_owned() } else { cfg.target.clone() }).show_ui(ui, |ui| {
                ui.selectable_value(&mut cfg.target, String::new(), "Sem padrão");
                for cli in clis {
                    ui.selectable_value(&mut cfg.target, cli.clone(), cli);
                }
            });
            ui.end_row();
            ui.label("Modelo");
            ui.add(egui::TextEdit::singleline(&mut cfg.model).hint_text("vazio = padrão do CLI (ex.: claude-sonnet-5-5)").desired_width(320.0));
            ui.end_row();
            ui.label("Esforço");
            egui::ComboBox::from_id_salt("projeto-esforco").selected_text(if cfg.effort.is_empty() { "Padrão".to_owned() } else { cfg.effort.clone() }).show_ui(ui, |ui| {
                for e in ["", "low", "medium", "high", "xhigh", "max"] {
                    ui.selectable_value(&mut cfg.effort, e.to_owned(), if e.is_empty() { "Padrão" } else { e });
                }
            });
            ui.end_row();
            ui.label("Conta do Claude");
            egui::ComboBox::from_id_salt("projeto-conta").selected_text(self.ag.accounts.iter().find(|a| a.id == cfg.account).map(|a| a.name.clone()).unwrap_or_else(|| "A escolhida na tela".into())).show_ui(ui, |ui| {
                ui.selectable_value(&mut cfg.account, String::new(), "A escolhida na tela");
                for a in self.ag.accounts.clone() {
                    ui.selectable_value(&mut cfg.account, a.id.clone(), a.name);
                }
            });
            ui.end_row();
            ui.label("MCP do Claude");
            let mut mcp = cfg.mcp.unwrap_or(true);
            if ui.checkbox(&mut mcp, "Carregar os MCP do usuário").changed() {
                cfg.mcp = Some(mcp);
            }
            ui.end_row();
            ui.label("Pasta de trabalho");
            ui.add(egui::TextEdit::singleline(&mut cfg.cwd).hint_text("C:\\caminho\\do\\projeto").desired_width(320.0));
            ui.end_row();
            ui.label("Prévia do site");
            ui.add(egui::TextEdit::singleline(&mut cfg.preview_url).hint_text("vazio = index.html da pasta; ou http://localhost:3000").desired_width(320.0));
            ui.end_row();
        });
        ui.add_space(8.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if parsed.is_ok() && mint_button(ui, Icon::Check, "Salvar").clicked() {
                cfg.verify_command = parsed.clone().unwrap_or_default();
                let path = self.configs_path();
                let configs = self.of.configs.get_or_insert_with(Configs::new);
                configs.insert(id.clone(), cfg.clone());
                // A pasta pode ter sido criada ou trocada: confere de novo.
                self.of.dir_ok.remove(&cfg.cwd);
                match path.map(|p| crate::projetos::save(&p, configs)) {
                    Some(Ok(())) | None => {
                        self.notice(format!("Configuração de “{title}” salva."), false);
                        self.apply_project_defaults();
                        close = true;
                    }
                    Some(Err(error)) => self.of.note = error,
                }
            }
            if !cfg.cwd.is_empty() && self.dir_exists(&cfg.cwd) == Some(false) {
                ui.label(RichText::new("Essa pasta não existe.").size(12.0).color(c_perigo()));
            }
        });
        if !self.of.note.is_empty() {
            ui.label(RichText::new(&self.of.note).size(12.5).color(c_perigo()));
        }
        if close {
            self.close_overlay(ui.ctx());
        } else {
            self.of.editing = Some((id, cfg, draft));
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Prévia do site
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // GitHub depois do PR: acompanhar a CI, issues e guia de revisão (no painel Commit e PR)
    // ------------------------------------------------------------------------------------------------------------

}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, bucket: &str) -> Check {
        Check { name: name.into(), bucket: bucket.into(), link: String::new() }
    }

    #[test]
    fn ci_avisa_cada_falha_uma_vez_e_para_quando_o_pr_fecha() {
        assert_eq!(ci_outcome("MERGED", &[], &[]), CiOutcome::Stop("integrado".into()));
        assert_eq!(ci_outcome("CLOSED", &[check("t", "fail")], &[]), CiOutcome::Stop("fechado".into()));
        let checks = [check("testes", "fail"), check("lint", "pass"), check("deploy", "pending")];
        assert_eq!(ci_outcome("OPEN", &checks, &[]), CiOutcome::Failed(vec![check("testes", "fail")]));
        assert_eq!(ci_outcome("OPEN", &checks, &["testes".into()]), CiOutcome::Nothing, "a mesma falha não avisa de novo");
        let ok = [check("testes", "pass"), check("lint", "skipping")];
        assert_eq!(ci_outcome("OPEN", &ok, &["testes".into()]), CiOutcome::Passed);
        assert_eq!(ci_outcome("OPEN", &ok, &["__passou__".into()]), CiOutcome::Nothing, "passou avisa uma vez");
        assert_eq!(ci_outcome("OPEN", &[check("x", "pending")], &[]), CiOutcome::Nothing);
        assert_eq!(ci_outcome("OPEN", &[], &[]), CiOutcome::Nothing, "sem checagens ainda");
    }
}
