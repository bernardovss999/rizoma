//! Construção da janela principal: fontes, estilo e o estado inicial de `Desktop` (`Desktop::new`), mais o preparo
//! das capturas de tela (feature `preview`).

use super::*;

impl Desktop {
    pub(super) fn new(cc: &eframe::CreationContext<'_>, local: Result<Local>, pass_note: Option<String>) -> Self {
        let context = &cc.egui_ctx;
        install_fonts(context);
        context.set_theme(egui::ThemePreference::Light);
        // O tema salvo já na primeira pintura (o padrão agora é o escuro): sem piscar claro ao abrir.
        let tema_inicial = local.as_ref().ok().map(|l| crate::padroes::load(&l.data_path("padroes.json")).theme).unwrap_or_else(|| crate::tema::PADRAO.into());
        let escuro_inicial = crate::tema::escuro_para(&tema_inicial, context.system_theme() == Some(egui::Theme::Dark));
        crate::tema::definir_escuro(escuro_inicial);
        context.set_visuals(visuals_for(escuro_inicial));
        let mut style = (*context.style()).clone();
        // Densidade do t3code, pelos papéis da biblioteca (`estilo.rs`): controles de 28 px, texto de 14 px e 8×6 px
        // entre itens.
        style.spacing.interact_size.y = altura::CONTROLE;
        style.spacing.item_spacing = vec2(espaco::S, espaco::LINHA);
        style.spacing.button_padding = vec2(espaco::M - espaco::XXS, espaco::XS);
        style.spacing.menu_margin = Margin::same(espaco::LINHA as i8);
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(tipo::CORPO));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(tipo::CONTROLE));
        style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(tipo::META));
        style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(tipo::TITULO_SECAO));
        // Painéis, menus e recolhíveis do egui no ritmo do t3code (`duration-200`); sem animação, na hora.
        style.animation_time = if std::env::var_os("RIZOMA_SEM_ANIMACAO").is_some() { 0.0 } else { 0.2 };
        context.set_style(style);
        estilo::casca_do_t3(context); // ENCAIXE o-voz-ui: barras de rolagem finas e flutuantes, como as do T3.
        let feedback = local.as_ref().err().map(ToString::to_string).unwrap_or_default();
        let failed = local.is_err();
        let local = local.ok();
        if let Some(l) = &local { estado_da_interface::definir_base(l.data_path("")); } // ENCAIXE interface: estado de interface na pasta de dados
        // v0.1.0: se a janela travou ou caiu desde a última abertura, avisa onde (registro do vigia).
        let incident = local.as_ref().and_then(|l| crate::vigia::unseen_incident_parts(&l.data_path("")));
        let inventory = local.as_ref().and_then(|l| l.inventory().ok()).unwrap_or_default();
        let projects = local.as_ref().map(Local::projects).unwrap_or_default();
        let logos = ecosystem::load_logos(context);
        let harnesses = {
            let mut list = harness::catalog(&harness::Roots::from_env());
            if let Some(l) = &local {
                harness::apply_overrides(&mut list, &crate::padroes::load(&l.data_path("padroes.json")).exe_paths);
            }
            list
        };
        let mut threads = local
            .as_ref()
            .map(|l| crate::orquestracao::ponte::carregar(&l.data_path("harness-threads.json")))
            .unwrap_or_default();
        let keys = local.as_ref().and_then(|l| std::fs::read_to_string(l.data_path("atalhos.json")).ok()).map(|raw| crate::t3::atalhos::Custom::parse(&raw)).unwrap_or_default();
        for thread in &mut threads {
            thread.recover_interrupted();
        }
        let agents = local
            .as_ref()
            .map(|l| crate::agentes::load(&l.data_path("agentes.json")))
            .unwrap_or_default();
        let cwd = local.as_ref().map(|l| l.vault().display().to_string()).unwrap_or_default();
        let target = harnesses
            .iter()
            .find(|h| inicio::provider_of(&h.label).is_some())
            .map(|h| Target::Cli { label: h.label.clone() });
        let mut app = Self {
            local,
            inventory,
            page: Page::Home,
            query: String::new(),
            project: "rizoma".into(),
            projects,
            new_project: None,
            eco: None,
            eco_at: 0.0,
            eco_pick: None,
            logos,
            hits: None,
            mem_scope: 0,
            selected: None,
            harnesses,
            cli_models: Default::default(),
            grok_uso: None,
            avisos_vistos: Default::default(),
            provedores_versao: None,
            provedores_lendo: false,
            fontes: None,
            fontes_rx: None,
            fontes_wanted: true,
            fontes_last: -100.0,
            fontes_error: String::new(),
            codex_live: None,
            codex_rx: None,
            codex_at: -1000.0,
            codex_note: String::new(),
            usage_force: false,
            live_rx: None,
            live_note: String::new(),
            live_at: 0.0,
            acervo: None,
            acervo_rx: None,
            acervo_wanted: true,
            acervo_error: String::new(),
            acervo_filter: Filter { only_notes: true, ..Default::default() },
            acervo_group: Group::Folder,
            acervo_show: 40,
            threads,
            threads_dirty_at: None,
            atividade_pronta: false,
            agents,
            current: None,
            composer: String::new(),
            contexts: Vec::new(),
            ag: Default::default(),
            comp: Default::default(),
            target,
            edit: false,
            access: "read".into(),
            cwd,
            runs: HashMap::new(),
            t3: t3::T3State::with_keys(keys),
            ex: Default::default(),
            cb: Default::default(),
            of: Default::default(),
            agenda: Default::default(),
            rotinas: None,
            sent_at: None,
            motion_on: std::env::var_os("RIZOMA_SEM_ANIMACAO").is_none(),
            shown_page: Page::Home,
            forja: Default::default(), // ENCAIXE v021-bugs
            page_at: 0.0,
            nav_from: 0.0,
            nav_pos: 0.0,
            hits_at: 0.0,
            feedback_at: 0.0,
            feedback_fresh: true,
            phase: 0.0,
            last_frame: 0.0,
            draft: None,
            feedback,
            incident,
            failed,
            vault_ready: false,
            engine_version: None,
            pending: None,
            saving: false,
            isolated: std::env::var_os("RIZOMA_SESSOES_ISOLADAS").is_some(),
            entrada: None,
            #[cfg(feature = "preview")]
            screenshot: std::env::var_os("RIZOMA_PREVIEW").map(|path| captura_previa::Captura::new(path.into())),
            #[cfg(feature = "preview")]
            preview_send: std::env::var("RIZOMA_PREVIEW_SEND")
                .ok()
                .map(|text| (text, std::env::var("RIZOMA_PREVIEW_CWD").unwrap_or_default())),
            #[cfg(feature = "preview")]
            preview_ctx_uso: None,
        };
        app.motor_de_rotinas();
        app.start_watch(context);
        app.refresh_cli_models(context);
        app.reattach_runs(context);
        #[cfg(feature = "preview")]
        app.preview_setup();
        app.start(context, move |local| {
            let vault = local.vault_status().is_ok();
            let selected = pass_note
                .map(|path| -> Result<_> {
                    let mut note = local.vault_read(&path, 1)?;
                    note.title = note
                        .text
                        .lines()
                        .find_map(|line| line.trim().strip_prefix("# "))
                        .filter(|title| !title.is_empty())
                        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".md"))
                        .to_owned();
                    Ok(Selected { source: Source::Vault, note })
                })
                .transpose()?;
            let version = local
                .memory_status()
                .ok()
                .and_then(|status| status["version"].as_str().map(str::to_owned));
            Ok(Outcome::Status(vault, version, selected))
        });
        app
    }

    /// Cenas fixas para as capturas de tela da documentação (`--features preview`).
    #[cfg(feature = "preview")]
    fn preview_setup(&mut self) {
        let var = |name: &str| std::env::var(name).ok();
        match var("RIZOMA_PREVIEW_PAGE").as_deref() {
            Some("inicio") => self.page = Page::Home,
            Some("acervo") | Some("memoria") => self.page = Page::Memory,
            Some("grafo") | Some("modelos") => self.page = Page::Graph,
            Some("automacoes") => self.page = Page::Auto,
            Some("ias") | Some("uso") => self.page = Page::Apps,
            Some("configuracoes") => self.page = Page::Settings,
            // Configurações já rolada até a seção Voz (capturas do ditado).
            Some("voz") => self.abrir_secao_voz(),
            _ => {}
        }
        // v0.2.1: a métrica da página Uso nas capturas (custo, tokens ou limites).
        if let Some(m) = var("RIZOMA_PREVIEW_USO") {
            let i = match m.as_str() { "custo" => 0usize, "tokens" => 1, _ => 2 };
            self.preview_ctx_uso = Some(i);
        }
        if let Some(label) = var("RIZOMA_PREVIEW_PICK") {
            self.eco_pick = Some(Pick::Harness(label));
        }
        if let Some(id) = var("RIZOMA_PREVIEW_THREAD") {
            self.open_thread(&id);
        }
        if let Some(flags) = var("RIZOMA_PREVIEW_T3") {
            self.t3.diff_open = flags.contains("diff");
            self.t3.term_open = flags.contains("term");
            if flags.contains("paleta") {
                self.t3.open_palette();
            }
            // v0.2.2 (Opus B): capturas da conversa com os passos abertos e com a pílula do ditado.
            if flags.contains("passos") && let Some(i) = self.current.as_ref().and_then(|id| self.thread_index(id)) {
                let id = self.threads[i].id.clone();
                for at in 0..self.threads[i].messages.len() {
                    self.t3.open_groups.insert(format!("{id}#{at}"));
                }
            }
            if flags.contains("ditado") {
                self.ditado_de_previa();
            }
            self.ag.pending_open = if flags.contains("uso") {
                Some(agentico::Overlay::Uso)
            } else if flags.contains("auto") {
                Some(agentico::Overlay::Automacao)
            } else if flags.contains("anexo") {
                Some(agentico::Overlay::Anexo)
            } else {
                None
            };
        }
        if let Some(text) = var("RIZOMA_PREVIEW_COMPOSER") {
            self.ag.pending_text = Some(text);
        }
        if let Some(model) = var("RIZOMA_PREVIEW_MODEL") {
            self.t3.model = model;
        }
        if let Some(access) = var("RIZOMA_PREVIEW_ACCESS") {
            self.access = access;
        }
        // v0.2.2: um aviso (toast) na captura, para conferir o desenho.
        if let Some(texto) = var("RIZOMA_PREVIEW_AVISO") {
            self.notice(texto, false);
        }
    }

}
