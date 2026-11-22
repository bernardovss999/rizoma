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
        self.t3.mcp = p.mcp;
        if !p.account.is_empty() && self.ag.accounts.iter().any(|a| a.id == p.account) {
            self.ag.account = p.account.clone();
        }
        if !p.default_target.is_empty() && self.harnesses.iter().any(|h| h.label == p.default_target) {
            self.target = Some(Target::Cli { label: p.default_target.clone() });
        }
        // O modelo depende do CLI; `resolve_model` completa quando o catálogo chega.
        self.t3.model.clear();
    }

    /// Nunca "Padrão do CLI": com o catálogo do CLI lido, escolhe um modelo de verdade e um esforço que ele aceita.
    pub(super) fn resolve_model(&mut self, cli: &str) {
        let Some(catalog) = self.t3.catalog(cli).cloned() else { return };
        let current = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c));
        let saved = self.padroes().models.get(cli).cloned();
        let ids: Vec<String> = catalog.models.iter().map(|m| m.id.clone()).collect();
        if let Some(model) = padroes::modelo_ao_trocar_de_agente(&self.t3.model, saved.as_deref(), catalog.default_model.as_deref(), &ids) {
            if model != self.t3.model {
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
        p.mcp = self.t3.mcp;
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

impl Desktop {
    /// Aviso do Windows se as chaves das Configurações deixam; a janela em primeiro plano só avisa se pedido.
    pub(super) fn avisar(&mut self, ctx: &egui::Context, tipo: crate::avisos::Tipo, conversa: &str) {
        let prefs = self.padroes();
        let (sistema, som, no_app) = super::ajustes::nucleo::canais_do_aviso(&prefs.extras.modo_notificacao, prefs.extras.avisos_no_app);
        if !sistema && !som && !no_app {
            return;
        }
        let config = prefs.notify;
        let focused = ctx.input(|i| i.focused);
        if !config.decide(tipo, focused) {
            return;
        }
        let texto = crate::avisos::texto(tipo, conversa);
        if sistema {
            crate::avisos::enviar(texto.clone());
        }
        if no_app {
            self.notice(texto, matches!(tipo, crate::avisos::Tipo::Falhou));
        }
        if som {
            tocar_som_do_aviso();
        }
    }

    /// Avisa uma vez por pedido de aprovação novo de qualquer conversa em andamento.
    pub(super) fn poll_avisos(&mut self, ctx: &egui::Context) {
        let mut novos = Vec::new();
        for (id, run) in &self.runs {
            let Some(approval) = run.session.as_ref().and_then(|s| s.approval()) else { continue };
            let chave = format!("{id}/{}", approval.id);
            if self.avisos_vistos.insert(chave) {
                novos.push(id.clone());
            }
        }
        for id in novos {
            let titulo = self.threads.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default();
            self.avisar(ctx, crate::avisos::Tipo::Aprovacao, &titulo);
        }
    }
}

/// Som do modo "só som" / "aviso e som". Fora dos testes, o som do Windows; nos testes não abre processo.
fn tocar_som_do_aviso() {
    #[cfg(not(test))]
    {
        std::thread::spawn(|| {
            let mut command = std::process::Command::new("powershell");
            command.args(["-NoProfile", "-NonInteractive", "-Command", "[System.Media.SystemSounds]::Asterisk.Play()"]);
            let _ = crate::local::hidden(&mut command).status();
        });
    }
}

impl Desktop {
    /// Lê `--version` de cada CLI instalado em segundo plano, uma vez por abertura das Configurações.
    pub(super) fn read_provider_versions(&mut self, ctx: &egui::Context) {
        if self.provedores_versao.is_some() || self.provedores_lendo {
            return;
        }
        self.provedores_lendo = true;
        let exes: Vec<(String, PathBuf)> = self
            .harnesses
            .iter()
            .filter_map(|h| match &h.delivery {
                harness::Delivery::Cli { exe, .. } => Some((h.label.clone(), exe.clone())),
                _ => None,
            })
            .collect();
        self.background(ctx, move || exes.into_iter().map(|(label, exe)| (label, harness::version_of(&exe))).collect::<HashMap<_, _>>(), |d, found| {
            d.provedores_versao = Some(found);
            d.provedores_lendo = false;
        });
    }

    /// Relê os executáveis (com os caminhos escolhidos à mão) fora da thread da janela e pede as versões de novo.
    pub(super) fn reload_harnesses(&mut self, ctx: &egui::Context, overrides: std::collections::BTreeMap<String, String>) {
        self.provedores_versao = None;
        self.background(ctx, move || {
            let mut list = harness::catalog(&harness::Roots::from_env(), Local::openbot_exe().is_some());
            harness::apply_overrides(&mut list, &overrides);
            list
        }, |d, list| d.harnesses = list);
    }

    /// A conta lida de cada CLI (a leitura das fontes roda em segundo plano), sem rodar nada na janela.
    pub(super) fn provider_account(&self, cli: &str) -> String {
        let Some(fontes) = &self.fontes else { return "lendo…".into() };
        let subs = &fontes.subs;
        let known = match cli {
            "Claude Code" => subs.claude.is_some(),
            "Codex CLI" => subs.codex.is_some(),
            "Grok CLI" => subs.grok.is_some(),
            "OpenCode CLI" => subs.opencode.is_some(),
            "Hermes Agent" => subs.hermes.is_some(),
            _ => return "o Rizoma não lê a conta deste CLI".into(),
        };
        if known { "conta lida neste computador".into() } else { "nenhuma conta lida".into() }
    }
}
