//! Liga os padrões gravados (`src/padroes.rs`) à janela: conversa nova nasce com eles, e cada escolha de modo,
//! acesso, esforço, conta ou modelo vira o padrão de todo o Rizoma, também depois de fechar e abrir.

use super::*;
use crate::padroes::{self, Padroes};

impl Desktop {
    fn padroes_path(&self) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path("padroes.json"))
    }

    /// Lê `padroes.json` uma vez (arquivo pequeno na pasta local do Rizoma).
    pub(super) fn padroes(&mut self) -> Padroes {
        if self.t3.padroes.is_none() {
            self.t3.padroes = Some(self.padroes_path().map(|p| padroes::load(&p)).unwrap_or_default());
        }
        self.t3.padroes.clone().unwrap_or_default()
    }

    /// Conversa nova (e a abertura do app): modo, acesso, esforço, conta e modelo salvos.
    pub(super) fn apply_padroes(&mut self) {
        if self.current.is_some() {
            return;
        }
        let p = self.padroes();
        self.t3.mode = p.mode.clone();
        self.t3.plan = p.mode == "plan";
        self.access = p.access.clone();
        self.edit = p.access != "read";
        self.t3.effort = p.effort.clone();
        if !p.account.is_empty() && self.ag.accounts.iter().any(|a| a.id == p.account) {
            self.ag.account = p.account.clone();
        }
        // O modelo depende do CLI; `resolve_model` completa quando o catálogo chega.
        self.t3.model.clear();
    }

    /// Nunca "Padrão do CLI": com o catálogo do CLI lido, escolhe um modelo de verdade e um esforço que ele aceita.
    pub(super) fn resolve_model(&mut self, cli: &str) {
        let Some(catalog) = self.t3.catalog(cli).cloned() else { return };
        let current = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c));
        if self.t3.model.is_empty() {
            let saved = self.padroes().models.get(cli).cloned();
            let ids: Vec<String> = catalog.models.iter().map(|m| m.id.clone()).collect();
            if let Some(model) = padroes::model_for(saved.as_deref(), catalog.default_model.as_deref(), &ids) {
                self.t3.model = model.clone();
                if let Some(i) = current {
                    self.threads[i].model = model;
                }
            }
        }
        let efforts = catalog.efforts_for((!self.t3.model.is_empty()).then_some(self.t3.model.as_str())).to_vec();
        let wanted = if self.t3.effort.is_empty() { self.padroes().effort } else { self.t3.effort.clone() };
        let effort = padroes::effort_for(&wanted, &efforts);
        if effort != self.t3.effort {
            self.t3.effort = effort.clone();
            if let Some(i) = current {
                self.threads[i].effort = effort;
            }
        }
    }

    /// Guarda a escolha atual como padrão de todo o Rizoma, fora da thread da janela.
    pub(super) fn remember_padroes(&mut self) {
        let mut p = self.padroes();
        if padroes::MODES.contains(&self.t3.mode.as_str()) {
            p.mode = self.t3.mode.clone();
        }
        if padroes::ACCESS.contains(&self.access.as_str()) {
            p.access = self.access.clone();
        }
        if !self.t3.effort.is_empty() {
            p.effort = self.t3.effort.clone();
        }
        p.account = self.ag.account.clone();
        let cli = self
            .current
            .as_ref()
            .and_then(|c| self.threads.iter().find(|t| &t.id == c))
            .map(|t| t.target.clone())
            .or_else(|| self.target.clone());
        if let Some(Target::Cli { label } | Target::Agent { cli: label, .. }) = cli
            && !self.t3.model.is_empty()
        {
            p.models.insert(label, self.t3.model.clone());
        }
        let p = p.normalized();
        if self.t3.padroes.as_ref() == Some(&p) {
            return;
        }
        self.t3.padroes = Some(p.clone());
        if let Some(path) = self.padroes_path() {
            thread::spawn(move || {
                let _ = padroes::save(&path, &p);
            });
        }
    }
}

impl Desktop {
    /// O modo de aparência salvo (`light`, `dark` ou `system`).
    pub(super) fn theme_mode(&mut self) -> String {
        self.padroes();
        self.t3.padroes.as_ref().map(|p| p.theme.clone()).unwrap_or_else(|| "light".into())
    }

    /// Põe no egui a paleta que vale agora; só mexe quando o tema muda (o sistema pode mudar com o app aberto).
    pub(super) fn apply_theme(&mut self, ctx: &egui::Context) {
        let mode = self.theme_mode();
        let system_dark = ctx.system_theme() == Some(egui::Theme::Dark);
        let dark = crate::tema::escuro_para(&mode, system_dark);
        if dark != crate::tema::escuro() {
            crate::tema::definir_escuro(dark);
            ctx.set_visuals(visuals_for(dark));
        }
    }

    /// Escolhe a aparência, grava em `padroes.json` fora da thread da janela e aplica já.
    pub(super) fn set_theme(&mut self, mode: &str) {
        let mut p = self.padroes();
        p.theme = crate::tema::normalizar(mode).to_owned();
        self.save_padroes(p);
    }

    /// Grava os padrões inteiros (normalizados) e guarda na memória; usado pela tela Configurações.
    pub(super) fn save_padroes(&mut self, p: Padroes) {
        let p = p.normalized();
        if self.t3.padroes.as_ref() == Some(&p) {
            return;
        }
        self.t3.padroes = Some(p.clone());
        if let Some(path) = self.padroes_path() {
            thread::spawn(move || {
                let _ = padroes::save(&path, &p);
            });
        }
    }
}
