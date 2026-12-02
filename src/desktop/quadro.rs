//! O quadro da janela principal: o que `Desktop::update` roda a cada pintura, em quatro passos (preparar o relógio e o
//! movimento, sondar o que chegou em segundo plano, desenhar cabeçalho, página e rodapé, e as janelas por cima).

use super::*;

impl Desktop {
    pub(super) fn frame(&mut self, ctx: &egui::Context) {
        let now = self.preparar_quadro(ctx);
        self.sondar_quadro(ctx, now);
        if self.entrada.as_ref().is_some_and(|e| e.cobre_o_app()) { return; } // ENCAIXE abertura v0.1.9: nada do app por baixo.
        self.desenhar_quadro(ctx, now);
        self.janelas_do_quadro(ctx);
        #[cfg(feature = "preview")]
        self.captura_do_quadro(ctx, now);
    }

    /// Relógio, tema, avisos, troca de página e o movimento do quadro; devolve o instante dele.
    fn preparar_quadro(&mut self, ctx: &egui::Context) -> f64 {
        self.comp.consumiu = false;
        let now = ctx.input(|input| input.time);
        self.apply_theme(ctx);
        // A abertura fica por cima de tudo e segura teclado e cliques; o resto do quadro (dados, Início) segue por baixo.
        self.quadro_entrada(ctx, now);
        self.poll_avisos(ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.page = Page::Settings;
        }
        self.report_thread_save_error();
        if self.page != self.shown_page {
            // v0.1.6: trocar de tela vira a página na direção do capítulo (`movimento::folha`).
            movimento::virar(ctx, movimento::capitulo(self.shown_page), movimento::capitulo(self.page));
            self.nav_from = self.nav_pos;
            self.page_at = now;
            self.shown_page = self.page;
            if self.page != Page::Home {
                self.forja.fechar(); // ENCAIXE v021-bugs: trocar de aba sai das telas de PRs e issues.
            }
        }
        if self.feedback_fresh {
            self.feedback_at = now;
            self.feedback_fresh = false;
            // v0.2.2: o retorno de uma ação vira o aviso do vídeo (pílula branca no pé da janela).
            visual::avisar(ctx, &self.feedback, self.failed, now);
        }
        // Capturas: o aviso de `RIZOMA_PREVIEW_AVISO` fica inteiro na tela até a foto (a página demora a assentar).
        #[cfg(feature = "preview")]
        if let Ok(texto) = std::env::var("RIZOMA_PREVIEW_AVISO") {
            visual::avisar(ctx, &texto, false, now - 1.0);
        }
        visual::mostrar_aviso_do_app(ctx);
        // v0.1.6: o movimento liga ou não neste quadro: a variável de ambiente (ou os testes), o Windows pedindo menos
        // movimento e a chave "Reduzir movimento" (`movimento::preferencia`).
        let mexe = movimento::preferencia(ctx, self.motion_on, self.t3.padroes.as_ref().is_some_and(|p| p.reduzir_movimento));
        // Nenhum efeito decorativo contínuo: o do Início sem conversa pedia um quadro a cada 50 ms sem desenhar nada
        // (sobra da onda do cabeçalho). Os sinais vivos de `movimento` pedem os próprios quadros só enquanto aparecem.
        let ambient = false;
        if ambient {
            self.phase += (now - self.last_frame).clamp(0.0, 0.1) as f32;
        }
        self.last_frame = now;
        motion::store(
            ctx,
            Motion {
                on: mexe,
                ambient,
                now,
                enter: if mexe { ease_out_cubic(progress(now, self.page_at, 0.42)) } else { 1.0 },
                phase: self.phase,
            },
        );
        if mexe {
            // Sem o `live_at`: cada arquivo vigiado que mudava forçava 1,6 s de quadros no app inteiro (com um CLI
            // rodando por fora, sem parar). O selo "ao vivo" pede os próprios quadros quando está na tela.
            let latest = [self.page_at, self.feedback_at, self.hits_at, self.sent_at.unwrap_or(0.0)].into_iter().fold(0.0, f64::max);
            if now - latest < 1.6 {
                ctx.request_repaint();
            }
        }
        // Sem foco e sem animação, ainda acorda a cada 5 s para os relógios e as sessões.
        ctx.request_repaint_after(Duration::from_secs(5));
        now
    }

    /// Recolhe o que as leituras em segundo plano trouxeram e aplica os pedidos de captura (`RIZOMA_PREVIEW_*`).
    fn sondar_quadro(&mut self, ctx: &egui::Context, now: f64) {
        use crate::vigia::stage;
        stage("poll");
        self.poll(ctx);
        stage("poll_live");
        self.poll_live(ctx, now);
        stage("poll_runs");
        self.poll_runs(ctx, now);
        self.soltar_gravacao(ctx); // ENCAIXE interface: o rascunho pendente grava mesmo com o compositor fora da tela
        stage("poll_agentic");
        self.poll_agentic(ctx, now);
        stage("poll_extras");
        self.poll_extras(ctx, now);
        stage("poll_cerebro");
        self.poll_cerebro(ctx, now);
        stage("poll_oficina");
        self.poll_oficina(ctx, now);
        self.poll_project_titles(ctx);
        stage("poll_agenda");
        self.poll_agenda(ctx);
        stage("poll_changes");
        #[cfg(feature = "preview")]
        if let Some(i) = self.preview_ctx_uso.take() {
            ctx.data_mut(|d| d.insert_persisted(egui::Id::new("uso-metrica"), i));
        }
        // v0.2.1: as telas de PRs e Issues nas capturas (`RIZOMA_PREVIEW_FORJA=prs|issues`), uma vez.
        if let Ok(qual) = std::env::var("RIZOMA_PREVIEW_FORJA") {
            // SAFETY: lida e apagada uma vez, na thread da interface.
            unsafe { std::env::remove_var("RIZOMA_PREVIEW_FORJA") };
            let tela = if qual == "issues" { paineis::Tela::Issues } else { paineis::Tela::Prs };
            self.abrir_forja(ctx, tela);
        }
        #[cfg(feature = "preview")]
        if self.fontes.is_some()
            && let Some((text, cwd)) = self.preview_send.take()
        {
            self.cwd = cwd;
            self.composer = text;
            self.target = Some(Target::Cli { label: "Claude Code".into() });
            self.send(ctx);
        }
    }

    /// Cabeçalho, rodapé, faixa de gravura e página, cada tela como uma folha do ateliê (`atelier.rs`).
    fn desenhar_quadro(&mut self, ctx: &egui::Context, now: f64) {
        use crate::vigia::stage;
        // v0.1.6: o papel com grão vai uma vez para a janela inteira, no fundo; cabeçalho, rodapé, faixa e página ficam
        // sobre ele, sem fundo próprio.
        if self.page == Page::Home { entrada::papel_do_inicio(ctx) } else { atelier::folha(ctx) } // ENCAIXE abertura v0.1.9: Início sem o grão da abertura.
        stage("cabecalho");
        egui::TopBottomPanel::top("header").show_separator_line(false).frame(atelier::sobre_o_papel()).show(ctx, |ui| self.header(ui));
        // A história (`../HISTORIA.md`): depois do cabeçalho, onde a aba pode ter mudado, o livro escolhe o capítulo da
        // folha; o título da página e a legenda do rodapé leem dele.
        let conversa = self.current.as_deref();
        // A busca (paleta) e as janelas de Uso, Automações, Git e projeto só abrem por cima do Início.
        let por_cima = match self.page {
            Page::Home if self.t3.palette.is_some() => Some(atelier::Capitulo::Olhar),
            Page::Home => self.ag.overlay.and_then(atelier::capitulo_da_janela),
            _ => None,
        };
        atelier::virar_pagina(
            ctx,
            atelier::Momento {
                agora: now,
                pagina: atelier::capitulo_da_pagina(self.page, conversa.is_some()),
                por_cima,
                conversa: conversa.map(egui::Id::new),
                trabalhando: conversa.is_some_and(|id| self.runs.contains_key(id)),
                rodando: !self.runs.is_empty(),
                gesto: ctx.input(|i| !i.events.is_empty()),
            },
        );
        stage("rodape");
        // Barra de estado discreta (o t3code não tem faixa escura embaixo): 11,5 px, cinza, borda fina em cima.
        egui::TopBottomPanel::bottom("footer")
            .frame(atelier::sobre_o_papel().inner_margin(Margin::symmetric(20, 4))) // v0.2.1: o ponto do Vault na linha da marca.
            .show(ctx, |ui| self.footer(ui));
        // A faixa de gravura na base de toda folha, entre a página e o rodapé; respira só no Início em repouso, e a raiz
        // dela cresce com as conversas guardadas.
        let respiro = atelier::respiro(&motion::get(ctx));
        let conversas = self.threads.len();
        egui::TopBottomPanel::bottom("gravura")
            .exact_height(atelier::altura_da_faixa(ctx.screen_rect().height()))
            .resizable(false)
            .show_separator_line(false)
            .frame(atelier::sobre_o_papel())
            .show(ctx, |ui| if self.page != Page::Home { atelier::faixa(ui, respiro, conversas) }); // ENCAIXE abertura v0.1.9: sem a oficina da abertura no Início.
        stage("pagina");
        egui::CentralPanel::default().frame(atelier::sobre_o_papel()).show(ctx, |ui| {
            let scroll = egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink([false, false]);
            #[cfg(feature = "preview")]
            let scroll = match std::env::var("RIZOMA_PREVIEW_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
                Some(offset) => scroll.vertical_scroll_offset(offset),
                None => scroll,
            };
            if self.page == Page::Home {
                // O Início ocupa a tela inteira, com painéis próprios, sem a rolagem da página.
                stage("inicio");
                self.home(ui);
                return;
            }
            if self.page == Page::Auto {
                // v0.2.1: Bots e automações tem lista e detalhe, cada um com a sua rolagem (a página Workflows do T3).
                stage("automacoes");
                self.cabecalho_da_pagina(ui);
                self.automations(ui);
                return;
            }
            // v0.2.1: a barra da página (migalha e controles) fica presa no alto, fora da rolagem, como no T3.
            self.cabecalho_da_pagina(ui);
            scroll.suave(ui, self.page as u8).show(ui, |ui| {
                match self.page {
                    Page::Home => {}
                    Page::Graph => { stage("grafo"); self.graph_page(ui) }
                    Page::Memory => { stage("memoria"); self.memoria_page(ui) }
                    Page::Auto => { stage("automacoes"); self.automations(ui) }
                    Page::Apps => { stage("apps"); self.apps(ui) }
                    Page::Settings => { stage("configuracoes"); self.settings_page(ui) }
                }
                // O `pb-12` do WorkspacePageContainer e a gravura no espaço que sobrou.
                ui.add_space(espaco::XXL + espaco::L);
                pagina::gravura_do_fim(ui);
            });
        });
    }

    /// Janelas por cima da página: diálogos, agenda e o indicador do ditado.
    fn janelas_do_quadro(&mut self, ctx: &egui::Context) {
        use crate::vigia::stage;
        stage("dialogos");
        self.write_dialog(ctx);
        self.project_dialog(ctx);
        self.janelas_da_agenda(ctx); // ENCAIXE automacoes: editor e confirmação das tarefas agendadas.
        self.ditado_quadro(ctx); // ENCAIXE o-voz-ui: ditado a cada quadro (atalho, Esc, captura, indicador global).
    }

    /// Captura de tela do modo `preview`: espera a janela assentar, pede a foto, grava e fecha.
    #[cfg(feature = "preview")]
    fn captura_do_quadro(&mut self, ctx: &egui::Context, now: f64) {
        if let Some(captura) = &mut self.screenshot {
            let env = |name: &str| std::env::var(name).ok().and_then(|value| value.parse::<f64>().ok());
            if let Some(screen) = ctx.input(|input| {
                input.events.iter().find_map(|event| {
                    if let egui::Event::Screenshot { image, .. } = event { Some(image.clone()) } else { None }
                })
            }) {
                if let Err(error) = captura_previa::salvar(&captura.destino, screen.width() as u32, screen.height() as u32, screen.as_raw()) {
                    eprintln!("Captura de tela: {error}");
                    std::process::exit(1);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                let ready = self.pending.is_none()
                    && self.fontes.is_some()
                    && self.fontes_rx.is_none()
                    && self.runs.is_empty()
                    && self.preview_send.is_none()
                    && self.ag.pending_open.is_none()
                    && self.ag.idle()
                    && (self.page != Page::Memory || self.acervo.is_some());
                let wait = env("RIZOMA_PREVIEW_WAIT").unwrap_or(1.8);
                let deadline = env("RIZOMA_PREVIEW_MAX").unwrap_or(captura_previa::PRAZO_PADRAO);
                match captura.decidir(now, ready, wait, deadline) {
                    captura_previa::Passo::Pedir => ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default())),
                    captura_previa::Passo::Esperar => ctx.request_repaint_after(Duration::from_millis(100)),
                    captura_previa::Passo::Desistir => {
                        eprintln!("Captura de tela: o quadro não chegou depois de {} pedidos.", captura_previa::PEDIDOS_MAX);
                        std::process::exit(2);
                    }
                }
            }
        }
    }
}
