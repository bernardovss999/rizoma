//! O compositor da conversa do T3: o cartão com o campo de texto, as pílulas de modo, acesso e modelo, as permissões e o
//! envio (`Desktop::t3_composer`).

use super::*;

impl Desktop {
    // ------------------------------------------------------------------------------------------------------------
    // Conversa
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn t3_composer(&mut self, ui: &mut Ui, current: Option<usize>) {
        let fixed = current.map(|i| self.threads[i].target.clone());
        let target = fixed.clone().or_else(|| self.target.clone());
        let running = current.is_some_and(|i| self.runs.contains_key(&self.threads[i].id));
        let cli_label = match &target {
            Some(Target::Cli { label }) => Some(label.clone()),
            Some(Target::Agent { cli, .. }) => Some(cli.clone()),
            _ => None,
        };
        let is_cli = cli_label.is_some();
        let supports_approval = match cli_label.as_deref() {
            Some("Claude Code") => true,
            Some("Codex CLI") => !self.isolated,
            _ => false,
        };
        let can_steer = current.and_then(|index| self.runs.get(&self.threads[index].id))
            .and_then(|run| run.session.as_ref()).is_some_and(|s| s.can_steer());
        // v0.1.6, capítulo I ("a página assenta, a pílula respira"): na conversa nova, depois que a página assenta, a
        // borda do compositor respira duas vezes e para; escrever para na hora (`movimento::respiro`).
        let respiro = movimento::respiro(ui.ctx(), Id::new("t3-compositor-respiro"), self.page_at, current.is_none() && self.composer.trim().is_empty());
        // v0.2.2: o cartão do vídeo (q_017–023): fundo do cartão, contorno finíssimo, raio 18 e brilho no canto.
        let composer_rect = moldura_do_compositor(respiro)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if !self.contexts.is_empty() {
                    self.context_chips(ui);
                    ui.add_space(4.0);
                }
                self.compositor_faixa(ui);
                if let Some(index) = current {
                    self.pergunta_painel(ui, index);
                }
                self.related_ui(ui);
                // v0.2.2: o texto do vídeo; @ arquivos, $ habilidades e / comandos continuam (e aparecem no menu ao digitar).
                let mut hint = dica_do_compositor(target.as_ref().filter(|_| running).map(|t| t.label()), target.is_some());
                if can_steer && let Some(destino) = &target {
                    hint = format!("{} está trabalhando… Enter direciona, Ctrl+Enter põe na fila", destino.label());
                }
                self.edit_banner(ui);
                self.chips_do_compositor(ui);
                let picked = self.menu_keys(ui);
                self.historico_do_compositor(ui, current); // ENCAIXE automacoes: seta para cima lembra só o que a pessoa digitou.
                // v0.1.6: o campo cresce e encolhe em altura animada, como o campo de chat de referência (ease-out curto
                // enquanto se digita, mola ao limpar), em vez de saltar linhas inteiras (`movimento::altura_animada`).
                let edit = movimento::altura_animada(ui, Id::new("t3-compositor-altura"), |ui| self.compositor_campo(ui, &hint));
                if self.t3.focus_composer && self.t3.palette.is_none() {
                    edit.request_focus();
                    self.t3.focus_composer = false;
                }
                let menu_open = !self.ag.menu.is_empty() || picked.is_some();
                self.composer_menu(ui, &edit, picked);
                self.compositor_menu_habilidade(ui, &edit);
                self.recursos_do_compositor(ui, &edit, menu_open);
                self.ditado_indicador(ui); // ENCAIXE o-voz-ui: a prévia ao vivo do ditado fica abaixo do campo, como no T3.
                let (apertou_enter, shift, ctrl, alt) = ui.input(|i| (i.key_pressed(Key::Enter), i.modifiers.shift, i.modifiers.command, i.modifiers.alt));
                let intencao = crate::t3::editor_rico::intencao_de_envio(apertou_enter, shift, ctrl, alt, running, current.is_none());
                let enter = !menu_open && edit.has_focus() && intencao.is_some();
                ui.add_space(espaco::S);
                // Os seletores mostram ícone e nome. Em janela estreita encolhem por etapas (modo, acesso e conta viram
                // só ícone; depois agente e modelo), medindo a linha no quadro anterior: assim o clipe e o microfone
                // nunca cobrem um seletor (janela de 1024 px com o diff aberto).
                let need_full_id = Id::new("t3-compositor-precisa");
                let need_mid_id = Id::new("t3-compositor-precisa-1");
                let need_full: f32 = ui.data(|d| d.get_temp(need_full_id)).unwrap_or(0.0);
                let need_mid: f32 = ui.data(|d| d.get_temp(need_mid_id)).unwrap_or(0.0);
                let nivel = nivel_compacto(ui.available_width(), need_full, need_mid);
                let compact = nivel >= 1;
                ui.data_mut(|d| {
                    d.insert_temp(Id::new(NIVEL_COMPACTO), nivel);
                    d.insert_temp(Id::new("t3-compacto"), nivel >= 2);
                    d.insert_temp(Id::new(super::t3::botoes::ECONOMIA).with(1u8), 0.0f32);
                    d.insert_temp(Id::new(super::t3::botoes::ECONOMIA).with(2u8), 0.0f32);
                });
                ui.horizontal(|ui| {
                    ui.set_min_height(LINHA);
                    let row_left = ui.cursor().min.x;
                    // Vídeo: 12 px entre os chips (8 no app). O mesmo em todos os níveis: com 4 no compacto, a estimativa da
                    // linha cheia errava por 4 px × chips, a linha alternava entre os níveis a cada quadro e cada troca
                    // descartava o quadro (a seleção e o "Copiar" da resposta se perdiam).
                    ui.spacing_mut().item_spacing.x = espaco::S;
                    // Destino: CLI ou bot. Clicável também numa conversa aberta: aí o menu passa a conversa para outro agente.
                    let label = target.as_ref().map(|t| t.label().to_owned()).unwrap_or_else(|| "Escolher agente".into());
                    let lead = target.as_ref().map(|t| Lead::Logo(target_logo(t))).unwrap_or(Lead::Icon(Icon::Bot));
                    let pill = chip_do_agente(ui, lead, &label);
                    if fixed.is_none() {
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(290.0);
                            grupo_menu(ui, "Agentes de código");
                            for destino in destinos_do_seletor(&self.harnesses) {
                                let on = matches!(&self.target, Some(Target::Cli { label }) if *label == destino.texto);
                                let logo = crate::ecosystem::harness_logo(&destino.texto);
                                if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &destino.texto, "", on, destino.enabled).clicked() {
                                    self.target = Some(Target::Cli { label: destino.texto });
                                    self.t3.model.clear();
                                    self.t3.effort.clear();
                                    ui.close();
                                }
                            }
                            ui.separator();
                            grupo_menu(ui, "Agentes do Rizoma");
                            for agent in self.agents.clone() {
                                let on = matches!(&self.target, Some(Target::Agent { id, .. }) if *id == agent.id);
                                let logo = crate::ecosystem::harness_logo(&agent.cli);
                                if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &agent.name, &agent.cli, on, true).clicked() {
                                    self.target = Some(Target::Agent { id: agent.id, name: agent.name, cli: agent.cli });
                                    self.t3.model.clear();
                                    self.t3.effort.clear();
                                    ui.close();
                                }
                            }
                            if item_menu(ui, &self.logos, Some(Lead::Icon(Icon::Plus)), "Criar agente do Rizoma…", "", false, true).clicked() {
                                self.t3.agent_draft = true;
                                if self.t3.agent_cli.is_empty() {
                                    self.t3.agent_cli = "Claude Code".into();
                                }
                                ui.close();
                            }
                        });
                    } else if let Some(index) = current {
                        // Trocar de provedor no meio da conversa, levando o histórico (o handoff do t3code).
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(300.0);
                            grupo_menu(ui, "Passar a conversa para…");
                            ui.label(RichText::new("A próxima mensagem leva o pedido original e as mensagens recentes.").size(12.0).color(c_muted()));
                            let mut pick = None;
                            for destino in destinos_do_seletor(&self.harnesses) {
                                let on = matches!(&self.threads[index].target, Target::Cli { label } if *label == destino.texto);
                                let logo = crate::ecosystem::harness_logo(&destino.texto);
                                if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &destino.texto, "", on, destino.enabled && !on).clicked() {
                                    pick = Some(Target::Cli { label: destino.texto });
                                }
                            }
                            if !self.agents.is_empty() {
                                ui.separator();
                                for agent in self.agents.clone() {
                                    let on = matches!(&self.threads[index].target, Target::Agent { id, .. } if *id == agent.id);
                                    let logo = crate::ecosystem::harness_logo(&agent.cli);
                                    if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &agent.name, &agent.cli, on, !on).clicked() {
                                        pick = Some(Target::Agent { id: agent.id, name: agent.name, cli: agent.cli });
                                    }
                                }
                            }
                            if let Some(target) = pick {
                                self.handoff_to(index, target);
                                ui.close();
                            }
                        });
                    }
                    if is_cli {
                        let cli = cli_label.clone().unwrap_or_default();
                        self.ensure_catalog(ui.ctx(), &cli);
                        self.resolve_model(&cli);
                        let catalog = self.t3.catalogs.get(&cli).cloned();
                        let model_label = if self.t3.model.is_empty() {
                            catalog
                                .as_ref()
                                .and_then(|c| {
                                    c.default_model.as_ref().and_then(|id| c.models.iter().find(|m| &m.id == id).map(|m| m.label.clone()))
                                        .or_else(|| c.default_model.as_ref().map(|id| crate::t3::models::versioned_label(id, id)))
                                })
                                .map(|label| format!("Padrão · {label}"))
                                .unwrap_or_else(|| "Modelo padrão".into())
                        } else {
                            catalog
                                .as_ref()
                                .and_then(|c| c.models.iter().find(|m| m.id == self.t3.model).map(|m| m.label.clone()))
                                .unwrap_or_else(|| crate::t3::models::versioned_label(&self.t3.model, &self.t3.model))
                        };
                        // Só o nome do modelo, como o `ProviderModelPicker` do t3code: o esforço fica no menu e na dica.
                        // Com o esforço junto ("Opus 5.5 · médio") a linha cheia passava de 810 px e tudo virava ícone.
                        let text = model_label;
                        // v0.2.2: o vídeo mostra agente e acesso com nome; o modelo é o primeiro a virar só ícone.
                        let pill = chip_seletor(ui, Lead::Icon(Icon::Cpu), &text, 1);
                        let pill = if self.t3.effort.is_empty() {
                            pill
                        } else {
                            pill.on_hover_text(format!("{text} · esforço {}", crate::t3::models::effort_label(&self.t3.effort).to_lowercase()))
                        };
                        if super::atalhos_extra::pedido(ui.ctx(), "modelo") { Popup::toggle_id(ui.ctx(), Popup::default_response_id(&pill)); } // ENCAIXE paineis: atalho do seletor de modelo
                        Popup::menu(&pill)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .align(RectAlign::TOP_START)
                            .gap(6.0)
                            .show(|ui| {
                                ui.set_min_width(320.0);
                                ui.set_max_width(380.0);
                                grupo_menu(ui, &format!("Modelo do {cli}"));
                                let Some(catalog) = &catalog else {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(RichText::new("Lendo os modelos deste CLI…").size(13.0).color(c_muted()));
                                    });
                                    return;
                                };
                                // Sempre um modelo de verdade (pedido do Bernardo): sem a opção "Padrão do CLI".
                                let prefs = self.padroes();
                                let selected = self.t3.model.clone();
                                let ordem = prefs.extras.ordem_modelos.get(&cli).cloned().unwrap_or_default();
                                let visiveis = super::ajustes::nucleo::modelos_visiveis(&catalog.models, |m| m.id.as_str(), &ordem, &prefs.extras.favoritos, &prefs.hidden_models, &selected);
                                let logo = crate::ecosystem::harness_logo(&cli);
                                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                    if let Some(m) = super::atalhos_extra::no_seletor_de_modelos(ui.ctx(), visiveis.len()).and_then(|n| visiveis.get(n)) { self.t3.model = m.id.clone(); self.remember_padroes(); } // ENCAIXE paineis: modelPicker.jump.N
                                    for model in visiveis {
                                        if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &model.label, "", self.t3.model == model.id, true).on_hover_text(&model.id).clicked() {
                                            self.t3.model = model.id.clone();
                                            self.remember_padroes();
                                        }
                                    }
                                });
                                ui.separator();
                                grupo_menu(ui, "Esforço");
                                let model = (!self.t3.model.is_empty()).then(|| self.t3.model.clone());
                                let efforts = catalog.efforts_for(model.as_deref()).to_vec();
                                if efforts.is_empty() {
                                    ui.label(RichText::new("Este CLI não tem ajuste de esforço.").size(12.5).color(c_muted()));
                                    self.t3.effort.clear();
                                } else {
                                    if let Some(picked) = effort_track(ui, &self.t3.effort, &efforts) {
                                        self.t3.effort = picked;
                                        self.remember_padroes();
                                    }
                                    ui.label(RichText::new(effort_hint(&self.t3.effort)).size(12.0).color(c_muted()));
                                }
                                self.linha_modo_rapido(ui, &cli, model.as_deref().or(catalog.default_model.as_deref()).unwrap_or_default()); // ENCAIXE paridade-c: T3 #33588
                                ui.label(RichText::new(format!("Fonte: {}", catalog.source)).size(11.5).color(c_muted()));
                            });
                        // A conta do Claude tem seletor próprio, com o nome à vista (a instância do provedor no t3code).
                        if cli == "Claude Code" {
                            let account = self.account_of(&current.map(|i| self.threads[i].account.clone()).unwrap_or_default());
                            let pill = chip_seletor(ui, Lead::Icon(Icon::User), &account.name, 1);
                            Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                                ui.set_min_width(300.0);
                                grupo_menu(ui, "Conta do Claude");
                                for acc in self.ag.accounts.clone() {
                                    let title = self.ag_title(&acc);
                                    let (nome, detalhe) = title.split_once(" · ").map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap_or((title.clone(), String::new()));
                                    if item_menu(ui, &self.logos, Some(Lead::Icon(Icon::User)), &nome, &detalhe, acc.id == account.id, true).clicked() {
                                        self.set_account(ui.ctx(), &acc.id);
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if item_menu(ui, &self.logos, Some(Lead::Icon(Icon::Bars)), "Gerenciar contas e uso…", "", false, true).clicked() {
                                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Uso);
                                    ui.close();
                                }
                            });
                        }
                        let (mode_label, mode_icon) = rotulo_modo(&self.t3.mode);
                        let pill = chip_seletor(ui, Lead::Icon(mode_icon), mode_label, 1);
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(300.0);
                            grupo_menu(ui, "Modo");
                            for (mode, about) in [
                                ("talk", "Responde e trabalha direto."),
                                ("plan", "Só propõe um plano, sem alterar nada."),
                                ("create", "Implementa na pasta e confere."),
                            ] {
                                let (nome, icone) = rotulo_modo(mode);
                                if item_menu(ui, &self.logos, Some(Lead::Icon(icone)), nome, about, self.t3.mode == mode, true).clicked() {
                                    self.set_mode(mode);
                                    ui.close();
                                }
                            }
                        });
                        let (perm_label, perm_icon) = rotulo_acesso(if self.t3.mode == "plan" { "read" } else { &self.access });
                        let mut pill = chip_seletor(ui, Lead::Icon(perm_icon), perm_label, 2);
                        if cli == "Claude Code" {
                            let nomes = self.mcp_ativos(current);
                            if !nomes.is_empty() {
                                pill = pill.on_hover_text(format!("{perm_label} · MCP ativos: {}", nomes.join(", ")));
                            }
                        }
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(330.0);
                            grupo_menu(ui, "Acesso");
                            if self.t3.mode == "plan" {
                                ui.label(RichText::new("No modo Planejar o acesso fica em só leitura.").size(12.0).color(c_muted()));
                            }
                            for (access, about) in [
                                ("read", "Lê a pasta e não altera nada."),
                                ("edit", "Altera arquivos da pasta; o diff aparece no fim."),
                                ("approve", "Pergunta antes de cada ação que exige autorização."),
                                ("full", "Acesso completo ao computador, fora da pasta."),
                            ] {
                                if access == "approve" && !supports_approval {
                                    continue;
                                }
                                let (nome, icone) = rotulo_acesso(access);
                                if item_menu(ui, &self.logos, Some(Lead::Icon(icone)), nome, about, self.access == access, true).clicked() {
                                    self.set_access(access);
                                    ui.close();
                                }
                            }
                            if current.is_none() && self.oferece_worktree() {
                                ui.separator();
                                ui.checkbox(&mut self.t3.new_worktree, "Usar worktree para esta conversa")
                                    .on_hover_text("Abre uma cópia do último commit numa branch própria.");
                            }
                            if cli == "Claude Code" {
                                ui.separator();
                                self.menu_mcp(ui, current);
                            }
                            ui.separator();
                            self.verification_menu(ui, current, running);
                        });
                    }
                    // v0.2.2: "Várias IAs" é um chip da esquerda, logo depois do acesso, como no vídeo.
                    if current.is_none() {
                        self.many_button(ui);
                    }
                    let left_used = ui.cursor().min.x - row_left;
                    let right_used = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Mede pelo cursor (que anda para a esquerda), não por `min_rect`: este ocupava a sobra da linha e
                        // a medida passava sempre da largura livre, deixando os seletores só com ícone (captura image.png).
                        let direita = ui.cursor().max.x;
                        // Grupo da direita do `ComposerFooterControls` do t3code: botões de 32 px a 4 px um do outro e o
                        // enviar redondo de 36 px na ponta (era 40, com o clipe de 34 e o microfone de 36 desalinhados).
                        // Os 10 px poupados fazem agente e modelo caberem com nome na janela mínima.
                        ui.spacing_mut().item_spacing.x = espaco::S;
                        let has_text = !self.composer.trim().is_empty() || !self.contexts.is_empty() || self.compositor_tem_anexo();
                        if running && !has_text {
                            // v0.2.2: parar não é ação destrutiva; fica no círculo branco do vídeo, com o quadrado preto.
                            if botao_redondo(ui, Icon::Stop, REDONDO, true, false, true).on_hover_text("Parar").clicked()
                                && let Some(index) = current
                            {
                                self.stop_run(index);
                            }
                        } else {
                            let ready = (has_text || self.ditado_bloqueia_envio()) && target.is_some(); // ENCAIXE o-voz-ui
                            let orientar = current.filter(|&index| self.pode_orientar(index));
                            let tip = match (orientar, running) {
                                (Some(_), _) => "Direcionar o agente (Enter) · Ctrl+Enter põe na fila",
                                (None, true) => "Pôr na fila (Enter): vai quando o turno atual terminar",
                                (None, false) => "Enviar (Enter) · nova linha com Shift+Enter",
                            };
                            let clicked = botao_redondo(ui, Icon::ArrowUp, REDONDO, true, false, ready).on_hover_text(tip).clicked();
                            if (clicked || enter) && ready && !self.ditado_enviar_depois(ui.ctx()) {
                                let fundo = matches!(intencao, Some(crate::t3::editor_rico::IntencaoEnvio::Fundo));
                                if self.apply_edit(ui.ctx()) { // ENCAIXE interface: a edição inválida não envia
                                    let alternativo = matches!(intencao, Some(crate::t3::editor_rico::IntencaoEnvio::Alternativo));
                                    match orientar.filter(|_| !alternativo) {
                                        Some(index) => self.steer_turn(index),
                                        None => {
                                            if !self.send_many(ui.ctx()) {
                                                self.send(ui.ctx());
                                            }
                                        }
                                    }
                                }
                                if fundo && current.is_none() && self.current.is_some() {
                                    self.new_thread();
                                }
                                self.t3.focus_composer = true;
                            }
                        }
                        // Microfone ao lado do enviar, como o `ComposerSpeechButton` do T3 (lógica em `ditado.rs`).
                        self.botao_microfone(ui);
                        if let Some(index) = current
                            && can_steer && !self.composer.trim().is_empty() && self.contexts.is_empty() && self.ag.images.is_empty() && self.comp.arquivos.is_empty()
                            && !crate::t3::paridade_b::comando_barra::e_comando_de_barra(&self.composer, false) // ENCAIXE paridade-b: T3 #40316
                            && (small_btn(ui, "Orientar").on_hover_text("Envia a orientação para o turno em andamento (Enter).").clicked()
                                || ui.input_mut(|input| input.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Enter)))
                        {
                            self.steer_turn(index);
                        }
                        let open = self.ag.overlay == Some(super::agentico::Overlay::Anexo);
                        // Clipe de papel (Lucide `Paperclip`) em botão fantasma, como o anexo do compositor do t3code.
                        let clip = botao_redondo(ui, Icon::Clip, REDONDO, false, open, true).on_hover_text("Anexar: arquivo da pasta, nota do Obsidian, AI Memory ou imagem");
                        self.ag.clip_rect = Some(clip.rect);
                        if clip.clicked() {
                            self.open_overlay(ui.ctx(), super::agentico::Overlay::Anexo);
                        }
                        self.context_ring(ui, current);
                        // O selo de "enviado" é opcional: fica fora da medida (senão a linha cheia nunca cabia e os
                        // seletores ficavam só com ícone mesmo em 1280 px) e só aparece se ainda sobra lugar.
                        let medida = direita - ui.cursor().max.x;
                        if !compact && ui.available_width() > 110.0 {
                            self.sent_badge(ui);
                        }
                        medida
                    }).inner;
                    let medido = left_used + right_used + 16.0;
                    // Medida de cada nível a partir deste quadro: o nível atual é medido; os mais largos são estimados
                    // somando o que os seletores compactos economizaram. Antes, a medida cheia do primeiro quadro (com
                    // "Várias IAs", antes de a conversa abrir) ficava presa e os seletores nunca voltavam a ter nome.
                    let economia = |p: u8| ui.data(|d| d.get_temp::<f32>(Id::new(super::t3::botoes::ECONOMIA).with(p))).unwrap_or(0.0);
                    let (cheia, meio) = match nivel {
                        0 => (Some(medido), None),
                        1 => (Some(medido + economia(1)), Some(medido)),
                        _ => (Some(medido + economia(1) + economia(2)), Some(medido + economia(2))),
                    };
                    let mut mudou = false;
                    for (id, nova, antes) in [(need_full_id, cheia, need_full), (need_mid_id, meio, need_mid)] {
                        if let Some(nova) = nova
                            && (nova - antes).abs() > 1.0
                        {
                            ui.data_mut(|d| d.insert_temp(id, nova));
                            mudou = true;
                        }
                    }
                    if mudou {
                        ui.ctx().request_discard("compositor mediu a linha");
                    }
                });
                ui.data_mut(|d| {
                    d.insert_temp(Id::new("t3-compacto"), false);
                    d.insert_temp(Id::new(NIVEL_COMPACTO), 0u8);
                });
                if self.t3.agent_draft {
                    ui.add_space(8.0);
                    self.agent_card(ui);
                }
            });
        brilho_do_canto(ui.painter(), composer_rect.response.rect, RAIO_CARTAO as f32);
        self.ag.composer_rect = Some(composer_rect.response.rect);
    }

    pub(in crate::desktop) fn set_mode(&mut self, mode: &str) {
        self.t3.mode = mode.to_owned();
        self.t3.plan = mode == "plan";
        self.remember_padroes();
    }

    pub(super) fn set_access(&mut self, access: &str) {
        self.access = access.to_owned();
        self.edit = access != "read";
        self.remember_padroes();
    }

    // ------------------------------------------------------------------------------------------------------------
    // Painel de diff
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Terminal
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Paleta de comandos
    // ------------------------------------------------------------------------------------------------------------

    /// Os servidores MCP do Claude no menu de acesso: liga/desliga e os nomes dos que entram no turno.
    pub(super) fn menu_mcp(&mut self, ui: &mut Ui, current: Option<usize>) {
        let mut mcp = self.t3.mcp;
        if ui.checkbox(&mut mcp, "Usar os MCP do Claude")
            .on_hover_text("Os servidores MCP configurados no seu Claude (e no projeto) entram em cada turno, em qualquer conta.")
            .changed()
        {
            self.t3.mcp = mcp;
            if let Some(index) = current {
                self.threads[index].mcp = mcp;
                self.save_threads();
            }
        }
        if !mcp {
            ui.label(RichText::new("Modo enxuto: o Claude roda sem servidores MCP.").size(12.0).color(c_muted()));
            return;
        }
        let account = self.account_of(&current.map(|i| self.threads[i].account.clone()).unwrap_or_default());
        let nomes = crate::mcp::servidores_ativos(std::path::Path::new(&self.work_cwd()), &account.dir);
        if nomes.is_empty() {
            ui.label(RichText::new("Nenhum servidor MCP configurado no Claude.").size(12.0).color(c_muted()));
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(320.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                icon(ui.painter(), Rect::from_min_size(ui.cursor().min + vec2(0.0, 2.0), Vec2::splat(14.0)), Icon::Plug, c_muted());
                ui.add_space(18.0);
                ui.label(RichText::new(format!("{} ativos: {}", nomes.len(), nomes.join(", "))).size(12.0).color(c_muted()));
            });
        }
    }

    /// Os nomes dos MCP que entram no próximo turno do Claude (para a dica do seletor de acesso).
    pub(super) fn mcp_ativos(&self, current: Option<usize>) -> Vec<String> {
        if !self.t3.mcp {
            return Vec::new();
        }
        let account = self.account_of(&current.map(|i| self.threads[i].account.clone()).unwrap_or_default());
        crate::mcp::servidores_ativos(std::path::Path::new(&self.work_cwd()), &account.dir)
    }
}
